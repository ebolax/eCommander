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

#[test]
fn directory_rename_preserves_identity_and_refuses_taken_names() {
    let root = tempfile::tempdir().unwrap();
    let from = root.path().join("old");
    let to = root.path().join("new");
    fs::create_dir_all(from.join("nested")).unwrap();
    fs::write(from.join("nested/data"), b"payload").unwrap();
    let original = fs::metadata(&from).unwrap();
    fs::create_dir(&to).unwrap();
    let taken = fs::metadata(&to).unwrap();
    assert_eq!(
        rename_reserved(&from, &to, &original).unwrap_err().kind(),
        io::ErrorKind::AlreadyExists
    );
    assert!(same_entry(&taken, &fs::metadata(&to).unwrap()));
    fs::remove_dir(&to).unwrap();
    rename_reserved(&from, &to, &original).unwrap();
    assert!(same_entry(&original, &fs::metadata(&to).unwrap()));
    assert!(!from.exists());
    assert_eq!(fs::read(to.join("nested/data")).unwrap(), b"payload");
}

#[test]
fn failed_directory_rename_removes_only_its_empty_reservation() {
    let root = tempfile::tempdir().unwrap();
    let to = root.path().join("new");
    assert!(
        rename_reserved(
            &root.path().join("missing"),
            &to,
            &fs::metadata(root.path()).unwrap()
        )
        .is_err()
    );
    assert!(!to.exists());
    fs::write(&to, b"keep").unwrap();
    assert!(
        rename_reserved(
            &root.path().join("missing"),
            &to,
            &fs::metadata(root.path()).unwrap()
        )
        .is_err()
    );
    assert_eq!(fs::read(to).unwrap(), b"keep");
}

#[tokio::test]
#[ignore = "requires RC_TEST_EXFAT_DIR on a mounted exFAT test volume"]
async fn renames_populated_directory_on_exfat_without_replacing_an_empty_sibling() {
    use crate::Vfs as _;
    let volume = std::env::var_os("RC_TEST_EXFAT_DIR").expect("set RC_TEST_EXFAT_DIR");
    let root = tempfile::tempdir_in(volume).unwrap();
    let from = root.path().join("old");
    let to = root.path().join("new");
    fs::create_dir_all(from.join("nested")).unwrap();
    fs::write(from.join("nested/data"), b"keep").unwrap();
    assert!(
        nix::sys::statfs::statfs(&from)
            .unwrap()
            .filesystem_type_name()
            .eq_ignore_ascii_case("exfat")
    );
    fs::create_dir(&to).unwrap();
    assert!(matches!(
        LocalFs.rename_no_replace(&from, &to).await,
        Err(crate::VfsError::AlreadyExists { .. })
    ));
    fs::remove_dir(&to).unwrap();
    LocalFs.rename_no_replace(&from, &to).await.unwrap();
    assert!(!from.try_exists().unwrap());
    assert_eq!(fs::read(to.join("nested/data")).unwrap(), b"keep");
}

#[test]
fn reserved_move_changes_parents_without_copying_files_or_directories() {
    let root = tempfile::tempdir().unwrap();
    let out = root.path().join("out");
    fs::create_dir(&out).unwrap();
    for directory in [false, true] {
        let from = root.path().join("source");
        let to = out.join(if directory { "dir" } else { "file" });
        if directory {
            fs::create_dir(&from).unwrap();
            fs::write(from.join("nested"), b"data").unwrap();
        } else {
            fs::write(&from, b"data").unwrap();
        }
        let before = fs::symlink_metadata(&from).unwrap();
        rename_reserved(&from, &to, &before).unwrap();
        assert!(same_entry(&before, &fs::symlink_metadata(&to).unwrap()));
        assert!(!from.try_exists().unwrap());
        assert_eq!(
            fs::read(if directory { to.join("nested") } else { to }).unwrap(),
            b"data"
        );
    }
}

#[test]
fn file_reservation_refuses_existing_written_or_replaced_targets() {
    let root = tempfile::tempdir().unwrap();
    let from = root.path().join("source");
    let to = root.path().join("taken");
    fs::write(&from, b"source").unwrap();
    let original = fs::symlink_metadata(&from).unwrap();
    for replace in [false, true] {
        let claim = Reservation::create(&to, &original).unwrap();
        if replace {
            fs::remove_file(&to).unwrap();
            fs::write(&to, b"").unwrap();
        } else {
            fs::write(&to, b"someone else").unwrap();
        }
        let taken = fs::metadata(&to).unwrap();
        assert_eq!(
            claim.commit(&from, &original).unwrap_err().kind(),
            io::ErrorKind::AlreadyExists
        );
        assert_eq!(
            rename_reserved(&from, &to, &original).unwrap_err().kind(),
            io::ErrorKind::AlreadyExists
        );
        assert!(same_entry(&taken, &fs::metadata(&to).unwrap()));
        assert_eq!(fs::read(&from).unwrap(), b"source");
        assert_eq!(fs::metadata(&to).unwrap().len(), taken.len());
        fs::remove_file(&to).unwrap();
    }
}

#[test]
fn failed_file_rename_cleans_its_reservation_and_never_follows_links() {
    let root = tempfile::tempdir().unwrap();
    let from = root.path().join("source");
    let to = root.path().join("dest");
    fs::write(&from, b"source").unwrap();
    let original = fs::metadata(&from).unwrap();
    let claim = Reservation::create(&to, &original).unwrap();
    fs::rename(&from, root.path().join("moved")).unwrap();
    assert!(claim.commit(&from, &original).is_err());
    assert!(!to.try_exists().unwrap());
    fs::write(&from, b"new").unwrap();
    std::os::unix::fs::symlink(&from, &to).unwrap();
    assert!(rename_reserved(&from, &to, &fs::metadata(&from).unwrap()).is_err());
    assert!(to.is_symlink());
    assert_eq!(fs::read(&from).unwrap(), b"new");
}

#[tokio::test]
#[ignore = "requires RC_TEST_EXFAT_DIR on a mounted exFAT test volume"]
async fn exfat_moves_across_directories_and_restores_archive_backup() {
    use crate::Vfs as _;
    let volume = std::env::var_os("RC_TEST_EXFAT_DIR").expect("set RC_TEST_EXFAT_DIR");
    let root = tempfile::tempdir_in(volume).unwrap();
    let stage = tempfile::tempdir_in(root.path()).unwrap();
    let archive = root.path().join("data.zip.001");
    let backup = stage.path().join("old-0");
    fs::write(&archive, b"old").unwrap();
    LocalFs.rename_no_replace(&archive, &backup).await.unwrap();
    LocalFs.rename_no_replace(&backup, &archive).await.unwrap();
    assert_eq!(fs::read(archive).unwrap(), b"old");
    let dir = root.path().join("folder");
    fs::create_dir(&dir).unwrap();
    fs::write(dir.join("file"), b"nested").unwrap();
    let out = stage.path().join("folder");
    LocalFs.rename_no_replace(&dir, &out).await.unwrap();
    assert_eq!(fs::read(out.join("file")).unwrap(), b"nested");
}
