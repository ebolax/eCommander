//! FSKit can list a decomposed name and resolve either spelling for stat,
//! yet require the stored spelling for unlink or rmdir.

use std::{
    fs::{self, Metadata},
    io,
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
};

use unicode_normalization::UnicodeNormalization;

use super::LocalFs;

pub(super) fn remove(path: &Path, remove: impl Fn(&Path) -> io::Result<()>) -> io::Result<()> {
    retry(path, remove, |path| {
        let original = fs::symlink_metadata(path).ok()?;
        LocalFs::exfat_delete_alternative(path, &original)
    })
}

fn retry(
    path: &Path,
    remove: impl Fn(&Path) -> io::Result<()>,
    alternative: impl FnOnce(&Path) -> Option<PathBuf>,
) -> io::Result<()> {
    match remove(path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            let other = alternative(path).ok_or(error)?;
            remove(&other)
        }
        result => result,
    }
}

impl LocalFs {
    /// After a failed removal or Trash move, verify both spellings without
    /// following links. Never normalize parents or guess at a missing entry.
    #[must_use]
    pub fn exfat_delete_alternative(path: &Path, original: &Metadata) -> Option<PathBuf> {
        let other = alternate_name(path)?;
        if !(original.is_file() || original.is_dir()) || original.ino() == 0 {
            return None;
        }
        let volume = nix::sys::statfs::statfs(path).ok()?;
        if !volume.filesystem_type_name().eq_ignore_ascii_case("exfat") {
            return None;
        }
        let current = fs::symlink_metadata(path).ok()?;
        let candidate = fs::symlink_metadata(&other).ok()?;
        (same_entry(original, &current) && same_entry(original, &candidate)).then_some(other)
    }
}

fn same_entry(original: &Metadata, other: &Metadata) -> bool {
    original.dev() == other.dev()
        && original.ino() == other.ino()
        && original.file_type() == other.file_type()
}

fn alternate_name(path: &Path) -> Option<PathBuf> {
    let name = path.file_name()?.to_str()?;
    if name.is_ascii()
        || !path
            .as_os_str()
            .as_encoded_bytes()
            .ends_with(name.as_bytes())
    {
        return None;
    }
    let mut other: String = name.nfc().collect();
    if other == name {
        other = name.nfd().collect();
    }
    (other != name).then(|| path.with_file_name(other))
}

#[cfg(test)]
#[path = "exfat_tests.rs"]
mod tests;
