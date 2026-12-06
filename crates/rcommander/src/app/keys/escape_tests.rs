use crate::app::{
    Message,
    harness::{Harness, tree},
    keys::PromptKind,
};
use rc_engine::{
    PanelId, PanelView,
    settings::{ESCAPE_DESELECT_KEY, SettingPage, setting, stored_bool},
};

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
async fn escape_preserves_selection_when_disabled_modified_captured_or_in_a_terminal() {
    let root = tree(&[("file.txt", "text")]);
    let mut harness = Harness::open(root.path(), root.path()).await;
    harness.press("Meta+A").await;
    harness.send(Message::EscapeDeselectsAll(false)).await;
    harness.press("Escape").await;
    assert_eq!(harness.app.pane(PanelId::Left).state.selection.len(), 1);
    harness.send(Message::EscapeDeselectsAll(true)).await;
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
async fn escape_preference_is_visible_on_folders_defaults_on_and_persists() {
    let spec = setting(ESCAPE_DESELECT_KEY).unwrap();
    assert_eq!(spec.page, SettingPage::Folders);
    assert_eq!(spec.default_value(), serde_json::json!(true));
    assert!(!spec.restart);
    let db = rc_db::Db::open_in_memory().await.unwrap();
    assert!(stored_bool(&db, ESCAPE_DESELECT_KEY).await);
    let root = tree(&[("file.txt", "text")]);
    let mut harness = Harness::open_on_db(root.path(), root.path(), db.clone()).await;
    for on in [false, true] {
        harness
            .app
            .engine()
            .set_protected_setting(ESCAPE_DESELECT_KEY, &serde_json::json!(on))
            .await
            .unwrap();
        let loaded = stored_bool(&db, ESCAPE_DESELECT_KEY).await;
        assert_eq!(loaded, on);
        harness.send(Message::EscapeDeselectsAll(loaded)).await;
        harness.press("Meta+A").await;
        harness.press("Escape").await;
        assert_eq!(
            harness.app.pane(PanelId::Left).state.selection.is_empty(),
            on
        );
    }
}
