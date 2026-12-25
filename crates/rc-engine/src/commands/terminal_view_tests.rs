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
            engine.set_view(panel, PanelView::Terminal);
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

#[tokio::test]
async fn folder_tabs_restore_their_own_shell_or_files() {
    let root = tree(&[("Downloads/a", ""), ("Projects/b", ""), ("Photos/c", "")]);
    let folder = |name: &str| VfsPath::local(root.path().join(name));
    let engine = Engine::open(folder("Downloads"), folder("Photos"))
        .await
        .unwrap();
    let panel = PanelId::Left;
    let downloads = engine.active_terminal_tab(panel);
    engine.toggle_terminal(Some(panel)).await.unwrap();
    let first = engine.shown_terminal(panel).unwrap();

    engine.open_tab_at(panel, folder("Projects")).await.unwrap();
    let projects = engine.active_terminal_tab(panel);
    assert_eq!(engine.panel(panel).view, PanelView::Files);
    assert!(engine.shown_terminal(panel).is_none());
    assert!(engine.tab_terminals(panel).is_empty());
    engine.toggle_terminal(Some(panel)).await.unwrap();
    let second = engine.shown_terminal(panel).unwrap();
    assert_ne!(first, second);

    engine.open_tab_at(panel, folder("Photos")).await.unwrap();
    let photos = engine.active_terminal_tab(panel);
    for (tab, shell) in [(downloads, first), (projects, second)] {
        engine.select_tab(Some(panel), tab).await.unwrap();
        assert_eq!(engine.panel(panel).view, PanelView::Terminal);
        assert_eq!(engine.shown_terminal(panel), Some(shell));
        let sessions = engine.tab_terminals(panel);
        assert_eq!(sessions.len(), 1);
        assert_eq!(sessions[0].terminal, shell);
        assert!(sessions[0].shown);
    }
    engine.show_files(Some(panel)).await;
    assert_eq!(engine.panel_path(panel), folder("Projects"));
    engine.select_tab(Some(panel), downloads).await.unwrap();
    engine.select_tab(Some(panel), photos).await.unwrap();
    assert_eq!(engine.panel(panel).view, PanelView::Files);
    assert_eq!(engine.panel_path(panel), folder("Photos"));
    engine.select_tab(Some(panel), projects).await.unwrap();
    assert_eq!(engine.panel(panel).view, PanelView::Files);
    engine.toggle_terminal(Some(panel)).await.unwrap();
    assert_eq!(engine.shown_terminal(panel), Some(second));

    engine.close_terminal(first).await.unwrap();
    assert_eq!(engine.shown_terminal(panel), Some(second));
    engine.select_tab(Some(panel), downloads).await.unwrap();
    assert_eq!(engine.panel(panel).view, PanelView::Files);
    assert!(engine.shown_terminal(panel).is_none());
    engine.close_terminal(second).await.unwrap();
}

#[tokio::test]
async fn identical_paths_do_not_share_shells_or_late_directory_updates() {
    let root = tree(&[("Downloads/a", ""), ("Other/b", "")]);
    let folder = VfsPath::local(root.path().join("Downloads"));
    let engine = Engine::open(folder.clone(), folder.clone()).await.unwrap();
    let panel = PanelId::Left;
    engine.toggle_terminal(Some(panel)).await.unwrap();
    let first = engine.shown_terminal(panel).unwrap();
    engine.open_tab_at(panel, folder.clone()).await.unwrap();
    engine.toggle_terminal(Some(panel)).await.unwrap();
    let second = engine.shown_terminal(panel).unwrap();
    assert_ne!(first, second);
    engine.show_files(Some(panel)).await;
    engine
        .show_path_for_session(
            panel,
            VfsPath::local(root.path().join("Other")),
            Some(first),
        )
        .await
        .unwrap();
    assert_eq!(engine.panel_path(panel), folder);
    engine.show_terminal(first).await.unwrap();
    assert_eq!(engine.shown_terminal(panel), Some(first));
    engine.swap_panels(true);
    assert_eq!(engine.shown_terminal(panel.other()), Some(first));
    assert_eq!(engine.tab_terminals(panel.other()).len(), 1);
    assert!(engine.panel_terminals(panel).is_empty());
    engine.close_terminal(first).await.unwrap();
    assert_eq!(engine.panel(panel.other()).view, PanelView::Files);
    engine.close_terminal(second).await.unwrap();
}

#[tokio::test]
async fn swap_moves_only_active_folders_and_their_live_sessions() {
    let root = tree(&[("Other/a", ""), ("Projects/b", ""), ("Photos/c", "")]);
    let folder = |name: &str| VfsPath::local(root.path().join(name));
    let engine = Engine::open(folder("Other"), folder("Photos"))
        .await
        .unwrap();
    let [left, right] = PanelId::BOTH;
    let other = engine.active_terminal_tab(left);
    engine.toggle_terminal(Some(left)).await.unwrap();
    let inactive = engine.shown_terminal(left).unwrap();
    engine.open_tab_at(left, folder("Projects")).await.unwrap();
    let projects = engine.active_terminal_tab(left);
    let photos = engine.active_terminal_tab(right);
    engine.toggle_terminal(Some(left)).await.unwrap();
    let first = engine.shown_terminal(left).unwrap();
    engine
        .open_terminal(Some(left), None, None, None)
        .await
        .unwrap();
    let second = engine.shown_terminal(left).unwrap();
    let session = engine.terminal_session(second).unwrap();

    engine.swap_panels(false);
    assert_eq!(engine.active_terminal_tab(left), projects);
    assert_eq!(engine.active_terminal_tab(right), photos);
    assert_eq!(engine.panel_path(left), folder("Photos"));
    assert_eq!(engine.panel(left).view, PanelView::Files);
    assert!(engine.tab_terminals(left).is_empty());
    assert_eq!(engine.panel_path(right), folder("Projects"));
    assert_eq!(engine.panel(right).view, PanelView::Terminal);
    assert_eq!(engine.shown_terminal(right), Some(second));
    assert_eq!(engine.tab_terminals(right).len(), 2);
    assert!(std::sync::Arc::ptr_eq(
        &session,
        &engine.terminal_session(second).unwrap()
    ));
    engine.close_terminal(second).await.unwrap();
    assert_eq!(engine.shown_terminal(right), Some(first));

    engine.select_tab(Some(left), other).await.unwrap();
    assert_eq!(engine.shown_terminal(left), Some(inactive));
    engine.select_tab(Some(left), projects).await.unwrap();
    assert_eq!(engine.panel(left).view, PanelView::Files);
    engine.toggle_terminal(Some(left)).await.unwrap();
    let third = engine.shown_terminal(left).unwrap();
    engine.swap_panels(false);
    assert_eq!(engine.shown_terminal(left), Some(first));
    assert_eq!(engine.shown_terminal(right), Some(third));
    engine.show_files(Some(right)).await;
    engine.swap_panels(false);
    assert_eq!(engine.panel(left).view, PanelView::Files);
    engine.toggle_terminal(Some(left)).await.unwrap();
    assert_eq!(engine.shown_terminal(left), Some(third));
    engine.close_terminal(first).await.unwrap();
    assert_eq!(engine.panel(right).view, PanelView::Files);
    engine.close_terminal(third).await.unwrap();
    engine.close_terminal(inactive).await.unwrap();
}
