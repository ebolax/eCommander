use super::*;

#[tokio::test]
async fn removed_own_drive_setting_cannot_enable_same_drive_following() {
    let root = tempfile::tempdir().unwrap();
    let engine = Engine::headless(VfsPath::local(root.path())).await.unwrap();
    let db = rc_db::Db::open_in_memory().await.unwrap();
    let removed = "drives.follow_on_own_drive";
    db.set(removed, &true).await.unwrap();
    db.set(FOLLOW_OTHER_PANEL_KEY, &true).await.unwrap();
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
    assert_eq!(engine.followed_dir(PanelId::Left, "server:41").await, None);

    // The separate setting still follows the other panel when switching to its drive.
    engine.state().panel_mut(PanelId::Left).path = VfsPath::local(root.path());
    assert_eq!(
        engine.followed_dir(PanelId::Left, "server:41").await,
        Some(other)
    );
    db.set(FOLLOW_OTHER_PANEL_KEY, &false).await.unwrap();
    assert_eq!(engine.followed_dir(PanelId::Left, "server:41").await, None);
}
