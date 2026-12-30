//! The local backend: the machine's own volumes and the network shares mounted on them.
//!
//! Listing and `stat` run as one blocking task each: a directory of 100 000 entries is one task,
//! not one per entry. Errors carry the path as the caller gave it.

/// An observed filesystem revision. Access time changes during reads and is excluded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LocalStamp {
    pub id: crate::FileId,
    pub size: u64,
    pub modified: Option<std::time::SystemTime>,
    changed: (i64, i64),
}

mod alias;
mod batches;
mod describe;
mod exfat;
mod links;
mod publication;
pub(crate) mod space;
mod system_copy;
mod unix;
#[allow(
    unsafe_code,
    reason = "read-only Darwin volume-capability query isolated behind borrowed paths"
)]
mod volume;

use crate::privileged::{self, Request};
use unix as platform;

use std::{
    io,
    path::{Path, PathBuf},
    sync::Arc,
    time::SystemTime,
};

use async_trait::async_trait;
use tokio::{io::AsyncSeekExt, sync::mpsc::Sender};

use crate::{
    Capabilities, CopyWatch, Details, Entry, LinkKind, PropertyCapabilities, PropertyChange,
    ReadStream, Result, SeekStream, SetAttributes, Vfs, VfsError, WriteMode, WriteStream,
    copy_watch::StopOnDrop, work::blocking,
};

/// The local file system.
#[derive(Debug, Default, Clone, Copy)]
pub struct LocalFs;

impl LocalFs {
    #[must_use]
    pub fn new() -> Self {
        Self
    }
}

/// The process's umask, the permission bits a new file of this process does not get: what a file
/// from a server or an archive is held to as well (`rc-ops`, RC-080-70).
#[must_use]
pub fn umask() -> u32 {
    unix::umask()
}

/// The name blocking work of this backend is logged under when it panics.
const WORK: &str = "vfs.local_work";

/// Maps an I/O error to the caller's spelling of the path.
fn io_err(path: &Path) -> impl FnOnce(io::Error) -> VfsError + '_ {
    move |error| VfsError::from_io(error, path)
}

/// Opens a file for reading; a directory is `IsADirectory`.
async fn open_file(path: &Path) -> Result<tokio::fs::File> {
    let real = path.to_path_buf();
    let is_a_directory = || VfsError::IsADirectory {
        path: path.to_path_buf(),
    };
    let file = match tokio::fs::File::open(&real).await {
        Ok(file) => file,
        // A directory opened as a file says "permission denied" rather than what it is: the kind
        // decides, so a directory is `IsADirectory` here as everywhere.
        Err(error) if error.kind() == io::ErrorKind::PermissionDenied => {
            let is_dir = tokio::fs::metadata(&real)
                .await
                .is_ok_and(|meta| meta.is_dir());
            if is_dir {
                return Err(is_a_directory());
            }
            return privileged::retry(
                Err(VfsError::from_io(error, path)),
                path,
                Request::Open {
                    path: path.into(),
                    mode: 0,
                },
                |file| Ok(tokio::fs::File::from_std(file.expect("open descriptor"))),
            )
            .await;
        }
        Err(error) => return Err(VfsError::from_io(error, path)),
    };
    let meta = file.metadata().await.map_err(io_err(path))?;
    if meta.is_dir() {
        return Err(is_a_directory());
    }
    Ok(file)
}

#[async_trait]
impl Vfs for LocalFs {
    fn capabilities(&self) -> Capabilities {
        Capabilities {
            rename_across_dirs: true,
            symlinks: true,
            // APFS is mounted case-insensitive, so a name differing only in case is one entry.
            case_sensitive: false,
            unix_mode: true,
            set_mtime: true,
            free_space: true,
        }
    }

    async fn list(&self, dir: &Path) -> Result<Vec<Entry>> {
        let shown = dir.to_path_buf();
        blocking(WORK, dir, move || describe::list(&shown)).await
    }

    /// In parts of about 4096 entries as they are read (`batches.rs`, RC-110-66).
    async fn list_batches(&self, dir: &Path, parts: Sender<Vec<Entry>>) -> Result<()> {
        batches::list_batches(dir, parts).await
    }

    async fn list_named(&self, dir: &Path) -> Result<Vec<(std::ffi::OsString, Entry)>> {
        let shown = dir.to_owned();
        blocking(WORK, dir, move || describe::list_named(&shown)).await
    }

    async fn local_stamp(&self, path: &Path) -> Result<Option<LocalStamp>> {
        use std::os::unix::fs::MetadataExt;
        let shown = path.to_owned();
        blocking(WORK, path, move || {
            let m = std::fs::symlink_metadata(&shown).map_err(io_err(&shown))?;
            Ok(Some(LocalStamp {
                id: crate::FileId {
                    device: m.dev(),
                    index: m.ino(),
                },
                size: m.len(),
                modified: m.modified().ok(),
                changed: (m.ctime(), m.ctime_nsec()),
            }))
        })
        .await
    }

