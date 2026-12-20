use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

use crate::{
    Command, EngineError, PanelId, VfsPath,
    test_support::{open, tree},
};

#[tokio::test]
async fn shell_execute_launches_bundles_folders_documents_and_archives_without_navigating() {
    let left = tree(&[("Other.app/", "")]);
    let right = tree(&[
        ("Photo Editor's \u{130}.app/Contents/Info.plist", "bundle"),
        ("folder/", ""),
        ("document.txt", "text"),
        ("archive.zip", "not an archive to browse"),
    ]);
    let engine = open(left.path(), right.path()).await;
    for name in [
        "Photo Editor's \u{130}.app",
        "folder",
        "document.txt",
        "archive.zip",
    ] {
        let expected = right.path().join(name);
        let called = Arc::new(AtomicBool::new(false));
        let launched = called.clone();
        engine
            .open_file_using(Some(PanelId::Right), Some(name), true, move |path| {
                assert_eq!(path, expected);
                launched.store(true, Ordering::SeqCst);
                Ok(())
            })
            .await
            .unwrap();
        assert!(called.load(Ordering::SeqCst), "{name} must reach macOS");
        assert_eq!(
            engine.snapshot(Some(PanelId::Right)).path,
            VfsPath::local(right.path())
        );
        assert_eq!(
            engine.snapshot(Some(PanelId::Left)).path,
            VfsPath::local(left.path())
        );
    }
}

#[tokio::test]
async fn cursor_bundle_launches_but_enter_still_browses_it() {
    let root = tree(&[("Editor.app/Contents/Info.plist", "bundle")]);
    let engine = open(root.path(), root.path()).await;
    let expected = root.path().join("Editor.app");
    let called = Arc::new(AtomicBool::new(false));
    let launched = called.clone();
    engine
        .open_file_using(None, None, true, move |path| {
            assert_eq!(path, expected);
            launched.store(true, Ordering::SeqCst);
            Ok(())
        })
        .await
        .unwrap();
    assert!(called.load(Ordering::SeqCst));
    assert_eq!(engine.snapshot(None).path, VfsPath::local(root.path()));
    engine
        .dispatch(Command::OpenFile {
            panel: None,
            path: None,
        })
        .await
        .unwrap();
    assert_eq!(
        engine.snapshot(None).path,
        VfsPath::local(root.path().join("Editor.app"))
    );
}

#[tokio::test]
async fn system_launch_failure_is_reported_without_entering_the_bundle() {
    let root = tree(&[("Editor.app/", "")]);
    let engine = open(root.path(), root.path()).await;
    let error = engine
        .open_file_using(None, None, true, |_| {
            Err(std::io::Error::other("Launch Services refused"))
        })
        .await
        .unwrap_err();
    assert!(matches!(error, EngineError::OpenFailed { name } if name == "Editor.app"));
    assert_eq!(engine.snapshot(None).path, VfsPath::local(root.path()));
}

#[tokio::test]
async fn shell_execute_follows_local_bundle_links_without_entering_them() {
    let root = tree(&[("Editor.app/", "")]);
    std::os::unix::fs::symlink(
        root.path().join("Editor.app"),
        root.path().join("Editor link.app"),
    )
    .unwrap();
    let engine = open(root.path(), root.path()).await;
    let expected = root.path().join("Editor link.app");
    let called = Arc::new(AtomicBool::new(false));
    let launched = called.clone();
    engine
        .open_file_using(None, Some("Editor link.app"), true, move |path| {
            assert_eq!(path, expected);
            launched.store(true, Ordering::SeqCst);
            Ok(())
        })
        .await
        .unwrap();
    assert!(called.load(Ordering::SeqCst));
    assert_eq!(engine.snapshot(None).path, VfsPath::local(root.path()));
}

#[tokio::test]
async fn ordinary_image_opens_follow_the_live_preference_before_launching() {
    use crate::{EngineEvent, settings::INTERNAL_IMAGES_KEY, test_support::engine_with_db};

    let (root, engine) = engine_with_db(&[("photo.JPEG", ""), ("notes.txt", "")]).await;
    let mut events = engine.subscribe();
    for (enabled, name, internal) in [
        (false, "photo.JPEG", false),
        (true, "photo.JPEG", true),
        (true, "notes.txt", false),
        (false, "photo.JPEG", false),
    ] {
        engine
            .db()
            .unwrap()
            .set(INTERNAL_IMAGES_KEY, &enabled)
            .await
            .unwrap();
        let launched = Arc::new(AtomicBool::new(false));
        let called = launched.clone();
        engine
            .open_file_using(None, Some(name), false, move |_| {
                called.store(true, Ordering::SeqCst);
                Ok(())
            })
            .await
            .unwrap();
        assert_eq!(launched.load(Ordering::SeqCst), !internal);
        let mut opened = Vec::new();
        while let Ok(event) = events.try_recv() {
            if let EngineEvent::OpenImage { path, .. } = event {
                opened.push(path);
            }
        }
        assert_eq!(
            opened,
            if internal {
                vec![VfsPath::local(root.path().join(name))]
            } else {
                Vec::new()
            }
        );
    }
}
