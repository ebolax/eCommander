//! All native pointers stay inside synchronous calls and borrow live Rust-owned storage.
use nix::libc;
use std::{
    ffi::CString,
    fs::File,
    io,
    os::{fd::AsRawFd, unix::ffi::OsStrExt},
    path::Path,
};

/// sys/clonefile.h: caller ownership and inherited destination ACLs.
const CLONE_NOOWNERCOPY: u32 = 0x0002;

pub(super) fn try_clone(source: &File, target: &Path) -> io::Result<bool> {
    let stat = nix::sys::stat::fstat(source).map_err(io::Error::from)?;
    // Clone also copies xattrs/flags. User/file-provider attributes use the resumable stream;
    // immutable and other flagged files must never create an unremovable cloned part.
    if stat.st_flags != 0 || !clone_attributes_safe(source) {
        return Ok(false);
    }
    let target = CString::new(target.as_os_str().as_bytes())?;
    // SAFETY: borrowed source descriptor and live NUL-terminated target path. Clone creation
    // is exclusive, and cannot replace an existing destination or symlink.
    let result = unsafe {
        libc::fclonefileat(
            source.as_raw_fd(),
            libc::AT_FDCWD,
            target.as_ptr(),
            CLONE_NOOWNERCOPY,
        )
    };
    if result == 0 {
        return Ok(true);
    }
    let error = io::Error::last_os_error();
    if error.kind() == io::ErrorKind::AlreadyExists {
        Err(error)
    } else {
        Ok(false)
    }
}

fn clone_attributes_safe(source: &File) -> bool {
    // SAFETY: borrowed live descriptor; null/zero obtains the required byte count only.
    let size = unsafe { libc::flistxattr(source.as_raw_fd(), std::ptr::null_mut(), 0, 0) };
    if !(0..=65536).contains(&size) {
        return false;
    }
    if size == 0 {
        return true;
    }
    let mut names = vec![0_u8; size as usize];
    // SAFETY: the buffer has the advertised size. An attribute list that grows causes ERANGE
    // and falls back to data copying, never an out-of-bounds write.
    let read = unsafe {
        libc::flistxattr(
            source.as_raw_fd(),
            names.as_mut_ptr().cast(),
            names.len(),
            0,
        )
    };
    if read < 0 {
        return false;
    }
    // macOS adds provenance to newly created files itself, including ordinary streamed output.
    // It is opaque system bookkeeping, not source content/user metadata to copy or strip.
    names[..read as usize]
        .split(|&b| b == 0)
        .filter(|name| !name.is_empty())
        .all(|name| name == b"com.apple.provenance")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn user_attributes_decline_cloning_without_creating_a_destination() {
        let dir = tempfile::tempdir().expect("dir");
        let source = File::create(dir.path().join("source")).expect("source");
        let name = c"com.ecommander.copy-test";
        let value = b"do not silently copy source attributes";
        // SAFETY: live descriptor/C string and a value buffer with its exact byte length.
        let set = unsafe {
            libc::fsetxattr(
                source.as_raw_fd(),
                name.as_ptr(),
                value.as_ptr().cast(),
                value.len(),
                0,
                0,
            )
        };
        assert_eq!(set, 0, "{}", io::Error::last_os_error());
        let target = dir.path().join("target");
        assert!(!try_clone(&source, &target).expect("eligibility"));
        assert!(!target.exists());
    }
}
