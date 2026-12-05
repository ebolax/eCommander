use super::*;
use rc_db::Db;

#[tokio::test]
async fn viewer_uses_system_default_unless_configured_and_alt_always_uses_default() {
    let dir = tempfile::tempdir().unwrap();
    let engine = Engine::headless(VfsPath::local(dir.path())).await.unwrap();
    let db = Db::open_in_memory().await.unwrap();
    assert!(engine.attach_db(db.clone()));

    assert_eq!(engine.external_program(ExternalProgram::Viewer).await, None);
    db.set(VIEWER_KEY, "/Applications/Preview.app")
        .await
        .unwrap();
    assert_eq!(
        engine
            .external_program(ExternalProgram::Viewer)
            .await
            .as_deref(),
        Some("/Applications/Preview.app")
    );
    assert_eq!(
        engine.external_program(ExternalProgram::AltViewer).await,
        None
    );
}
