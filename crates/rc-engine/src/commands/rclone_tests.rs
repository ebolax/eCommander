use super::*;
use crate::{
    Command, Keymap,
    test_support::{headless_with_db, tree},
    user_commands::tc_names,
};
use serde_json::json;

#[tokio::test]
async fn rclone_sync_freezes_the_active_panels_selection_target_and_saved_settings() {
    use std::{fs, os::unix::fs::PermissionsExt as _};
    let left = tree(&[("unselected", "left")]);
    let right = tree(&[("a", "unselected"), ("b", "selected")]);
    let binary_root = tree(&[]);
    let binary = binary_root.path().join("rclone");
    fs::write(
        &binary,
        "#!/bin/sh\nif [ \"$1\" = version ]; then echo 'rclone vtest'; else echo '[]'; fi\n",
    )
    .unwrap();
    fs::set_permissions(&binary, fs::Permissions::from_mode(0o755)).unwrap();
    let engine = crate::test_support::open(left.path(), right.path()).await;
    assert!(engine.attach_db(rc_db::Db::open_in_memory().await.unwrap()));
    engine
        .dispatch(Command::SetSetting {
            key: RCLONE_CLEAN_METADATA_KEY.into(),
            value: json!(true),
        })
        .await
        .unwrap();
    engine
        .set_protected_setting(RCLONE_COMMAND_KEY, &json!(binary))
        .await
        .unwrap();
    engine
        .dispatch(Command::SetSetting {
            key: RCLONE_EXCLUDES_KEY.into(),
            value: json!("*.tmp"),
        })
        .await
        .unwrap();
    engine
        .dispatch(Command::SwitchActivePanel {
            panel: Some(PanelId::Right),
        })
        .await
        .unwrap();
    engine
        .dispatch(Command::ToggleSelection {
            panel: Some(PanelId::Right),
            names: vec!["b".into()],
        })
        .await
        .unwrap();
    let Outcome::Job(job) = engine
        .dispatch(Command::RcloneSync { panel: None })
        .await
        .unwrap()
    else {
        panic!("job")
    };
    let JobKind::RcloneSync { spec } = &job.kind else {
        panic!("rclone")
    };
    assert_eq!(spec.root.path, fs::canonicalize(right.path()).unwrap());
    assert_eq!(spec.target.path, fs::canonicalize(left.path()).unwrap());
    assert_eq!(
        spec.sources,
        vec![rc_vfs::VfsPath::local(spec.root.path.join("b"))]
    );
    assert_eq!(spec.excludes, "*.tmp");
    assert!(spec.clean_metadata);
    engine
        .dispatch(Command::SwitchActivePanel {
            panel: Some(PanelId::Left),
        })
        .await
        .unwrap();
    engine
        .dispatch(Command::SetSetting {
            key: RCLONE_EXCLUDES_KEY.into(),
            value: json!("*.bak"),
        })
        .await
        .unwrap();
    engine
        .dispatch(Command::SetSetting {
            key: RCLONE_CLEAN_METADATA_KEY.into(),
            value: json!(false),
        })
        .await
        .unwrap();
    let JobKind::RcloneSync { spec } = engine.ops().job(job.id).unwrap().kind else {
        panic!("rclone")
    };
    assert_eq!(spec.excludes, "*.tmp");
    assert!(
        spec.clean_metadata,
        "queued job keeps the captured cleanup preference"
    );
    assert_eq!(spec.target.path, fs::canonicalize(left.path()).unwrap());
    engine.ops().wait(job.id).await.unwrap();
}

#[tokio::test]
async fn missing_invalid_or_wrong_executable_refuses_sync_without_submitting_a_job() {
    let root = tree(&[("a.txt", "source")]);
    let engine = headless_with_db(root.path()).await;
    for (path, code) in [
        ("", "rclone_command_missing"),
        ("/not-an-installed-rclone", "rclone_command_invalid"),
        ("/bin/echo", "rclone_command_invalid"),
    ] {
        engine
            .set_protected_setting(RCLONE_COMMAND_KEY, &json!(path))
            .await
            .unwrap();
        let error = engine
            .dispatch(Command::RcloneSync { panel: None })
            .await
            .unwrap_err();
        assert_eq!(error.code(), code);
        assert!(engine.ops().jobs().is_empty());
    }
    assert_eq!(tc_names::row_of("cm_rclonesync"), Some("rclone.sync"));
    let mut keys = Keymap::standard();
    keys.assign("Meta+Shift+F8".parse().unwrap(), "rclone.sync")
        .unwrap();
    assert!(
        keys.bindings()
            .iter()
            .any(|binding| matches!(binding.command, Command::RcloneSync { .. }))
    );
}
