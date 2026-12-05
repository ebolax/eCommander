//! Local icons are cached by path to preserve Finder custom icons and application bundles.
//! Nonlocal entries use type icons without accessing their paths on the local filesystem.

use std::path::PathBuf;

use rc_engine::{Entry, VfsPath, extension};
use rc_vfs::BackendId;

/// The longest extension cached as one; a longer "extension" is part of a name, not a type.
const MAX_EXT: usize = 16;

/// The cache key of an icon, and the request to the provider.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum IconKey {
    /// A plain folder, and the `..` row.
    Folder,
    /// A file by its lower-case extension; empty for none.
    Ext(Box<str>),
    /// A local file or folder with an icon of its own, by its full path.
    File(PathBuf),
}

impl IconKey {
    /// The key of `entry`, listed in `dir`.
    ///
    /// Only local entries get path keys. Archive and server paths must never be passed to
    /// NSWorkspace as local files, even when a matching path happens to exist.
    pub fn of(entry: &Entry, dir: &VfsPath) -> Self {
        if dir.backend == BackendId::Local {
            return Self::File(dir.path.join(&entry.name));
        }
        if entry.is_dir_like() {
            return Self::Folder;
        }
        let ext = extension(entry);
        if ext.len() > MAX_EXT {
            return Self::Ext("".into());
        }
        let ext = ext.to_ascii_lowercase();
        Self::Ext(ext.into())
    }

    /// Whether the key names one file, which costs a file access to load.
    pub fn per_file(&self) -> bool {
        matches!(self, Self::File(_))
    }
}

#[cfg(test)]
#[path = "key_tests.rs"]
mod tests;