    async fn stat(&self, path: &Path) -> Result<Entry> {
        let shown = path.to_path_buf();
        blocking(WORK, path, move || describe::stat(&shown)).await
    }

    async fn open_read(&self, path: &Path) -> Result<ReadStream> {
        Ok(Box::new(open_file(path).await?))
    }

    async fn open_read_at(&self, path: &Path, offset: u64) -> Result<ReadStream> {
        let mut file = open_file(path).await?;
        if offset > 0 {
            file.seek(io::SeekFrom::Start(offset))
                .await
                .map_err(io_err(path))?;
        }
        Ok(Box::new(file))
    }

    async fn open_read_seekable(&self, path: &Path) -> Result<SeekStream> {
        Ok(Box::new(open_file(path).await?))
    }

    async fn open_write(&self, path: &Path, mode: WriteMode) -> Result<WriteStream> {
        let mut options = tokio::fs::OpenOptions::new();
        match mode {
            WriteMode::CreateNew => options.write(true).create_new(true),
            WriteMode::Truncate => options.write(true).create(true).truncate(true),
            WriteMode::Append => options.append(true).create(true),
        };
        // A part file continued is never a link put in its place: appending does not follow
        // one (RC-080-70), the resume starts the file over instead.
        if mode == WriteMode::Append {
            options.custom_flags(nix::libc::O_NOFOLLOW);
        }
        let result = options.open(path).await.map_err(io_err(path));
        let file = privileged::retry(
            result,
            path,
            Request::Open {
                path: path.into(),
                mode: match mode {
                    WriteMode::CreateNew => 1,
                    WriteMode::Truncate => 2,
                    WriteMode::Append => 3,
                },
            },
            |file| Ok(tokio::fs::File::from_std(file.expect("open descriptor"))),
        )
        .await?;
        Ok(Box::new(file))
    }

