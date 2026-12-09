use super::*;
#[tokio::test]
async fn creates_owned_file_and_preserves_exclusive_creation() {
    use std::io::Write;
    use std::os::unix::fs::MetadataExt;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("literal '$(no)\u{00e9}.txt");
    let uid = getuid();
    let gid = nix::unistd::getgid();
    let mut file = execute(
        Request::Open {
            path: path.clone(),
            mode: 1,
        },
        uid,
        gid,
    )
    .await
    .unwrap()
    .unwrap();
    file.write_all(b"keep").unwrap();
    assert_eq!(file.metadata().unwrap().uid(), uid.as_raw());
    assert_eq!(
        execute(
            Request::Open {
                path: path.clone(),
                mode: 1
            },
            uid,
            gid
        )
        .await
        .unwrap_err()
        .kind(),
        io::ErrorKind::AlreadyExists
    );
    assert_eq!(std::fs::read(&path).unwrap(), b"keep");
    execute(
        Request::Open {
            path: path.clone(),
            mode: 2,
        },
        uid,
        gid,
    )
    .await
    .unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), b"");
}
#[tokio::test]
async fn refuses_relative_paths_and_symlink_writes() {
    use std::os::unix::fs::symlink;
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("target");
    let link = dir.path().join("link");
    std::fs::write(&target, b"untouched").unwrap();
    symlink(&target, &link).unwrap();
    for path in [link, "relative".into(), dir.path().join("../escape")] {
        assert!(
            execute(
                Request::Open { path, mode: 2 },
                getuid(),
                nix::unistd::getgid()
            )
            .await
            .is_err()
        );
    }
    assert_eq!(std::fs::read(target).unwrap(), b"untouched");
}
#[tokio::test]
async fn recursive_mkdir_rename_and_nonrecursive_delete() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a/b");
    let uid = getuid();
    let gid = nix::unistd::getgid();
    execute(
        Request::Mkdir {
            path: path.clone(),
            recursive: true,
        },
        uid,
        gid,
    )
    .await
    .unwrap();
    std::fs::write(path.join("file"), b"value").unwrap();
    assert!(
        execute(
            Request::Remove {
                path: path.clone(),
                directory: true,
                recursive: false
            },
            uid,
            gid
        )
        .await
        .is_err()
    );
    let target = dir.path().join("target");
    std::fs::write(&target, b"keep").unwrap();
    assert_eq!(
        rename_exclusive(&path.join("file"), &target)
            .unwrap_err()
            .kind(),
        io::ErrorKind::AlreadyExists
    );
    assert_eq!(std::fs::read(&target).unwrap(), b"keep");
    execute(
        Request::Remove {
            path,
            directory: true,
            recursive: true,
        },
        uid,
        gid,
    )
    .await
    .unwrap();
}
#[tokio::test]
async fn trash_preserves_items_and_collision_targets() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("Trash");
    std::fs::create_dir(&folder).unwrap();
    std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o700)).unwrap();
    let source = dir.path().join("file");
    std::fs::write(&source, b"new").unwrap();
    std::fs::write(folder.join("file"), b"old").unwrap();
    execute(
        Request::Trash {
            path: source.clone(),
            folder: folder.clone(),
        },
        getuid(),
        nix::unistd::getgid(),
    )
    .await
    .unwrap();
    assert!(!source.exists());
    assert_eq!(std::fs::read(folder.join("file")).unwrap(), b"old");
    assert_eq!(std::fs::read(folder.join("file (1)")).unwrap(), b"new");
}
