//! macOS extended attributes of a single local file or directory.
use nix::libc;
use std::{
    ffi::CString,
    fs::{File, OpenOptions},
    io,
    os::{
        fd::AsRawFd,
        unix::fs::{MetadataExt, OpenOptionsExt},
    },
    path::{Path, PathBuf},
};

#[derive(Debug)]
pub struct Snapshot {
    path: PathBuf,
    identity: (u64, u64),
    pub names: Vec<CString>,
}

fn open(path: &Path) -> io::Result<(File, (u64, u64))> {
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)?;
    let meta = file.metadata()?;
    if !meta.is_file() && !meta.is_dir() {
        return Err(io::ErrorKind::Unsupported.into());
    }
    Ok((file, (meta.dev(), meta.ino())))
}

impl Snapshot {
    pub fn read(path: &Path) -> io::Result<Self> {
        let (file, identity) = open(path)?;
        let mut names = vec![0u8; 65536];
        // SAFETY: live descriptor and writable buffer of exactly the supplied length.
        let size = unsafe {
            libc::flistxattr(file.as_raw_fd(), names.as_mut_ptr().cast(), names.len(), 0)
        };
        if size < 0 {
            return Err(io::Error::last_os_error());
        }

        let mut attributes = Vec::new();
        for raw in names[..size as usize]
            .split(|b| *b == 0)
            .filter(|s| !s.is_empty())
        {
            attributes.push(CString::new(raw)?);
        }
        attributes.sort();
        Ok(Self {
            path: path.to_owned(),
            identity,
            names: attributes,
        })
    }

    /// Check the path again and remove only from the descriptor we just verified.
    pub fn remove(&self, index: usize) -> io::Result<()> {
        let attr = self.names.get(index).ok_or(io::ErrorKind::InvalidInput)?;
        let (file, identity) = open(&self.path)?;
        if self.identity != identity {
            return Err(io::ErrorKind::NotFound.into());
        }
        // SAFETY: the descriptor and NUL-terminated original name live through this call.
        if unsafe { libc::fremovexattr(file.as_raw_fd(), attr.as_ptr(), 0) } < 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "xattrs_tests.rs"]
mod tests;
