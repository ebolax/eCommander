use super::*;

#[test]
fn missing_destination_uses_the_existing_parent_volume() {
    let root = tempfile::tempdir().unwrap();
    assert_eq!(
        atomic_publish_supported(root.path()),
        atomic_publish_supported(&root.path().join("missing/deeper/file"))
    );
}
