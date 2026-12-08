use super::*;
use crate::app::{
    harness::{Harness, tree},
    internal_command::{InternalCmdMsg, InternalCommandDialog},
};
use rc_engine::{CommandKind, CommandRef, Keymap, Overrides, PanelId, PanelView};

const ALIAS: &str = "cm_togglecommandlineandlist";
const ROW: &str = "cmdline_toggle_focus";

#[tokio::test]
async fn focus_toggle_preserves_draft_and_panel_navigation_on_both_sides() {
    let root = tree(&[("nested/", "")]);
    let mut h = Harness::open(root.path(), root.path()).await;
    for panel in [PanelId::Left, PanelId::Right] {
        if panel == PanelId::Right {
            h.press("Tab").await;
        }
        assert_eq!(h.app.active, panel);
        h.app.cmdline.text = "echo retained".into();
        assert_eq!(h.app.run_internal_row(ALIAS).len(), 1);
        assert!(h.app.cmdline.focused);
        assert!(!h.app.cmdline.suspended);
        assert_eq!(h.app.run_internal_row(ALIAS).len(), 1);
        assert!(!h.app.cmdline.focused);
        assert!(h.app.cmdline.suspended);
        for key in ["Enter", "Backspace", "Escape", "ArrowUp", "ArrowDown"] {
            assert!(h.app.cmdline_key(&key.parse().unwrap(), false).is_none());
        }
        h.press("ArrowDown").await;
        h.press("Enter").await;
        assert_eq!(
            h.app.pane(panel).state.path.path,
            root.path().join("nested")
        );
        assert_eq!(h.app.cmdline.text, "echo retained");
        h.app.run_internal_row(ALIAS);
        assert!(h.app.cmdline.focused);
        h.press("Escape").await;
        assert!(h.app.cmdline.text.is_empty());
        assert!(!h.app.cmdline.focused);
    }
}

#[tokio::test]
async fn assigned_toggle_works_in_captured_field_and_survives_reload() {
    let root = tree(&[]);
    let mut h = Harness::open(root.path(), root.path()).await;
    h.app
        .keymap
        .assign("Meta+Shift+F12".parse().unwrap(), ROW)
        .unwrap();
    let stored = Overrides::parse(&h.app.keymap.overrides().to_string()).unwrap();
    let (map, stale) = Keymap::with_overrides(&stored);
    assert!(stale.is_empty());
    h.app.keymap = map;
    h.press("Meta+Shift+F12").await;
    assert!(h.app.cmdline.focused);
    let effects = h.app.on_key("Meta+Shift+F12".parse().unwrap(), true);
    assert_eq!(effects.len(), 1);
    assert!(!h.app.cmdline.focused);
    h.press("Meta+Shift+F12").await;
    assert!(h.app.cmdline.focused);
}

#[tokio::test]
async fn toggle_runs_from_selector_palette_and_engine_internal_handoff() {
    let root = tree(&[]);
    let mut h = Harness::open_with_db(root.path(), root.path()).await;
    h.app.internal_command = Some(InternalCommandDialog::new());
    for msg in [
        InternalCmdMsg::Filter(ALIAS.into()),
        InternalCmdMsg::Choose(0),
        InternalCmdMsg::Run,
    ] {
        h.send(Message::InternalCommand(msg)).await;
    }
    assert!(h.app.cmdline.focused);
    let entry = crate::app::palette::entries(
        &h.app.keymap,
        &crate::app::palette::reach::standard(),
        false,
    )
    .into_iter()
    .find(|entry| entry.name == ROW)
    .unwrap();
    h.app.run_palette(entry.action);
    assert!(!h.app.cmdline.focused);
    // User commands and toolbar buttons share internal WindowRow delivery.
    h.app
        .engine()
        .dispatch(Command::SaveUserCommand {
            id: None,
            command: rc_engine::UserCommandDraft {
                name: "em_focus".into(),
                action: CommandRef {
                    kind: CommandKind::Internal,
                    command: ALIAS.into(),
                    ..Default::default()
                },
                ..Default::default()
            },
        })
        .await
        .unwrap();
    h.app
        .engine()
        .dispatch(Command::RunUserCommand {
            name: "em_focus".into(),
            panel: None,
            params: None,
        })
        .await
        .unwrap();
    h.settle().await;
    assert!(h.app.cmdline.focused);
}

#[tokio::test]
async fn toggle_respects_unavailable_fields_and_leaves_search_and_tree_focus() {
    let root = tree(&[]);
    let mut h = Harness::open(root.path(), root.path()).await;
    h.app.button_bar.settings.command_line = false;
    assert!(h.app.run_internal_row(ALIAS).is_empty());
    assert!(!h.app.cmdline.focused);
    h.app.button_bar.settings.command_line = true;
    h.app.pane_mut(PanelId::Left).state.view = PanelView::Terminal;
    assert!(h.app.run_internal_row(ALIAS).is_empty());
    h.app.pane_mut(PanelId::Left).state.view = PanelView::Files;
    h.app.tree.focus = true;
    h.app.cmdline.list = Some(0);
    h.app.open_filter(h.app.active);
    h.app.run_internal_row(ALIAS);
    assert!(h.app.cmdline.focused);
    assert!(!h.app.tree.focus);
    assert!(h.app.cmdline.search.is_none());
    assert!(h.app.cmdline.list.is_none());
}
