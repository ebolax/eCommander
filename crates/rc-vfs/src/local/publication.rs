//! File publication for volumes (including FSKit exFAT) without exclusive rename.
//! Create the final name exclusively rather than checking it and then replacing it.

use crate::CopyWatch;
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Read, Seek, SeekFrom, Write},
    os::unix::fs::{MetadataExt, OpenOptionsExt},
    path::{Path, PathBuf},
};

// Bound dirty output so a large final flush does not monopolize an external volume.
const FLUSH_BYTES: u64 = 8 * 1024 * 1024;

struct Output {
    path: PathBuf,
    file: File,
    keep: bool,
}
impl Drop for Output {
    fn drop(&mut self) {
        if !self.keep && same_file(&self.path, &self.file).unwrap_or(false) {
            let _ = fs::remove_file(&self.path);
        }
    }
}

pub(super) fn copy_stage(
    from: &Path,
    to: &Path,
    watch: &CopyWatch,
    verify: bool,
) -> io::Result<()> {
    transfer(from, to, watch, verify, true).map(|_| ())
}

pub(super) fn copy_file(
    from: &Path,
    to: &Path,
    watch: &CopyWatch,
    verify: bool,
) -> io::Result<u64> {
    transfer(from, to, watch, verify, false)
}

fn transfer(
    from: &Path,
    to: &Path,
    watch: &CopyWatch,
    verify: bool,
    remove_stage: bool,
) -> io::Result<u64> {
    checkpoint(watch)?;
    let mut source = OpenOptions::new()
        .read(true)
        .custom_flags(nix::libc::O_NOFOLLOW)
        .open(from)?;
    let before = source.metadata()?;
    if !before.is_file() {
        return Err(io::ErrorKind::Unsupported.into());
    }
    let mut target = OpenOptions::new()
        .read(verify)
        .write(true)
        .create_new(true)
        .mode(0o666)
        .open(to)?;
    let mut output = Output {
        path: to.into(),
        file: target.try_clone()?,
        keep: false,
    };
    let mut buffer = vec![0_u8; 256 * 1024];
    let pacer = watch.pacer();
    let mut copied = 0;
    let mut flushed = 0;
    loop {
        checkpoint(watch)?;
        let chunk_size = pacer.map_or(buffer.len(), |p| p.chunk_size(buffer.len()));
        let read = source.read(&mut buffer[..chunk_size])?;
        if read == 0 {
            break;
        }
        let mut pending = &buffer[..read];
        while !pending.is_empty() {
            let (n, deadline) = pacer.map_or((pending.len(), None), |p| p.schedule(pending.len()));
            if let Some(deadline) = deadline {
                std::thread::sleep(deadline.saturating_duration_since(tokio::time::Instant::now()));
                checkpoint(watch)?;
            }
            target.write_all(&pending[..n])?;
            pending = &pending[n..];
            copied += n as u64;
            watch.report(copied);
        }
        if copied - flushed >= FLUSH_BYTES {
            flush(&target, watch)?;
            flushed = copied;
        }
    }
    if copied != before.len() {
        return Err(io::ErrorKind::UnexpectedEof.into());
    }
    flush(&target, watch)?;
    if verify {
        source.seek(SeekFrom::Start(0))?;
        target.seek(SeekFrom::Start(0))?;
        let mut comparison = vec![0_u8; buffer.len()];
        let mut checked = 0;
        loop {
            checkpoint(watch)?;
            let count = source.read(&mut buffer)?;
            if count == 0 {
                break;
            }
            target.read_exact(&mut comparison[..count])?;
            if buffer[..count] != comparison[..count] {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "published file differs from its verified stage",
                ));
            }
            checked += count as u64;
            // Keep the publication silence timer live during requested read-back verification.
            watch.report(copied.saturating_add(checked));
        }
        if checked != copied {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
    }
    checkpoint(watch)?;
    // The completed stage remains the recovery copy until the destination is durable.
    if !same_file(from, &source)? {
        tracing::warn!(path = %from.display(), "publication stage no longer matches its open file");
        return Err(io::ErrorKind::AlreadyExists.into());
    }
    if !same_file(to, &target)? {
        tracing::warn!(path = %to.display(), "publication target no longer matches its open file");
        return Err(io::ErrorKind::AlreadyExists.into());
    }
    output.keep = true;
    if remove_stage {
        fs::remove_file(from)?;
    }
    Ok(copied)
}

/// A sync cannot be interrupted inside the kernel. Expose the phase to the bounded timeout
/// and honor pause/cancel on both sides; a byte heartbeat would hide a genuinely hung disk.
fn flush(file: &File, watch: &CopyWatch) -> io::Result<()> {
    checkpoint(watch)?;
    watch.set_flushing(true);
    let result = file.sync_all();
    watch.set_flushing(false);
    result?;
    checkpoint(watch)
}

/// Compare against the live descriptor after writing, not the empty file's cached identity.
/// Keep the descriptor alive for cleanup as well, so inode reuse cannot authorize deletion.
fn same_file(path: &Path, file: &File) -> io::Result<bool> {
    let path = fs::symlink_metadata(path)?;
    let opened = file.metadata()?;
    Ok(path.is_file() && (path.dev(), path.ino()) == (opened.dev(), opened.ino()))
}

fn checkpoint(watch: &CopyWatch) -> io::Result<()> {
    if watch.go_on() {
        Ok(())
    } else {
        Err(io::Error::from_raw_os_error(nix::libc::ECANCELED))
    }
}

#[cfg(test)]
#[path = "publication_tests.rs"]
mod tests;
