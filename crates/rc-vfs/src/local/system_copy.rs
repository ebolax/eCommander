//! [`crate::Vfs::copy_file`] on this machine's disks (RC-110-65).
//!
//! macOS is the only supported target and has no in-process copy that reports progress, pauses
//! and cancels: `clonefile` and `fcopyfile` have no wrapper in std or nix with those hooks, and
//! `unsafe` is denied in this crate. So the answer is always `Unsupported` and the caller streams
//! the file through [`crate::CopyWatch`], which is what a network backend does anyway.
//!
//! Windows (`CopyFileExW`, which let a server copy within one SMB share) and Linux
//! (`copy_file_range`, which reflinked where the file system had one) went with the platform
//! support; the caller of [`copy`] treats every file as one it must stream itself.

use std::{io, path::Path};

use crate::CopyWatch;

/// Copies `from` to the new file `to`; never gets that far here, since the answer is
/// `Unsupported` before anything is written. Blocking.
pub(super) fn copy(_from: &Path, _to: &Path, _watch: &CopyWatch) -> io::Result<u64> {
    Err(io::ErrorKind::Unsupported.into())
}
