use crate::{Command, Engine, Outcome, PanelId, PanelView, test_support::tree};
use rc_vfs::VfsPath;

#[tokio::test]
async fn returning_from_terminal_reads_external_changes_in_only_that_panel() {
    for panel in PanelId::BOTH {
        for toggle in [false, true] {
            let root = tree(&[("keep.txt", "keep"), ("removed.txt", "old")]);
            let engine = Engine::open(VfsPath::local(root.path()), VfsPath::local(root.path()))
                .await
                .unwrap();
            {
                let mut state = engine.state();
                let shown = state.panel_mut(panel);
                shown.cursor = shown.index_of("keep.txt").unwrap();
                shown.selection = ["keep.txt".to_owned()].into_iter().collect();
            }
            // No watcher, shell integration or focus events: only the view transition can
            // discover files placed here by another application.
            engine.set_view(panel, PanelView::Terminal, None);
            for name in ["new1.txt", "new2.txt", "new3.txt"] {
                std::fs::write(root.path().join(name), "new").unwrap();
            }
            std::fs::remove_file(root.path().join("removed.txt")).unwrap();
            let command = if toggle {
                Command::ToggleTerminal { panel: Some(panel) }
            } else {
                Command::ShowFiles { panel: Some(panel) }
            };
            let Outcome::Panel(shown) = engine.dispatch(command).await.unwrap() else {
                panic!("panel outcome");
            };
            assert_eq!(shown.view, PanelView::Files);
            let shown = engine.panel(panel);
            for name in ["new1.txt", "new2.txt", "new3.txt"] {
                assert!(shown.entries.iter().any(|entry| entry.name == name));
            }
            assert!(
                !shown
                    .entries
                    .iter()
                    .any(|entry| entry.name == "removed.txt")
            );
            assert_eq!(shown.entries[shown.cursor].name, "keep.txt");
            assert!(shown.selection.contains("keep.txt"));
            let other = engine.panel(panel.other());
            assert!(!other.entries.iter().any(|entry| entry.name == "new1.txt"));
            assert!(
                other
                    .entries
                    .iter()
                    .any(|entry| entry.name == "removed.txt")
            );
        }
    }
}

#[tokio::test]
async fn show_files_does_not_reread_an_already_visible_file_list() {
    let root = tree(&[("keep.txt", "keep")]);
    let engine = Engine::open(VfsPath::local(root.path()), VfsPath::local(root.path()))
        .await
        .unwrap();
    std::fs::write(root.path().join("new.txt"), "new").unwrap();
    engine.show_files(Some(PanelId::Left)).await;
    let shown = engine.panel(PanelId::Left);
    assert!(!shown.entries.iter().any(|entry| entry.name == "new.txt"));
}
