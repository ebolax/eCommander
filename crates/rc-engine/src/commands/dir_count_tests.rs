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
