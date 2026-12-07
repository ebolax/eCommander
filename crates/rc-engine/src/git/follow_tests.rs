use super::*;

#[tokio::test]
async fn removed_program_setting_is_unavailable_and_cannot_override_discovered_git() {
    let dir = tempfile::tempdir().unwrap();
    let engine = Engine::headless(VfsPath::local(dir.path())).await.unwrap();
    let db = rc_db::Db::open_in_memory().await.unwrap();
    // Older settings files may still contain this key. It must never select a program.
    let removed = "panels.git_program";
    db.set(removed, "/old/custom/git").await.unwrap();
    assert!(engine.attach_db(db));
    let discovered = PathBuf::from("/usr/bin/git");
    engine
        .inner
        .git
        .program
        .set(Some(discovered.clone()))
        .unwrap();
    assert_eq!(engine.git_program(), Some(discovered));
    assert!(crate::settings::setting(removed).is_none());
    assert!(engine.get_settings(Some(removed)).await.is_err());
    assert!(
        engine
            .set_protected_setting(removed, &serde_json::json!("/new/custom/git"))
            .await
            .is_err()
    );
}
