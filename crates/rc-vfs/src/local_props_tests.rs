//! Links, details and property changes on every platform (RC-020-06).

use std::time::{Duration, SystemTime};

use super::{establish_access_time, write};
use crate::{LinkKind, LocalFs, MemoryFs, PropertyChange, Vfs, VfsError, WriteMode};

#[path = "local_props_unix_tests.rs"]
mod unix;

#[tokio::test]
async fn a_hard_link_is_a_second_name_counted_as_one_file() {
    let dir = tempfile::tempdir().expect("tempdir");
    let fs = LocalFs::new();
    let file = dir.path().join("data.bin");
    write(&fs, &file, WriteMode::CreateNew, b"twelve bytes").await;
    let link = dir.path().join("again.bin");
    fs.create_link(&link, &file, LinkKind::Hardlink)
        .await
        .expect("hard link");

    let listed = fs.list_details(dir.path()).await.expect("list");
    assert_eq!(listed.len(), 2);
    let ids: Vec<_> = listed.iter().map(|(_, details)| details.id).collect();
    assert!(ids[0].is_some(), "{listed:?}");
    assert_eq!(ids[0], ids[1], "one file under two names");
    assert!(listed.iter().all(|(_, details)| details.links == Some(2)));
}

#[tokio::test]
async fn a_lone_file_has_no_identity() {
    let dir = tempfile::tempdir().expect("tempdir");
    let fs = LocalFs::new();
    let file = dir.path().join("alone.txt");
    write(&fs, &file, WriteMode::CreateNew, b"x").await;
    let details = fs.details(&file).await.expect("details");
    assert_eq!(details.id, None);
}

#[tokio::test]
async fn links_never_replace_and_hard_links_take_no_directory() {
    let dir = tempfile::tempdir().expect("tempdir");
    let fs = LocalFs::new();
    let file = dir.path().join("file");
    let taken = dir.path().join("taken");
    write(&fs, &file, WriteMode::CreateNew, b"a").await;
    write(&fs, &taken, WriteMode::CreateNew, b"b").await;
    for kind in [LinkKind::Hardlink, LinkKind::Symlink] {
        assert!(matches!(
            fs.create_link(&taken, &file, kind).await,
            Err(VfsError::AlreadyExists { .. })
        ));
    }
    fs.mkdir(&dir.path().join("sub"), false)
        .await
        .expect("mkdir");
    assert!(matches!(
        fs.create_link(
            &dir.path().join("h"),
            &dir.path().join("sub"),
            LinkKind::Hardlink
        )
        .await,
        Err(VfsError::IsADirectory { .. })
    ));
    assert!(matches!(
        fs.create_link(
            &dir.path().join("h"),
            &dir.path().join("none"),
            LinkKind::Hardlink
        )
        .await,
        Err(VfsError::NotFound { .. })
    ));
}

#[tokio::test]
async fn a_shortcut_is_named_lnk() {
    let dir = tempfile::tempdir().expect("tempdir");
    let fs = LocalFs::new();
    let file = dir.path().join("file");
    write(&fs, &file, WriteMode::CreateNew, b"a").await;
    assert!(matches!(
        fs.create_link(
            &dir.path().join("file - shortcut"),
            &file,
            LinkKind::Shortcut
        )
        .await,
        Err(VfsError::InvalidPath { .. })
    ));
}

#[tokio::test]
async fn the_modification_time_is_set_with_the_attributes() {
    let dir = tempfile::tempdir().expect("tempdir");
    let fs = LocalFs::new();
    let file = dir.path().join("file");
    write(&fs, &file, WriteMode::CreateNew, b"a").await;
    let then = SystemTime::UNIX_EPOCH + Duration::from_secs(1_600_000_000);
    let change = PropertyChange {
        readonly: Some(true),
        modified: Some(then),
        ..PropertyChange::default()
    };
    fs.set_properties(&file, change).await.expect("set");
    let entry = fs.stat(&file).await.expect("stat");
    assert_eq!(entry.modified, Some(then));
    assert!(entry.attributes.readonly);
    let writable = PropertyChange {
        readonly: Some(false),
        ..PropertyChange::default()
    };
    fs.set_properties(&file, writable).await.expect("writable");
    assert!(!fs.stat(&file).await.expect("stat").attributes.readonly);
}

