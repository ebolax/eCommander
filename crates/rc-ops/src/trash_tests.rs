use super::{SystemTrash, Trash};

#[tokio::test]
async fn a_file_goes_into_the_trash() {
    assert!(SystemTrash::for_this_platform().is_some());
    let dir = tempfile::tempdir().expect("tempdir");
    let file = dir.path().join("rc-ops-trash-test.txt");
    std::fs::write(&file, b"bin").expect("write");
    SystemTrash.trash(&file).await.expect("trashed");
    assert!(!file.exists());
}

#[tokio::test]
async fn a_link_goes_into_the_trash_and_its_target_stays() {
    let dir = tempfile::tempdir().expect("tempdir");
    let target = dir.path().join("kept");
    std::fs::create_dir(&target).expect("target");
    let link = dir.path().join("rc-ops-trash-link");
    std::os::unix::fs::symlink(&target, &link).expect("link");
    SystemTrash.trash(&link).await.expect("trashed");
    assert!(std::fs::symlink_metadata(&link).is_err());
    assert!(target.is_dir());
}

#[tokio::test]
async fn a_missing_entry_is_a_file_system_error() {
    let dir = tempfile::tempdir().expect("tempdir");
    let refused = SystemTrash
        .trash(&dir.path().join("gone"))
        .await
        .expect_err("missing");
    assert_ne!(refused.code(), "trash_failed");
}
