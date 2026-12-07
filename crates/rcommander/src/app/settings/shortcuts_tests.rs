use super::*;
use crate::app::{
    harness::Harness,
    settings::{SettingsDialog, draft::Loaded},
    user_commands::{CommandsWindow, Tab as CommandTab, UcMsg},
    workspaces::{WorkspaceWindow, WsMsg, fixtures},
};
use rc_engine::{CommandRef, StartItem, StartItemKind, UserCommand};

fn load_shortcuts(app: &mut App) {
    let dialog = app.settings.as_mut().expect("settings opened");
    assert_eq!(dialog.page, Page::Shortcuts);
    dialog.busy = false;
    dialog.draft = Some(Draft::new(Loaded {
        values: Vec::new(),
        retention: Vec::new(),
        shells: Vec::new(),
        workspaces: Vec::new(),
        fonts: Vec::new(),
    }));
    assert!(app.shortcuts_shown());
}

#[tokio::test]
async fn add_key_from_user_commands_and_start_menu_opens_shortcuts_with_the_target() {
    let (_root, mut harness) = Harness::temp().await;
    for tab in [CommandTab::Own, CommandTab::Start] {
        harness.app.user_commands.window = Some(CommandsWindow {
            tab,
            ..Default::default()
        });
        harness
            .app
            .on_user_commands(UcMsg::Commands(Ok(vec![UserCommand {
                id: 71,
                name: "em_shortcut_route".into(),
                action: CommandRef::default(),
                tooltip: String::new(),
                icon_path: String::new(),
                icon_index: 0,
            }])));
        harness
            .app
            .on_user_commands(UcMsg::StartMenu(Ok(vec![StartItem {
                id: 72,
                parent: None,
                depth: 0,
                kind: StartItemKind::Item,
                title: "Shortcut route".into(),
                action: Some(CommandRef::default()),
            }])));
        harness
            .app
            .on_user_commands(UcMsg::Select(if tab == CommandTab::Own { 71 } else { 72 }));
        harness.app.on_user_commands(UcMsg::AddKey);
        assert!(harness.app.user_commands.window.is_none());
        load_shortcuts(&mut harness.app);
        let expected = if tab == CommandTab::Own {
            "em_shortcut_route"
        } else {
            "start:72"
        };
        assert_eq!(
            harness
                .app
                .settings
                .as_ref()
                .unwrap()
                .shortcuts
                .adding_command
                .as_ref()
                .unwrap()
                .name
                .as_deref(),
            Some(expected)
        );
        harness.press("Enter").await;
        assert_eq!(
            harness.app.settings.as_ref().unwrap().shortcuts.recording,
            Some(Recording::Add)
        );
        harness.press("Meta+Shift+F12").await;
        let draft = harness
            .app
            .settings
            .as_ref()
            .unwrap()
            .draft
            .as_ref()
            .unwrap();
        assert_eq!(
            keymap_of(draft).holder(&"Meta+Shift+F12".parse().unwrap()),
            Some(expected)
        );
    }
}

#[tokio::test]
async fn add_key_from_workspace_opens_shortcuts_and_escape_keeps_settings_open() {
    let (_root, mut harness) = Harness::temp().await;
    let mut window = WorkspaceWindow::default();
    window.select(
        Some(73),
        &[fixtures::workspace(73, "Shortcut workspace", false)],
    );
    harness.app.workspaces = Some(window);
    harness.app.on_workspaces(WsMsg::AddKey);
    assert!(harness.app.workspaces.is_none());
    load_shortcuts(&mut harness.app);
    assert_eq!(
        harness
            .app
            .settings
            .as_ref()
            .unwrap()
            .shortcuts
            .adding_workspace
            .as_ref()
            .unwrap()
            .name
            .as_deref(),
        Some("workspace:73")
    );
    harness.press("Escape").await;
    assert!(
        harness
            .app
            .settings
            .as_ref()
            .unwrap()
            .shortcuts
            .adding_workspace
            .is_none()
    );
    harness
        .app
        .shortcuts_message(ShortcutsMsg::Workspace(WorkspaceKeyMsg::OpenFor(
            "workspace:73".into(),
        )));
    harness.press("Enter").await;
    harness.press("Meta+Shift+F12").await;
    let draft = harness
        .app
        .settings
        .as_ref()
        .unwrap()
        .draft
        .as_ref()
        .unwrap();
    assert_eq!(
        keymap_of(draft).holder(&"Meta+Shift+F12".parse().unwrap()),
        Some("workspace:73")
    );
}

#[tokio::test]
async fn shortcut_list_keys_belong_to_shortcuts_page_only() {
    let (_root, mut harness) = Harness::temp().await;
    harness.app.settings = Some(SettingsDialog::new());
    harness.app.settings.as_mut().unwrap().page = Page::Shortcuts;
    load_shortcuts(&mut harness.app);
    harness.press("ArrowDown").await;
    let selected = harness
        .app
        .settings
        .as_ref()
        .unwrap()
        .shortcuts
        .selected
        .clone()
        .unwrap();
    harness.press("Delete").await;
    let draft = harness
        .app
        .settings
        .as_ref()
        .unwrap()
        .draft
        .as_ref()
        .unwrap();
    assert_ne!(
        keymap_of(draft).holder(&selected.keys.parse().unwrap()),
        Some(selected.name.as_str())
    );
    harness.app.settings.as_mut().unwrap().page = Page::Keyboard;
    assert!(!harness.app.shortcuts_shown());
    assert!(
        harness
            .app
            .shortcuts_key(&"ArrowDown".parse().unwrap())
            .is_none()
    );
}
