//! macOS local-copy acceleration. Clone eligible files; other files fall back to the existing
//! resumable stream. Metadata policy and final publication stay with rc-ops.
use crate::CopyWatch;
use std::{
    fs::{self, File, FileTimes, Metadata, OpenOptions, Permissions},
    io,
    os::{
        darwin::fs::FileTimesExt,
        unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt},
    },
    path::{Path, PathBuf},
    time::SystemTime,
};

#[allow(
    unsafe_code,
    reason = "audited macOS clonefile/xattr FFI isolated behind safe borrowed file lifetimes"
)]
mod native;

/// Remove failed/cancelled output only while the path still identifies our own created inode.
struct Output {
    path: PathBuf,
    identity: (u64, u64),
    keep: bool,
}
impl Output {
    fn new(path: &Path, metadata: &Metadata) -> Self {
        Self {
            path: path.to_path_buf(),
            identity: (metadata.dev(), metadata.ino()),
            keep: false,
        }
    }
}
impl Drop for Output {
    fn drop(&mut self) {
        if !self.keep
            && fs::symlink_metadata(&self.path).is_ok_and(|m| (m.dev(), m.ino()) == self.identity)
        {
            let _ = fs::remove_file(&self.path);
        }
    }
}

pub(super) fn copy(from: &Path, to: &Path, watch: &CopyWatch) -> io::Result<u64> {
    if !watch.go_on() {
        return Err(cancelled());
    }
    let source = File::open(from)?;
    if !source.metadata()?.is_file() {
        return Err(io::ErrorKind::Unsupported.into());
    }
    if !native::try_clone(&source, to)? {
        return Err(io::ErrorKind::Unsupported.into());
    }
    let metadata = fs::symlink_metadata(to)?;
    let mut output = Output::new(to, &metadata);
    let target = OpenOptions::new()
        .read(true)
        .custom_flags(nix::libc::O_NOFOLLOW)
        .open(to)?;
    let opened = target.metadata()?;
    if (opened.dev(), opened.ino()) != output.identity {
        return Err(io::ErrorKind::AlreadyExists.into());
    }
    // clonefile copies mode/timestamps. Start with normal fresh-copy attributes instead;
    // the caller later applies its source-mtime/mode and old-target-birth-time policy.
    let now = SystemTime::now();
    target.set_times(
        FileTimes::new()
            .set_created(now)
            .set_modified(now)
            .set_accessed(now),
    )?;
    target.set_permissions(Permissions::from_mode(0o666 & !super::umask()))?;
    if !watch.go_on() {
        return Err(cancelled());
    }
    let length = target.metadata()?.len();
    watch.report(length);
    output.keep = true;
    Ok(length)
}

fn cancelled() -> io::Error {
    io::Error::from_raw_os_error(nix::libc::ECANCELED)
}

#[cfg(test)]
mod tests;
