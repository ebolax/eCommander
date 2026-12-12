use super::*;
use std::cell::Cell;

const LISTED: &str = "tokeng\u{306}zer.bok";
const STORED: &str = "token\u{11f}zer.bok";

#[test]
fn changes_only_the_leaf_in_either_direction() {
    let parent = Path::new("c\u{327}ze");
    let listed = parent.join(LISTED);
    let stored = parent.join(STORED);
    assert_eq!(alternate_name(&listed).unwrap(), stored);
    assert_eq!(alternate_name(&stored).unwrap(), listed);
    assert!(alternate_name(&parent.join("plain")).is_none());
    assert!(alternate_name(&listed.join(".")).is_none());
}

#[test]
fn missing_listed_spelling_retries_once_using_composed_name() {
    let calls = Cell::new(0);
    retry(
        Path::new(LISTED),
        |path| {
            calls.set(calls.get() + 1);
            match calls.get() {
                1 => {
                    assert_eq!(path, Path::new(LISTED));
                    Err(io::ErrorKind::NotFound.into())
                }
                2 => {
                    assert_eq!(path, Path::new(STORED));
                    Ok(())
                }
                _ => panic!("unexpected additional attempt"),
            }
        },
        alternate_name,
    )
    .unwrap();
    assert_eq!(calls.get(), 2);
}

#[test]
fn skips_lookup_on_success_or_permission_error_and_preserves_missing_errors() {
    let path = Path::new(LISTED);
    retry(path, |_| Ok(()), |_| panic!("already removed")).unwrap();
    let error = retry(
        path,
        |_| Err(io::ErrorKind::PermissionDenied.into()),
        |_| panic!("permission"),
    )
    .unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::PermissionDenied);
    let error = retry(
        path,
        |_| Err(io::Error::new(io::ErrorKind::NotFound, "original")),
        |_| None,
    )
    .unwrap_err();
    assert_eq!(error.to_string(), "original");
}

#[test]
fn distinct_files_and_links_are_not_the_same_entry() {
    let dir = tempfile::tempdir().unwrap();
    let first = dir.path().join(LISTED);
    let second = dir.path().join("second");
    let link = dir.path().join("link");
    fs::write(&first, b"a").unwrap();
    fs::write(&second, b"a").unwrap();
    std::os::unix::fs::symlink(&first, &link).unwrap();
    let original = fs::symlink_metadata(&first).unwrap();
    assert!(same_entry(
        &original,
        &fs::symlink_metadata(&first).unwrap()
    ));
    for other in [second, link] {
        assert!(!same_entry(
            &original,
            &fs::symlink_metadata(other).unwrap()
        ));
    }
    if nix::sys::statfs::statfs(&first)
        .unwrap()
        .filesystem_type_name()
        != "exfat"
    {
        assert!(LocalFs::exfat_delete_alternative(&first, &original).is_none());
    }
}

#[test]
#[ignore = "requires RC_TEST_EXFAT_DIR on a mounted exFAT test volume"]
fn removes_listed_files_and_empty_directories_on_exfat() {
    let volume = std::env::var_os("RC_TEST_EXFAT_DIR").expect("set RC_TEST_EXFAT_DIR");
    let root = tempfile::tempdir_in(volume).unwrap();
    assert_eq!(
        nix::sys::statfs::statfs(root.path())
            .unwrap()
            .filesystem_type_name(),
        "exfat"
    );
    for name in [STORED, LISTED] {
        let path = root.path().join(name);
        fs::write(&path, b"test").unwrap();
        let listed = root.path().join(LISTED);
        super::super::unix::remove_file(&listed).unwrap();
        assert!(!path.try_exists().unwrap());
        fs::create_dir(&path).unwrap();
        remove(&listed, |p| fs::remove_dir(p)).unwrap();
        assert!(!path.try_exists().unwrap());
    }
}
