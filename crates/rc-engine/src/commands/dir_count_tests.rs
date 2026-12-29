use super::*;
use crate::SortKey;
use std::fs;

fn rows(engine: &Engine) -> Vec<String> {
    engine
        .state()
        .panel(PanelId::Left)
        .entries
        .iter()
        .map(|entry| entry.name.clone())
        .collect()
}

#[tokio::test]
async fn size_sort_tracks_measured_folders_and_preserves_cursor_and_selection() {
    let root = tempfile::tempdir().unwrap();
    for name in ["a", "b", "c", "d"] {
        fs::create_dir(root.path().join(name)).unwrap();
    }
    fs::write(root.path().join("small"), [0]).unwrap();
    fs::write(root.path().join("large"), [0; 50]).unwrap();
    let dir = VfsPath::local(root.path());
    let engine = Engine::headless(dir.clone()).await.unwrap();
    let id = PanelId::Left;
    {
        let mut state = engine.state();
        let panel = state.panel_mut(id);
        panel.cursor = panel.index_of("c").unwrap();
        panel.selection.insert("b".into());
        for name in ["a", "c", "d"] {
            Arc::make_mut(&mut panel.dir_sizes).insert(name.into(), DirSize::Counting);
        }
    }
    engine.sort(Some(id), SortKey::Size, Some(true));
    assert_eq!(rows(&engine), ["a", "b", "c", "d", "large", "small"]);
    let mut batch = Batch::new();
    batch.counted = vec![("c".into(), Some(10)), ("d".into(), Some(0))];
    assert!(engine.show_sizes(id, &dir, &mut batch));
    assert_eq!(rows(&engine), ["c", "d", "a", "b", "large", "small"]);
    engine.sort(Some(id), SortKey::Size, None);
    assert_eq!(rows(&engine), ["d", "c", "a", "b", "small", "large"]);
    batch.counted.push(("a".into(), Some(10)));
    assert!(engine.show_sizes(id, &dir, &mut batch));
    assert_eq!(rows(&engine), ["d", "a", "c", "b", "small", "large"]);
    {
        let state = engine.state();
        let panel = state.panel(id);
        assert_eq!(panel.cursor_entry().unwrap().name, "c");
        assert!(panel.selection.contains("b"));
    }
    engine.sort(Some(id), SortKey::Name, Some(false));
    assert_eq!(rows(&engine), ["a", "b", "c", "d", "large", "small"]);
}

#[tokio::test]
async fn count_every_folder_updates_an_existing_size_sort() {
    let root = tempfile::tempdir().unwrap();
    for (name, bytes) in [("a", 2), ("b", 20), ("c", 8)] {
        let folder = root.path().join(name);
        fs::create_dir(&folder).unwrap();
        fs::write(folder.join("data"), vec![0; bytes]).unwrap();
    }
    let engine = Engine::headless(VfsPath::local(root.path())).await.unwrap();
    let mut events = engine.subscribe();
    engine.sort(None, SortKey::Size, Some(true));
    engine.count_dir_content(None);
    tokio::time::timeout(Duration::from_secs(5), async {
        while rows(&engine) != ["b", "c", "a"] {
            events.recv().await.unwrap();
        }
    })
    .await
    .expect("counted folders should move without a second click");
    engine.sort(None, SortKey::Size, None);
    assert_eq!(rows(&engine), ["a", "c", "b"]);
}

#[tokio::test]
async fn space_keeps_size_on_deselection_and_recounts_on_reselection() {
    let root = tempfile::tempdir().unwrap();
    let folder = root.path().join("folder");
    fs::create_dir(&folder).unwrap();
    let data = folder.join("data");
    fs::write(&data, [0; 3]).unwrap();
    let engine = Engine::headless(VfsPath::local(root.path())).await.unwrap();
    let id = PanelId::Left;
    let mut events = engine.subscribe();

    for bytes in [3, 7] {
        engine.select_and_size(Some(id)).await;
        assert!(engine.state().panel(id).selection.contains("folder"));
        tokio::time::timeout(Duration::from_secs(5), async {
            while engine.state().panel(id).dir_sizes.get("folder") != Some(&DirSize::Bytes(bytes)) {
                events.recv().await.unwrap();
            }
        })
        .await
        .expect("selecting a folder should measure its current size");

        fs::write(&data, [0; 7]).unwrap();
        engine.select_and_size(Some(id)).await;
        let state = engine.state();
        let panel = state.panel(id);
        assert!(!panel.selection.contains("folder"));
        assert_eq!(panel.dir_sizes.get("folder"), Some(&DirSize::Bytes(bytes)));
    }
}