    /// The system's own copy on a blocking thread (`local/system_copy.rs`, RC-110-65). Dropped
    /// before its end, the call stops the copy, which removes what it wrote.
    async fn copy_file(&self, from: &Path, to: &Path, watch: Arc<CopyWatch>) -> Result<u64> {
        let (real_from, real_to) = (from.to_path_buf(), to.to_path_buf());
        let stop = StopOnDrop::new(&watch);
        let ended = Arc::clone(&watch);
        let copied = blocking(WORK, from, move || {
            Ok(system_copy::copy(&real_from, &real_to, &watch))
        })
        .await;
        stop.done();
        match copied? {
            Ok(length) => Ok(length),
            Err(_) if ended.is_cancelled() => Err(VfsError::Cancelled {
                path: from.to_path_buf(),
            }),
            // The target is the side an existing file refuses.
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
                Err(VfsError::from_io(error, to))
            }
            Err(error) => Err(VfsError::from_io(error, from)),
        }
    }

    async fn mkdir(&self, path: &Path, recursive: bool) -> Result<()> {
        let real = path.to_path_buf();
        let made = if recursive {
            tokio::fs::create_dir_all(real).await
        } else {
            tokio::fs::create_dir(real).await
        };
        privileged::unit(
            made.map_err(io_err(path)),
            path,
            Request::Mkdir {
                path: path.into(),
                recursive,
            },
        )
        .await
    }

    async fn rename(&self, from: &Path, to: &Path) -> Result<()> {
        privileged::unit(
            tokio::fs::rename(from, to).await.map_err(io_err(from)),
            from,
            Request::Rename {
                from: from.into(),
                to: to.into(),
                exclusive: false,
            },
        )
        .await
    }

    /// `fsync` of the file and of its folder, which makes a rename into it durable.
    async fn sync(&self, path: &Path) -> Result<()> {
        let real = path.to_path_buf();
        let shown = path.to_path_buf();
        let result = blocking(WORK, path, move || {
            let synced = (|| -> io::Result<()> {
                let file = std::fs::OpenOptions::new().read(true).open(&real)?;
                file.sync_all()?;
                if let Some(folder) = real
                    .parent()
                    .filter(|folder| !folder.as_os_str().is_empty())
                {
                    std::fs::File::open(folder)?.sync_all()?;
                }
                Ok(())
            })();
            synced.map_err(|error| VfsError::from_io(error, &shown))
        })
        .await;
        privileged::unit(result, path, Request::Sync { path: path.into() }).await
    }

    /// Darwin's exclusive rename also protects privileged publication from racing targets.
    async fn rename_no_replace(&self, from: &Path, to: &Path) -> Result<()> {
        let result = blocking(WORK, from, {
            let (from, to) = (from.to_path_buf(), to.to_path_buf());
            move || exfat::rename_no_replace(&from, &to).map_err(io_err(&from))
        })
        .await;
        privileged::unit(
            result,
            from,
            Request::Rename {
                from: from.into(),
                to: to.into(),
                exclusive: true,
            },
        )
        .await
        .map_err(|error| match error {
            VfsError::AlreadyExists { .. } => VfsError::AlreadyExists { path: to.into() },
            error => error,
        })
    }

    async fn publish_no_replace(
        &self,
        from: &Path,
        to: &Path,
        watch: Arc<CopyWatch>,
        verify: bool,
    ) -> Result<()> {
        match self.rename_no_replace(from, to).await {
            Err(VfsError::Unsupported { .. }) => {
                let (source, target) = (from.to_path_buf(), to.to_path_buf());
                let stop = StopOnDrop::new(&watch);
                let result = blocking(WORK, to, move || {
                    publication::copy_stage(&source, &target, &watch, verify)
                        .map_err(|error| VfsError::from_io(error, &target))
                })
                .await;
                stop.done();
                result
            }
            result => result,
        }
    }

    async fn atomic_publish_supported(&self, path: &Path) -> Result<bool> {
        let shown = path.to_path_buf();
        blocking(WORK, path, move || {
            Ok(volume::atomic_publish_supported(&shown))
        })
        .await
    }

    async fn copy_file_direct(
        &self,
        from: &Path,
        to: &Path,
        watch: Arc<CopyWatch>,
        verify: bool,
    ) -> Result<u64> {
        let (source, target) = (from.to_path_buf(), to.to_path_buf());
        let stop = StopOnDrop::new(&watch);
        let result = blocking(WORK, to, move || {
            publication::copy_file(&source, &target, &watch, verify)
                .map_err(|error| VfsError::from_io(error, &target))
        })
        .await;
        stop.done();
        result
    }

    async fn remove_file(&self, path: &Path) -> Result<()> {
        let shown = path.to_path_buf();
        let result = blocking(WORK, path, move || {
            platform::remove_file(&shown).map_err(io_err(&shown))
        })
        .await;
        privileged::unit(
            result,
            path,
            Request::Remove {
                path: path.into(),
                directory: false,
                recursive: false,
            },
        )
        .await
    }

    async fn remove_dir(&self, path: &Path, recursive: bool) -> Result<()> {
        let real = path.to_path_buf();
        let removed = if recursive {
            tokio::fs::remove_dir_all(real).await.map_err(io_err(path))
        } else {
            blocking(WORK, path, move || {
                exfat::remove(&real, |p| std::fs::remove_dir(p)).map_err(io_err(&real))
            })
            .await
        };
        privileged::unit(
            removed,
            path,
            Request::Remove {
                path: path.into(),
                directory: true,
                recursive,
            },
        )
        .await
    }

    async fn set_mtime(&self, path: &Path, modified: SystemTime) -> Result<()> {
        let shown = path.to_path_buf();
        let result = blocking(WORK, path, move || {
            std::fs::set_times(&shown, std::fs::FileTimes::new().set_modified(modified))
                .map_err(io_err(&shown))
        })
        .await;
        privileged::unit(
            result,
            path,
            Request::Modified {
                path: path.into(),
                time: modified,
            },
        )
        .await
    }

    async fn set_attributes(&self, path: &Path, change: SetAttributes) -> Result<()> {
        let shown: PathBuf = path.to_path_buf();
        let result = blocking(WORK, path, move || platform::set_attributes(&shown, change)).await;
        privileged::unit(
            result,
            path,
            Request::Attributes {
                path: path.into(),
                change,
            },
        )
        .await
    }

    async fn free_space(&self, path: &Path) -> Result<Option<u64>> {
        let shown = path.to_path_buf();
        blocking(WORK, path, move || {
            space::disk_space(&shown)
                .map(|(available, _total)| Some(available))
                .map_err(io_err(&shown))
        })
        .await
    }

    fn property_capabilities(&self) -> PropertyCapabilities {
        platform::CAPABILITIES
    }

    async fn details(&self, path: &Path) -> Result<Details> {
        let shown = path.to_path_buf();
        blocking(WORK, path, move || describe::details(&shown)).await
    }

    async fn list_details(&self, dir: &Path) -> Result<Vec<(Entry, Details)>> {
        let shown = dir.to_path_buf();
        blocking(WORK, dir, move || describe::list_details(&shown)).await
    }

    async fn set_properties(&self, path: &Path, change: PropertyChange) -> Result<()> {
        let shown = path.to_path_buf();
        let request = Request::Properties {
            path: path.into(),
            change: change.clone(),
        };
        let result = blocking(WORK, path, move || platform::set_properties(&shown, change)).await;
        privileged::unit(result, path, request).await
    }

    async fn create_link(&self, link: &Path, target: &Path, kind: LinkKind) -> Result<()> {
        let (shown, target) = (link.to_path_buf(), target.to_path_buf());
        let request = Request::Link {
            path: link.into(),
            target: target.clone(),
            kind,
        };
        let result = blocking(WORK, link, move || {
            links::create_link(&shown, &target, kind)
        })
        .await;
        privileged::unit(result, link, request).await
    }
}

#[cfg(test)]
#[path = "local_tests.rs"]
mod tests;
