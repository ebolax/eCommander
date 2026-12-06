use crate::{Command, Keymap, Overrides, user_commands::tc_names};

#[test]
fn removed_archive_test_is_unavailable_to_commands_and_saved_shortcuts() {
    assert!(
        serde_json::from_value::<Command>(serde_json::json!({
            "command": "archive.test", "params": {"paths": ["backup.zip"]}
        }))
        .is_err()
    );
    assert!(tc_names::row_of("cm_testarchive").is_none());
    assert!(
        Keymap::standard()
            .holder(&"Alt+Shift+F9".parse().unwrap())
            .is_none()
    );
    let (map, stale) =
        Keymap::with_overrides(&Overrides::parse("Meta+Shift+F12=archive.test").unwrap());
    assert_eq!(stale.len(), 1);
    assert!(map.holder(&"Meta+Shift+F12".parse().unwrap()).is_none());
    assert!(
        serde_json::from_value::<rc_ops::JobKind>(serde_json::json!({
            "op": "test_archive", "archive": rc_vfs::VfsPath::local("backup.zip")
        }))
        .is_err()
    );
}
