use super::*;

#[tokio::test]
async fn removed_own_drive_setting_cannot_enable_same_drive_following() {
    let root = tempfile::tempdir().unwrap();
    let engine = Engine::headless(VfsPath::local(root.path())).await.unwrap();
    let db = rc_db::Db::open_in_memory().await.unwrap();
    let removed = "drives.follow_on_own_drive";
    db.set(removed, &true).await.unwrap();
    assert!(engine.attach_db(db.clone()));
    assert!(crate::settings::setting(removed).is_none());
    assert!(engine.get_settings(Some(removed)).await.is_err());

    // A server's identity is a drive identity too; no connection needs to be opened here.
    let other = VfsPath {
        backend: BackendId::Sftp { connection_id: 41 },
        path: "/other".into(),
    };
    {
        let mut state = engine.state();
        state.panel_mut(PanelId::Left).path = VfsPath {
            backend: other.backend.clone(),
            path: "/own".into(),
        };
        state.panel_mut(PanelId::Right).path = other.clone();
    }
    assert_eq!(engine.followed_dir(PanelId::Left, "server:41"), None);

    // The separate setting still follows the other panel when switching to its drive.
    engine.state().panel_mut(PanelId::Left).path = VfsPath::local(root.path());
    assert_eq!(engine.followed_dir(PanelId::Left, "server:41"), Some(other));
}

#[tokio::test]
async fn drive_switch_defaults_and_legacy_choices_match_the_settings_dialog() {
    let root = tempfile::tempdir().unwrap();
    let engine = Engine::headless(VfsPath::local(root.path())).await.unwrap();
    let db = rc_db::Db::open_in_memory().await.unwrap();
    assert!(engine.attach_db(db.clone()));
    for (legacy, expected) in [
        (None, "last_visited"),
        (Some(false), "last_visited"),
        (Some(true), "other_panel"),
    ] {
        if let Some(value) = legacy {
            db.set("drives.follow_other_panel", &value).await.unwrap();
        }
        let Outcome::Settings { settings } = engine.get_settings(None).await.unwrap() else {
            panic!("missing settings");
        };
        let row = settings
            .iter()
            .find(|row| row.key == DRIVE_SWITCH_KEY)
            .unwrap();
        assert_eq!(row.default, "last_visited");
        assert_eq!(row.value, expected);
        assert_eq!(
            stored_setting(&db, DRIVE_SWITCH_KEY).await.unwrap(),
            expected
        );
    }
    engine
        .set_setting(DRIVE_SWITCH_KEY, &"root".into())
        .await
        .unwrap();
    assert_eq!(stored_setting(&db, DRIVE_SWITCH_KEY).await.unwrap(), "root");
    let Outcome::Settings { settings } = engine.get_settings(Some(DRIVE_SWITCH_KEY)).await.unwrap()
    else {
        panic!("missing settings");
    };
    assert_eq!(settings[0].value, "root");
    assert!(
        engine
            .set_setting(DRIVE_SWITCH_KEY, &"unknown".into())
            .await
            .is_err()
    );
}

#[tokio::test]
async fn drive_switch_uses_the_live_choice_and_falls_back_to_the_volume_root() {
    use std::sync::Arc;
    let temp = tempfile::tempdir().unwrap();
    let a = temp.path().join("a");
    let b = temp.path().join("b");
    let last = a.join("last");
    let other = a.join("other");
    for path in [&last, &other, &b] {
        std::fs::create_dir_all(path).unwrap();
    }
    let drives = drives::fake::FakeDrives::default()
        .with("a", DriveKind::Fixed, &a)
        .with("b", DriveKind::Fixed, &b);
    let engine = Engine::open_with(
        VfsPath::local(&b),
        VfsPath::local(&other),
        Arc::new(drives),
        crate::DETAIL_TIMEOUT,
    )
    .await
    .unwrap();
    assert!(engine.attach_db(rc_db::Db::open_in_memory().await.unwrap()));
    let left = PanelId::Left;
    engine.change_drive(Some(left), "a").await.unwrap();
    assert_eq!(engine.state().panel(left).path, VfsPath::local(&a));
    for (choice, expected) in [
        (None, &last),
        (Some("other_panel"), &other),
        (Some("root"), &a),
        (Some("last_visited"), &last),
    ] {
        engine.show_path(left, VfsPath::local(&last)).await.unwrap();
        engine.change_drive(Some(left), "b").await.unwrap();
        if let Some(choice) = choice {
            engine
                .set_setting(DRIVE_SWITCH_KEY, &choice.into())
                .await
                .unwrap();
        }
        engine.change_drive(Some(left), "a").await.unwrap();
        assert_eq!(engine.state().panel(left).path, VfsPath::local(expected));
    }
    // The other panel is on B, so its folder cannot replace A's remembered folder.
    engine
        .show_path(PanelId::Right, VfsPath::local(&b))
        .await
        .unwrap();
    engine
        .set_setting(DRIVE_SWITCH_KEY, &"other_panel".into())
        .await
        .unwrap();
    engine.change_drive(Some(left), "b").await.unwrap();
    engine.change_drive(Some(left), "a").await.unwrap();
    assert_eq!(engine.state().panel(left).path, VfsPath::local(&last));
    engine.change_drive(Some(left), "b").await.unwrap();
    std::fs::remove_dir(&last).unwrap();
    engine.change_drive(Some(left), "a").await.unwrap();
    assert_eq!(engine.state().panel(left).path, VfsPath::local(&a));
}
