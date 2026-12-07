use super::*;
use crate::{Command, MaskRequest, PanelId, test_support::tree};

#[tokio::test]
async fn content_comparison_ignores_removed_external_settings_and_opens_the_diff() {
    let root = tree(&[("a.txt", "left"), ("b.txt", "right")]);
    let engine = Engine::headless(VfsPath::local(root.path())).await.unwrap();
    let db = rc_db::Db::open_in_memory().await.unwrap();
    for (key, value) in [
        ("compare.external_tool", "/missing/old/compare"),
        ("compare.external_args", "unclosed\""),
    ] {
        db.set(key, value).await.unwrap();
        assert!(crate::settings::setting(key).is_none());
    }
    assert!(engine.attach_db(db));
    engine
        .dispatch(Command::SelectByMask(MaskRequest {
            panel: Some(PanelId::Left),
            mask: Some("*.txt".into()),
        }))
        .await
        .unwrap();
    let selected = (
        VfsPath::local(root.path().join("a.txt")),
        VfsPath::local(root.path().join("b.txt")),
    );
    // Explicit pairs from sync/conflict dialogs retain their backend identity; no temporary
    // local copy is needed just to ask the built-in diff window to open.
    let remote = VfsPath {
        backend: rc_vfs::BackendId::Sftp { connection_id: 42 },
        path: "/remote/a.txt".into(),
    };
    let explicit = (remote, selected.1.clone());
    for (request, expected) in [
        (ByContentRequest::default(), selected),
        (
            ByContentRequest {
                left: Some(explicit.0.clone()),
                right: Some(explicit.1.clone()),
            },
            explicit,
        ),
    ] {
        let mut events = engine.subscribe();
        engine
            .dispatch(Command::CompareByContent(request))
            .await
            .unwrap();
        assert!(std::iter::from_fn(|| events.try_recv().ok()).any(|event| {
            matches!(event, EngineEvent::CompareFiles { left, right }
                if left == expected.0 && right == expected.1)
        }));
    }
}
