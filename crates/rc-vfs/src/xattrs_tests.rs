use super::*;
use std::{ffi::CStr, fs, os::unix::fs::symlink};

fn set(path: &Path, name: &CStr, value: &[u8]) {
    let file = File::open(path).unwrap();
    // SAFETY: live descriptor, NUL-terminated name and exactly value.len() readable bytes.
    let result = unsafe {
        libc::fsetxattr(
            file.as_raw_fd(),
            name.as_ptr(),
            value.as_ptr().cast(),
            value.len(),
            0,
            0,
        )
    };
    assert_eq!(result, 0, "{}", io::Error::last_os_error());
}

#[test]
fn xattrs_remove_only_one_on_files_and_directories() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("file");
    fs::write(&path, b"contents").unwrap();
    for target in [path.as_path(), dir.path()] {
        set(target, c"com.ecommander.test-a", b"hello");
        set(target, c"com.ecommander.test-b", &[0, 255]);
        let snapshot = Snapshot::read(target).unwrap();
        let index = snapshot
            .names
            .iter()
            .position(|a| a.as_c_str() == c"com.ecommander.test-a")
            .unwrap();
        snapshot.remove(index).unwrap();
        let after = Snapshot::read(target).unwrap();
        assert!(
            !after
                .names
                .iter()
                .any(|a| a.as_c_str() == c"com.ecommander.test-a")
        );
        assert!(
            after
                .names
                .iter()
                .any(|a| a.as_c_str() == c"com.ecommander.test-b")
        );
    }
    assert_eq!(fs::read(path).unwrap(), b"contents");
}

#[test]
fn xattrs_reject_replacement_and_symlink() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("file");
    let old = dir.path().join("old");
    fs::write(&path, b"").unwrap();
    set(&path, c"com.ecommander.test", b"test");
    let snapshot = Snapshot::read(&path).unwrap();
    let index = snapshot
        .names
        .iter()
        .position(|a| a.as_c_str() == c"com.ecommander.test")
        .unwrap();
    fs::rename(&path, &old).unwrap();
    fs::write(&path, b"").unwrap();
    set(&path, c"com.ecommander.test", b"test");
    assert!(snapshot.remove(index).is_err());
    fs::remove_file(&path).unwrap();
    symlink(&old, &path).unwrap();
    assert!(snapshot.remove(index).is_err());
    assert!(Snapshot::read(&path).is_err());
}
