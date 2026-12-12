//! Preserve macOS security metadata on the replacement without copying archive data.
use nix::libc;
use std::{
    fs::{File, FileTimes, OpenOptions},
    io,
    os::{
        fd::AsRawFd,
        unix::fs::{MetadataExt, OpenOptionsExt},
    },
    path::Path,
};

#[allow(
    unsafe_code,
    reason = "macOS fcopyfile copies ACLs and extended attributes between live file descriptors"
)]
pub(super) fn preserve(old: &Path, new: &File) -> io::Result<()> {
    let source = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW)
        .open(old)?;
    let original = source.metadata()?;
    let modified = new.metadata()?.modified()?;
    // SAFETY: both descriptors remain borrowed for the synchronous call. A null
    // state requests system-managed storage. COPYFILE_METADATA excludes data.
    let result = unsafe {
        libc::fcopyfile(
            source.as_raw_fd(),
            new.as_raw_fd(),
            std::ptr::null_mut(),
            libc::COPYFILE_METADATA,
        )
    };
    if result != 0 {
        return Err(io::Error::last_os_error());
    }
    preserve_quarantine(&source, new)?;
    new.set_times(FileTimes::new().set_modified(modified))?;
    let actual = new.metadata()?;
    if (original.uid(), original.gid(), original.mode() & 0o777)
        != (actual.uid(), actual.gid(), actual.mode() & 0o777)
    {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "archive ownership or permissions changed",
        ));
    }
    Ok(())
}

// fcopyfile can synthesize a new quarantine timestamp and drop the original
// download agent. Restore the original record, including its event identifier.
#[allow(
    unsafe_code,
    reason = "macOS descriptor-based quarantine attribute access"
)]
fn preserve_quarantine(source: &File, new: &File) -> io::Result<()> {
    let key = c"com.apple.quarantine";
    let read = |buffer: &mut [u8]| {
        // SAFETY: the name is NUL terminated and the live descriptor and
        // mutable buffer are valid throughout the call. Zero length asks for size.
        unsafe {
            libc::fgetxattr(
                source.as_raw_fd(),
                key.as_ptr(),
                buffer.as_mut_ptr().cast(),
                buffer.len(),
                0,
                0,
            )
        }
    };
    let size = read(&mut []);
    if size < 0 {
        let error = io::Error::last_os_error();
        return match error.raw_os_error() {
            Some(libc::ENOATTR | libc::ENOTSUP) => Ok(()),
            _ => Err(error),
        };
    }
    let mut value = vec![0u8; size as usize];
    let got = read(&mut value);
    if got < 0 {
        return Err(io::Error::last_os_error());
    }
    if got != size {
        return Err(io::Error::other(
            "quarantine attribute changed during archive update",
        ));
    }
    // SAFETY: the live target descriptor, C string and exact input slice
    // stay valid until the synchronous write returns.
    if unsafe {
        libc::fsetxattr(
            new.as_raw_fd(),
            key.as_ptr(),
            value.as_ptr().cast(),
            value.len(),
            0,
            0,
        )
    } != 0
    {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}
