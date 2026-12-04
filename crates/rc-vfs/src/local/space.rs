//! The space of the file system a path is on, in bytes: one call for the drive bar
//! (`rc-engine`'s `drives.rs`) and [`crate::Vfs::free_space`] (RC-080-31).
//!
//! macOS is a Unix, so the call is `statvfs` through `nix`; no `unsafe` of ours. The available
//! bytes are the caller's, quotas honoured, as Finder and `df` show them.

use std::{io, path::Path};

/// The space of the file system `path` is on: `(available, total)` in bytes, the available
/// bytes those the caller may still use.
///
/// # Errors
///
/// The system's error when `path` does not exist or the volume does not answer (a sleeping
/// disk, a disconnected share); the caller bounds the wait.
pub fn disk_space(path: &Path) -> io::Result<(u64, u64)> {
    let stats = nix::sys::statvfs::statvfs(path).map_err(io::Error::from)?;
    let fragment = widen(stats.fragment_size());
    Ok((
        fragment.saturating_mul(widen(stats.blocks_available())),
        fragment.saturating_mul(widen(stats.blocks())),
    ))
}

/// A block count or size as `u64`: the C types are 32 bits wide on some targets.
fn widen<T: Into<u64>>(value: T) -> u64 {
    value.into()
}

#[cfg(test)]
#[path = "space_tests.rs"]
mod tests;
