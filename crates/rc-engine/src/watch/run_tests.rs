use super::*;

#[tokio::test]
async fn legacy_exclusions_are_ignored_and_remaining_watch_controls_still_apply() {
    let root = tempfile::tempdir().unwrap();
    let engine = Engine::headless(VfsPath::local(root.path())).await.unwrap();
    let db = rc_db::Db::open_in_memory().await.unwrap();
    // A previous settings file can still contain the removed drive-letter list.
    let removed = "panels.watch_exclude";
    db.set(removed, "DE\\").await.unwrap();
    db.set(WATCH_KEY, &true).await.unwrap();
    db.set(WATCH_NETWORK_KEY, &true).await.unwrap();
    assert!(engine.attach_db(db.clone()));
    assert!(crate::settings::setting(removed).is_none());
    assert!(engine.get_settings(Some(removed)).await.is_err());
    let path = VfsPath::local(root.path());
    let shown = Shown {
        path: &path,
        files: true,
        plain: true,
    };
    let settings = settings_of(&engine).await;
    assert_eq!(choose::mode(shown, false, &settings), Some(Mode::Native));
    assert_eq!(choose::mode(shown, true, &settings), Some(Mode::Native));

    db.set(WATCH_NETWORK_KEY, &false).await.unwrap();
    let settings = settings_of(&engine).await;
    assert_eq!(choose::mode(shown, true, &settings), None);
    assert_eq!(choose::mode(shown, false, &settings), Some(Mode::Native));
    assert_eq!(
        choose::mode(
            Shown {
                files: false,
                ..shown
            },
            false,
            &settings
        ),
        None
    );
    assert_eq!(
        choose::mode(
            Shown {
                plain: false,
                ..shown
            },
            false,
            &settings
        ),
        None
    );

    db.set(WATCH_KEY, &false).await.unwrap();
    assert_eq!(
        choose::mode(shown, false, &settings_of(&engine).await),
        None
    );
}