#[tokio::test]
async fn a_backend_without_links_says_so_and_refuses() {
    let fs = MemoryFs::new();
    let capabilities = fs.property_capabilities();
    assert!(!capabilities.links.any());
    assert!(!capabilities.windows_flags && !capabilities.set_created);
    fs.mkdir(std::path::Path::new("/d"), false)
        .await
        .expect("mkdir");
    for kind in LinkKind::ALL {
        assert!(matches!(
            fs.create_link(std::path::Path::new("/l"), std::path::Path::new("/d"), kind)
                .await,
            Err(VfsError::Unsupported { .. })
        ));
    }
    let hidden = PropertyChange {
        hidden: Some(true),
        ..PropertyChange::default()
    };
    assert!(matches!(
        fs.set_properties(std::path::Path::new("/d"), hidden).await,
        Err(VfsError::Unsupported { .. })
    ));
}

#[tokio::test]
async fn local_names_its_link_kinds() {
    let links = LocalFs::new().property_capabilities().links;
    assert!(links.symlink && links.hardlink);
    // A shortcut (.lnk) and a junction are Windows' kinds; macOS makes neither.
    assert!(!links.junction && !links.shortcut);
}

/// `set_mtime` and `set_properties` change a file's and a folder's modification time and leave
/// the access time alone (RC-110-45). Each operation is checked separately without resetting it.
#[tokio::test]
async fn the_modification_time_is_set_on_a_file_and_a_folder_and_keeps_the_access_time() {
    let dir = tempfile::tempdir().expect("tempdir");
    let fs = LocalFs::new();
    let file = dir.path().join("file");
    write(&fs, &file, WriteMode::CreateNew, b"a").await;
    let folder = dir.path().join("folder");
    fs.mkdir(&folder, false).await.expect("mkdir");
    let accessed = SystemTime::UNIX_EPOCH + Duration::from_secs(1_500_000_000);
    let first = SystemTime::UNIX_EPOCH + Duration::from_secs(1_600_000_000);
    let second = SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000);
    for path in [&file, &folder] {
        establish_access_time(path, accessed).await;
        fs.set_mtime(path, first).await.expect("set_mtime");
        let metadata = std::fs::metadata(path).unwrap();
        assert_eq!(metadata.modified().unwrap(), first);
        assert_eq!(
            metadata.accessed().unwrap(),
            accessed,
            "set_mtime changed atime: {}",
            path.display()
        );
        let entry = fs.stat(path).await.expect("stat");
        assert_eq!(entry.modified, Some(first));
        assert_eq!(entry.accessed, Some(accessed));
        assert_eq!(
            std::fs::metadata(path).unwrap().accessed().unwrap(),
            accessed,
            "stat changed atime: {}",
            path.display()
        );
        let change = PropertyChange {
            modified: Some(second),
            ..PropertyChange::default()
        };
        fs.set_properties(path, change)
            .await
            .expect("set_properties");
        let metadata = std::fs::metadata(path).unwrap();
        assert_eq!(metadata.modified().unwrap(), second);
        assert_eq!(
            metadata.accessed().unwrap(),
            accessed,
            "set_properties changed atime: {}",
            path.display()
        );
    }
}

#[tokio::test]
async fn setting_the_time_of_nothing_is_not_found() {
    let dir = tempfile::tempdir().expect("tempdir");
    let missing = dir.path().join("none");
    assert!(matches!(
        LocalFs::new().set_mtime(&missing, SystemTime::now()).await,
        Err(VfsError::NotFound { .. })
    ));
}
