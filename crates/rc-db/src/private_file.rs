//! A file a person chose, written safely (RC-080-19): never through a name that is already there,
//! owner-only, on disk before it has its name.
//!
//! This is the part of the old backup code that was never about backups. The settings store
//! ([`crate::settings`]) and a table's file ([`crate::JsonStore`]) write this way, because a
//! program that keeps a person's data must not leave a half-written file behind when the disk is
//! full or it is killed mid-write. The export of settings wrote it too, until that went
//! (owner's decision of 2026-12-03).
//!
//! Moved out of `backup.rs` when the backup and restore feature was removed (the owner's decision
//! of 2026-12-03: it is not used); nothing here names a backup.

use std::{
    fs::{self, OpenOptions},
    io::{self, Write as _},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

/// What went wrong writing a file a person chose.
///
/// Paths are the user's own; no message carries file content.
#[derive(Debug, thiserror::Error)]
pub enum PrivateFileError {
    /// The target exists and overwriting it was not asked for; it is unchanged.
    #[error("{} exists already; choose another name", path.display())]
    TargetExists { path: PathBuf },
    /// The target's folder is missing or not writable, or the finished file cannot take the
    /// target's name.
    #[error("cannot write {}: {source}", path.display())]
    Target {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
}

/// `bytes` into the file `target`. They go to a temporary name beside it, created with
/// `create_new` - an existing file or symbolic link there is refused, never followed - and
/// owner-only on Unix (`0600`; on Windows the file inherits the ACL of its folder, in a profile
/// the person's own). The file is flushed to disk, then takes the target's name: replacing it
/// only with `overwrite` (a link at the target is replaced, not followed), never otherwise. On any
/// failure the temporary file goes and the target is untouched.
///
/// # Errors
///
/// [`PrivateFileError::TargetExists`] without `overwrite`; [`PrivateFileError::Target`] when the
/// temporary file cannot be made, written or renamed.
pub fn write_private_file(
    target: &Path,
    bytes: &[u8],
    overwrite: bool,
) -> Result<(), PrivateFileError> {
    let failed = |source| PrivateFileError::Target {
        path: target.to_path_buf(),
        source,
    };
    let (part, mut file) = PartFile::create_open(target)?;
    file.write_all(bytes).map_err(failed)?;
    file.sync_all().map_err(failed)?;
    std::mem::drop(file);
    publish(&part.path, target, overwrite)
}

/// A file being written beside its target under a temporary name (`.<name>.<pid>-<n>.part`).
/// Dropping it removes the temporary name and SQLite's files beside it; a published file has its
/// own name by then.
pub(crate) struct PartFile {
    pub(crate) path: PathBuf,
}

impl PartFile {
    /// Creates the empty file - owner-only on Unix - so the name is reserved; `VACUUM INTO`
    /// accepts an empty file.
    pub(crate) fn create(target: &Path) -> Result<Self, PrivateFileError> {
        Self::create_open(target).map(|(part, _)| part)
    }

    /// [`PartFile::create`] with the file it opened, for reading and writing: `create_new`, so
    /// an existing file or link at the name is refused, never followed.
    pub(crate) fn create_open(target: &Path) -> Result<(Self, fs::File), PrivateFileError> {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let failed = |source| PrivateFileError::Target {
            path: target.to_path_buf(),
            source,
        };
        let (Some(folder), Some(name)) = (target.parent(), target.file_name()) else {
            return Err(failed(io::Error::from(io::ErrorKind::InvalidInput)));
        };
        let path = folder.join(format!(
            ".{}.{}-{}.part",
            name.to_string_lossy(),
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let mut options = OpenOptions::new();
        options.read(true).write(true).create_new(true);
        owner_only(&mut options);
        let file = options.open(&path).map_err(failed)?;
        Ok((Self { path }, file))
    }
}

impl Drop for PartFile {
    fn drop(&mut self) {
        // Missing files are the normal case; anything else leaves a recognisable `.part`.
        let _ = fs::remove_file(&self.path);
        for sidecar in SIDECARS {
            let mut name = self.path.clone().into_os_string();
            name.push(sidecar);
            let _ = fs::remove_file(PathBuf::from(name));
        }
    }
}

/// The files SQLite keeps beside a database while it works on it.
pub(crate) const SIDECARS: [&str; 3] = ["-journal", "-wal", "-shm"];

/// Gives the finished file the target's name: replacing the target with `overwrite`, never
/// otherwise.
pub(crate) fn publish(part: &Path, target: &Path, overwrite: bool) -> Result<(), PrivateFileError> {
    let failed = |source| PrivateFileError::Target {
        path: target.to_path_buf(),
        source,
    };
    if overwrite {
        return fs::rename(part, target).map_err(failed);
    }
    match fs::hard_link(part, target) {
        // The temporary name goes when the part file drops.
        Ok(()) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
            Err(PrivateFileError::TargetExists {
                path: target.to_path_buf(),
            })
        }
        // A file system without hard links (FAT on a USB stick): the name is looked at once
        // more and taken by a rename.
        Err(_) if exists(target) => Err(PrivateFileError::TargetExists {
            path: target.to_path_buf(),
        }),
        Err(_) => fs::rename(part, target).map_err(failed),
    }
}

/// Whether `path` names anything at all, including a broken link.
fn exists(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok()
}

/// Writes the file's data to the disk before it gets its name.
pub(crate) async fn flush(path: &Path) -> io::Result<()> {
    tokio::fs::OpenOptions::new()
        .write(true)
        .open(path)
        .await?
        .sync_all()
        .await
}

#[cfg(unix)]
fn owner_only(options: &mut OpenOptions) {
    use std::os::unix::fs::OpenOptionsExt as _;
    options.mode(0o600);
}

/// Windows: the file inherits the ACL of its folder.
#[cfg(not(unix))]
fn owner_only(_options: &mut OpenOptions) {}

#[cfg(test)]
#[path = "private_file_tests.rs"]
mod tests;
