use crate::app::{
    harness::{Harness, tree},
    keys::PromptKind,
};
use rc_engine::{Command, Keymap, Overrides, PanelId, PanelView};

#[tokio::test]
async fn escape_default_can_be_removed_reassigned_reloaded_and_reset() {
    let root = tree(&[("file.txt", "text")]);
    let mut harness = Harness::headless(root.path()).await;
    let escape = "Escape".parse().unwrap();
    assert!(matches!(
        harness.app.keymap.lookup(&escape, PanelView::Files),
        Some(Command::DeselectAll { .. })
    ));
    harness.press("Meta+A").await;
    harness.app.keymap.unassign(&escape).unwrap();
    let saved = harness.app.keymap.overrides().to_string();
    harness.app.keymap = Keymap::with_overrides(&Overrides::parse(&saved).unwrap()).0;
    harness.press("Escape").await;
    assert_eq!(harness.app.pane(PanelId::Left).state.selection.len(), 1);

    harness
        .app
        .keymap
        .assign(escape.clone(), "panel.select_all")
        .unwrap();
    let saved = harness.app.keymap.overrides().to_string();
    harness.app.keymap = Keymap::with_overrides(&Overrides::parse(&saved).unwrap()).0;
    harness.press("Ctrl+NumSubtract").await;
    harness.press("Escape").await;
    assert_eq!(harness.app.pane(PanelId::Left).state.selection.len(), 1);

    harness.app.keymap.reset("panel.deselect_all");
    harness.press("Escape").await;
    assert!(harness.app.pane(PanelId::Left).state.selection.is_empty());
}

#[tokio::test]
async fn escape_deselects_files_and_folders_only_in_the_active_panel() {
    let root = tree(&[("file.txt", "text"), ("folder/", "")]);
    let mut harness = Harness::open(root.path(), root.path()).await;
    harness.press("Meta+A").await;
    harness.press("Tab").await;
    harness.press("Meta+A").await;
    harness.press("Escape").await;
    assert!(harness.app.pane(PanelId::Right).state.selection.is_empty());
    assert_eq!(harness.app.pane(PanelId::Left).state.selection.len(), 2);
    harness.press("Tab").await;
    harness.press("Escape").await;
    assert!(harness.app.pane(PanelId::Left).state.selection.is_empty());
}

#[tokio::test]
async fn escape_preserves_selection_when_modified_captured_or_in_a_terminal() {
    let root = tree(&[("file.txt", "text")]);
    let mut harness = Harness::open(root.path(), root.path()).await;
    harness.press("Meta+A").await;
    for key in ["Shift+Escape", "Meta+Escape", "Ctrl+Escape", "Alt+Escape"] {
        harness.press(key).await;
        assert_eq!(harness.app.pane(PanelId::Left).state.selection.len(), 1);
    }
    assert!(
        harness
            .app
            .on_key("Escape".parse().unwrap(), true)
            .is_empty()
    );
    harness.app.pane_mut(PanelId::Left).state.view = PanelView::Terminal;
    harness.press("Escape").await;
    assert_eq!(harness.app.pane(PanelId::Left).state.selection.len(), 1);
}

#[tokio::test]
async fn escape_closes_prompts_and_clears_command_entry_before_deselecting() {
    let root = tree(&[("file.txt", "text")]);
    let mut harness = Harness::open(root.path(), root.path()).await;
    harness.press("Meta+A").await;
    harness.app.open_prompt(PanelId::Left, PromptKind::Select);
    harness.press("Escape").await;
    assert!(harness.app.prompt.is_none());
    assert_eq!(harness.app.pane(PanelId::Left).state.selection.len(), 1);
    harness.app.open_palette();
    harness.press("Escape").await;
    assert!(harness.app.palette.is_none());
    assert_eq!(harness.app.pane(PanelId::Left).state.selection.len(), 1);
    harness.app.cmdline.search = Some(crate::app::cmdline::Search {
        panel: PanelId::Left,
        kind: crate::app::cmdline::SearchKind::Find,
        text: "file".into(),
        quick: true,
    });
    harness.press("Escape").await;
    assert!(harness.app.cmdline.search.is_none());
    assert_eq!(harness.app.pane(PanelId::Left).state.selection.len(), 1);
    harness.app.cmdline.text = "some command".into();
    harness.press("Escape").await;
    assert!(harness.app.cmdline.text.is_empty());
    assert_eq!(harness.app.pane(PanelId::Left).state.selection.len(), 1);
    harness.press("Escape").await;
    assert!(harness.app.pane(PanelId::Left).state.selection.is_empty());
}

#[tokio::test]
async fn remapped_tab_navigation_runs_in_terminal_but_not_from_captured_file_input() {
    let (_root, mut h) = Harness::temp().await;
    for (name, backwards) in [("tabs.next", false), ("tab_previous", true)] {
        h.app.pane_mut(PanelId::Left).state.view = PanelView::Files;
        let key: rc_engine::Chord = "Meta+F11".parse().unwrap();
        h.app.keymap.assign(key.clone(), name).unwrap();
        assert!(h.app.on_key(key.clone(), true).is_empty());

        h.app.pane_mut(PanelId::Left).state.view = PanelView::Terminal;
        let effects = h.app.on_key(key, false);
        assert!(matches!(
            effects.as_slice(),
            [super::Effect::Dispatch(PanelId::Left, commands)]
                if matches!(commands.as_slice(), [Command::NextTab(request)] if request.backwards == backwards)
        ));
    }
}
