//! FSKit exFAT can lack exclusive rename and require the stored spelling
//! of a Unicode name for unlink or rmdir, even when stat accepts both.

use std::{
    fs::{self, Metadata},
    io,
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
};

use unicode_normalization::UnicodeNormalization;

use super::LocalFs;

/// Keep Darwin's atomic no-replace operation wherever the volume supports it.
/// Some exFAT drivers reject the flag before reporting a cross-device move.
pub(super) fn rename_no_replace(from: &Path, to: &Path) -> io::Result<()> {
    let error = match crate::privileged::rename_exclusive(from, to) {
        Err(error)
            if error.kind() == io::ErrorKind::Unsupported
                || matches!(
                    error.raw_os_error(),
                    Some(nix::libc::ENOTSUP | nix::libc::EOPNOTSUPP)
                ) =>
        {
            error
        }
        result => return result,
    };
    let parent = to
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let source = fs::symlink_metadata(from)?;
    if source.dev() != fs::metadata(parent)?.dev() {
        return Err(io::ErrorKind::CrossesDevices.into());
    }
    if !nix::sys::statfs::statfs(parent)
        .is_ok_and(|volume| volume.filesystem_type_name().eq_ignore_ascii_case("exfat"))
    {
        return Err(error);
    }
    rename_reserved(from, to, &source)
}

/// On exFAT, claim the final name before using ordinary same-volume rename.
/// The open descriptor pins the reservation through validation and cleanup.
/// This cannot provide RENAME_EXCL's atomicity against an external process
/// replacing the reservation between the last check and the system call.
fn rename_reserved(from: &Path, to: &Path, source: &Metadata) -> io::Result<()> {
    let reservation = Reservation::create(to, source)?;
    reservation.commit(from, source)
}

struct Reservation<'a> {
    path: &'a Path,
    handle: fs::File,
    directory: bool,
    installed: bool,
}

impl<'a> Reservation<'a> {
    fn create(path: &'a Path, source: &Metadata) -> io::Result<Self> {
        use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
        let handle = if source.is_dir() {
            fs::DirBuilder::new().mode(0o700).create(path)?;
            let created = fs::symlink_metadata(path)?;
            let opened = fs::File::options()
                .read(true)
                .custom_flags(nix::libc::O_DIRECTORY | nix::libc::O_NOFOLLOW)
                .open(path);
            match opened {
                Ok(dir) if same_entry(&created, &dir.metadata()?) => dir,
                Ok(_) => return Err(io::ErrorKind::AlreadyExists.into()),
                Err(error) => {
                    if fs::symlink_metadata(path).is_ok_and(|now| same_entry(&created, &now)) {
                        let _ = fs::remove_dir(path);
                    }
                    return Err(error);
                }
            }
        } else if source.is_file() {
            fs::File::options()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .custom_flags(nix::libc::O_NOFOLLOW)
                .open(path)?
        } else {
            return Err(io::ErrorKind::Unsupported.into());
        };
        Ok(Self {
            path,
            handle,
            directory: source.is_dir(),
            installed: false,
        })
    }

    fn owns_empty_name(&self) -> io::Result<bool> {
        let held = self.handle.metadata()?;
        let current = fs::symlink_metadata(self.path)?;
        Ok(held.ino() != 0
            && same_entry(&held, &current)
            && (self.directory || (current.len() == 0 && current.nlink() == 1)))
    }

    fn commit(mut self, from: &Path, source: &Metadata) -> io::Result<()> {
        if !same_entry(source, &fs::symlink_metadata(from)?) {
            return Err(io::Error::other("rename source changed"));
        }
        if !self.owns_empty_name()? {
            return Err(io::ErrorKind::AlreadyExists.into());
        }
        fs::rename(from, self.path)?;
        self.installed = true;
        Ok(())
    }
}

impl Drop for Reservation<'_> {
    fn drop(&mut self) {
        if self.installed || !self.owns_empty_name().unwrap_or(false) {
            return;
        }
        // rmdir refuses any contents added by another process.
        let result = if self.directory {
            fs::remove_dir(self.path)
        } else {
            fs::remove_file(self.path)
        };
        if let Err(error) = result {
            tracing::warn!(path = %self.path.display(), %error, "could not release rename reservation");
        }
    }
}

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
