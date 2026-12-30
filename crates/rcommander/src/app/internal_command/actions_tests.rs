use super::*;
use crate::app::{
    harness::{Harness, tree},
    internal_command::{InternalCmdMsg, InternalCommandDialog},
};
use rc_engine::{Command, CommandKind, CommandRef, Overrides, PanelId, UserCommandDraft};

#[tokio::test]
async fn rclone_sync_selector_user_command_and_shortcut_show_configuration_warning() {
    use rc_engine::settings::RCLONE_COMMAND_KEY;
    let root = tree(&[("a.txt", "source")]);
    let target = tree(&[]);
    for route in 0..3 {
        for (path, code) in [
            ("", "rclone_command_missing"),
            ("/bin/echo", "rclone_command_invalid"),
        ] {
            let mut h = Harness::open_with_db(root.path(), target.path()).await;
            h.app
                .engine()
                .set_protected_setting(RCLONE_COMMAND_KEY, &serde_json::json!(path))
                .await
                .unwrap();
            match route {
                0 => {
                    h.app.internal_command = Some(InternalCommandDialog::new());
                    for message in [
                        InternalCmdMsg::Filter("cm_rclonesync".into()),
                        InternalCmdMsg::Choose(0),
                        InternalCmdMsg::Run,
                    ] {
                        h.send(Message::InternalCommand(message)).await;
                    }
                }
                1 => {
                    h.app
                        .engine()
                        .dispatch(Command::SaveUserCommand {
                            id: None,
                            command: UserCommandDraft {
                                name: "em_sync".into(),
                                action: CommandRef {
                                    kind: CommandKind::Internal,
                                    command: "cm_rclonesync".into(),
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
                            name: "em_sync".into(),
                            panel: None,
                            params: None,
                        })
                        .await
                        .unwrap();
                    h.settle().await;
                }
                _ => {
                    h.app
                        .keymap
                        .assign("Meta+Shift+F12".parse().unwrap(), "rclone.sync")
                        .unwrap();
                    let stored = Overrides::parse(&h.app.keymap.overrides().to_string()).unwrap();
                    let (map, stale) = Keymap::with_overrides(&stored);
                    assert!(stale.is_empty());
                    h.app.keymap = map;
                    h.press("Meta+Shift+F12").await;
                }
            }
            assert_eq!(
                h.app.pane(PanelId::Left).error.as_deref(),
                Some(crate::i18n::error_text(code).as_str()),
                "route {route}"
            );
            assert!(h.app.engine().ops().jobs().is_empty());
        }
    }
}

#[test]
fn every_static_user_action_has_an_alias_and_a_localized_description() {
    let aliases = tc_names::TC_NAMES;
    let has_alias = |row: &str| aliases.iter().any(|(_, target)| *target == row);
    let standard = Keymap::standard();
    for binding in standard.bindings() {
        assert!(has_alias(&binding.name), "{}", binding.name);
    }
    for key in standard.window() {
        assert!(has_alias(&key.name), "{}", key.name);
    }
    for menu in menu_bar::MENUS {
        for slot in menu.slots {
            if let Slot::Entry(row) | Slot::Dialog(row, _) = slot {
                let action = rc_engine::user_commands::window_rows::canonical(row);
                assert!(has_alias(action), "{row}");
            }
        }
    }
    for row in rc_engine::user_commands::window_rows::ROWS {
        assert!(has_alias(row), "{row}");
    }
    for entry in palette::entries(&standard, &palette::reach::standard(), true) {
        // OpenDiff and Compare by content are two routes to the same existing action.
        // The removed MCP entry in reach.json is not a supported product action.
        if matches!(entry.name.as_str(), "compare.open_diff" | "mcp.revoke") {
            continue;
        }
        assert!(has_alias(&entry.name), "{}", entry.name);
    }
    for command in crate::app::internal_command::all_commands() {
        assert_ne!(
            command.description, command.row,
            "{} needs words",
            command.tc_name
        );
    }
}

#[tokio::test]
async fn folder_tree_runs_from_selector_user_command_toolbar_and_persisted_shortcut() {
    use crate::app::button_bar::BbMsg;
    use rc_engine::{BarPlace, ButtonBar};
    let root = tree(&[("nested/", "")]);
    for route in 0..4 {
        let mut h = Harness::open_with_db(root.path(), root.path()).await;
        match route {
            0 => {
                h.app.internal_command = Some(InternalCommandDialog::new());
                for message in [
                    InternalCmdMsg::Filter("cm_foldertreedialog".into()),
                    InternalCmdMsg::Choose(0),
                    InternalCmdMsg::Run,
                ] {
                    h.send(Message::InternalCommand(message)).await;
                }
            }
            1 => {
                let engine = h.app.engine().clone();
                engine
                    .dispatch(Command::SaveUserCommand {
                        id: None,
                        command: UserCommandDraft {
                            name: "em_tree".into(),
                            action: CommandRef {
                                kind: CommandKind::Internal,
                                command: "cm_foldertreedialog".into(),
                                ..Default::default()
                            },
                            ..Default::default()
                        },
                    })
                    .await
                    .unwrap();
                engine
                    .dispatch(Command::RunUserCommand {
                        name: "em_tree".into(),
                        panel: None,
                        params: None,
                    })
                    .await
                    .unwrap();
                h.settle().await;
            }
            2 => {
                let mut spec = rc_engine::button_bars::default_spec();
                let index = spec
                    .items
                    .iter()
                    .position(|item| matches!(item, rc_engine::BarItem::Button(_)))
                    .unwrap();
                let rc_engine::BarItem::Button(button) = &mut spec.items[index] else {
                    unreachable!()
                };
                button.action = rc_engine::ButtonAction::Command(CommandRef {
                    kind: CommandKind::Internal,
                    command: "cm_foldertreedialog".into(),
                    ..Default::default()
                });
                h.app
                    .engine()
                    .dispatch(Command::SaveButtonBar {
                        id: Some(1),
                        name: "Default".into(),
                        spec: spec.clone(),
                    })
                    .await
                    .unwrap();
                h.app.button_bar.bars = vec![ButtonBar {
                    id: 1,
                    name: "Default".into(),
                    spec,
                }];
                h.send(Message::ButtonBar(BbMsg::Press(
                    BarPlace::Horizontal,
                    index,
                )))
                .await;
            }
            _ => {
                h.app
                    .keymap
                    .assign("Meta+Shift+F12".parse().unwrap(), "tree_dialog")
                    .unwrap();
                let stored = Overrides::parse(&h.app.keymap.overrides().to_string()).unwrap();
                let (map, stale) = Keymap::with_overrides(&stored);
                assert!(stale.is_empty());
                h.app.keymap = map;
                h.press("Meta+Shift+F12").await;
            }
        }
        assert_eq!(
            h.app.tree.dialog.as_ref().unwrap().panel,
            PanelId::Left,
            "route {route}"
        );
    }
}

#[test]
fn both_columns_menus_share_one_internal_command_and_shortcut() {
    let mut map = Keymap::standard();
    map.assign("Meta+F11".parse().unwrap(), "columns.configure")
        .unwrap();
    let shortcut = menu_bar::key_of(&map, "settings.columns").unwrap();
    assert_eq!(menu_bar::key_of(&map, "columns.configure"), Some(shortcut));
    assert_eq!(
        tc_names::row_of("cm_settingscolumns"),
        Some("settings.columns")
    );
    assert_eq!(tc_names::row_of("cm_configurecolumns"), None);
}

#[tokio::test]
async fn ui_surfaces_and_existing_window_commands_run_by_identity() {
    let root = tree(&[("sample.txt", "text")]);
    let mut h = Harness::open(root.path(), root.path()).await;
    for (name, expected) in [
        ("cm_settings", Page::Appearance),
        ("cm_settingsshortcuts", Page::Shortcuts),
        ("cm_settingsfolders", Page::Folders),
        ("cm_hostkeys", Page::HostKeys),
    ] {
        h.app.run_internal_row(name);
        assert_eq!(h.app.settings.as_ref().unwrap().page(), expected);
        h.app.settings = None;
    }
    use crate::app::settings::Tab;
    for (name, tab) in [
        ("cm_settingsthemes", Tab::Themes),
        ("cm_settingscolumns", Tab::Columns),
        ("columns.configure", Tab::Columns),
    ] {
        h.app.run_internal_row(name);
        assert_eq!(h.app.settings.as_ref().unwrap().page(), Page::Appearance);
        assert_eq!(h.app.settings_tabs.chosen(Page::Appearance), Some(tab));
        h.app.settings = None;
    }
    h.press("ArrowDown").await;
    h.app.run_internal_row("cm_addfilenametocmdline");
    assert!(h.app.cmdline.text.contains("sample.txt"));
    h.app.run_internal_row("cm_tablist");
    assert!(h.app.tabs.popup.is_some());
    h.app.tabs.popup = None;
    h.app.run_internal_row("cm_commandpalette");
    assert!(h.app.palette.is_some());
    h.app.palette = None;
    let keys: Vec<_> = h
        .app
        .keymap
        .bindings()
        .iter()
        .filter(|b| b.name == "view_thumbnails")
        .map(|b| b.chord.clone())
        .collect();
    for key in keys {
        h.app.keymap.unassign(&key).unwrap();
    }
    let effects = h.app.run_internal_row("cm_thumbnails");
    assert!(effects.iter().any(|e| matches!(e, Effect::Dispatch(_, commands)
        if matches!(commands.as_slice(), [Command::SetListMode { mode: rc_engine::ListMode::Thumbnails, .. }]))));
}

#[tokio::test]
async fn make_alias_runs_on_local_entries_but_skips_the_parent_row() {
    let root = tree(&[("one.txt", "original")]);
    let mut h = Harness::open(root.path(), root.path()).await;
    h.app.panes[0].point_at(0);
    assert!(h.app.run_internal_row("cm_makealias").is_empty());
    h.app.panes[0].point_at(1);
    assert!(matches!(
        h.app.run_internal_row("cm_makealias").as_slice(),
        [Effect::Task(_)]
    ));
}

#[tokio::test]
async fn shell_internal_commands_refuse_nonlocal_paths_without_native_tasks() {
    let root = tree(&[]);
    let mut h = Harness::open(root.path(), root.path()).await;
    h.app.panes[0].state.path.backend = rc_vfs::BackendId::Sftp { connection_id: 1 };
    for name in [
        "cm_quicklook",
        "cm_revealinfinder",
        "cm_makealias",
        "cm_finderinfo",
        "cm_openwith",
        "cm_share",
        "cm_services",
    ] {
        assert!(h.app.run_internal_row(name).is_empty());
        assert!(h.app.info.is_some());
    }
}

#[tokio::test]
async fn assigning_palette_ui_actions_does_not_route_back_through_their_shortcut() {
    let root = tree(&[]);
    let mut h = Harness::open(root.path(), root.path()).await;
    for name in [
        "settings",
        "panel.toggle_watch",
        "tabs.close_all",
        "file.associations",
    ] {
        h.app
            .keymap
            .assign("Meta+Shift+F12".parse().unwrap(), name)
            .unwrap();
        let effects = h.app.run_internal_row(name);
        if name == "settings" {
            assert!(h.app.settings.is_some());
            h.app.settings = None;
        } else {
            assert!(!effects.is_empty(), "{name}");
            assert!(
                !effects
                    .iter()
                    .any(|effect| matches!(effect, Effect::Dispatch(_, commands)
                if commands.iter().any(|command| matches!(command, Command::WindowAction { .. }))))
            );
        }
    }
}

#[tokio::test]
async fn remapped_window_actions_do_not_keep_running_on_their_old_chords() {
    for (name, old_key) in [
        ("cmdline_insert_name", "Ctrl+Enter"),
        ("cmdline_insert_folder", "Ctrl+p"),
        ("cmdline_history", "Alt+F8"),
        ("clipboard_copy_files", "Meta+c"),
        ("clipboard_cut_files", "Meta+x"),
        ("clipboard_paste_files", "Meta+v"),
        ("disconnect", "Ctrl+Shift+f"),
        ("tree_dialog", "Alt+F10"),
        ("palette", "Meta+Shift+p"),
        ("tab_list", "Ctrl+Shift+a"),
    ] {
        let root = tree(&[("file.txt", "text")]);
        let mut h = Harness::open(root.path(), root.path()).await;
        h.press("ArrowDown").await;
        h.app.keymap.unassign(&old_key.parse().unwrap()).unwrap();
        h.app
            .keymap
            .assign("Meta+Shift+F12".parse().unwrap(), name)
            .unwrap();
        let (map, stale) = Keymap::with_overrides(
            &Overrides::parse(&h.app.keymap.overrides().to_string()).unwrap(),
        );
        assert!(stale.is_empty());
        h.app.keymap = map;
        if name == "cmdline_history" {
            h.app.cmdline.history = vec!["echo test".into()];
        }
        if name == "disconnect" {
            h.app.panes[0].state.path.backend = rc_vfs::BackendId::Sftp { connection_id: 1 };
        }
        let old_effects = h.app.on_key(old_key.parse().unwrap(), false);
        assert!(old_effects.is_empty(), "{name}: old key still acts");
        assert!(h.app.cmdline.text.is_empty());
        assert!(h.app.tree.dialog.is_none());
        assert!(h.app.palette.is_none());
        assert!(h.app.tabs.popup.is_none());
        let effects = h.app.on_key("Meta+Shift+F12".parse().unwrap(), false);
        match name {
            "cmdline_insert_name" => assert!(h.app.cmdline.text.contains("file.txt")),
            "cmdline_insert_folder" => assert!(h.app.cmdline.text.contains(root.path().to_str().unwrap())),
            "cmdline_history" => assert!(h.app.cmdline.list.is_some()),
            "tree_dialog" => assert!(h.app.tree.dialog.is_some()),
            "palette" => assert!(h.app.palette.is_some()),
            "tab_list" => assert!(h.app.tabs.popup.is_some()),
            "disconnect" => assert!(effects.iter().any(|effect| matches!(effect,
                Effect::Dispatch(_, commands) if matches!(commands.as_slice(), [Command::DisconnectSession { .. }])))),
            _ => assert!(!effects.is_empty(), "{name}: expected clipboard task"),
        }
        // Do not execute native clipboard tasks in this headless test.
    }
}

#[tokio::test]
async fn unbound_window_actions_remain_available_in_menus_and_palette() {
    use crate::app::palette::{PaletteMsg, menu_bar::MenuBarMsg};
    let root = tree(&[("file.txt", "text")]);
    let mut h = Harness::open(root.path(), root.path()).await;
    h.press("ArrowDown").await;
    for name in [
        "tree_dialog",
        "clipboard_copy_files",
        "clipboard_cut_files",
        "clipboard_paste_files",
    ] {
        let key = h.app.keymap.key_of(name).unwrap().clone();
        h.app.keymap.unassign(&key).unwrap();
        let entries = palette::entries(&h.app.keymap, &palette::reach::standard(), true);
        let entry = entries.iter().find(|entry| entry.name == name).unwrap();
        assert!(entry.keys.is_empty());
        assert!(matches!(&entry.action, palette::Action::Bound(command)
            if matches!(**command, Command::WindowAction { .. })));
        let effects = h
            .app
            .on_palette(PaletteMsg::MenuBar(MenuBarMsg::Chosen(name.into())));
        if name == "tree_dialog" {
            assert!(h.app.tree.dialog.take().is_some());
        } else {
            assert!(!effects.is_empty());
        }
    }
}

#[tokio::test]
async fn remapping_escape_and_f10_runs_the_new_action_without_default_side_effects() {
    let root = tree(&[("file.txt", "text")]);
    let mut h = Harness::open(root.path(), root.path()).await;
    h.press("Meta+a").await;
    h.app
        .keymap
        .assign("Escape".parse().unwrap(), "tree_dialog")
        .unwrap();
    h.press("Escape").await;
    assert!(h.app.tree.dialog.take().is_some());
    assert_eq!(h.app.panes[0].state.selection.len(), 1);
    h.app
        .keymap
        .assign("F10".parse().unwrap(), "palette")
        .unwrap();
    h.press("F10").await;
    assert!(h.app.palette.is_some());
    assert!(!h.app.quit.leaving);
}

#[tokio::test]
async fn explicitly_assigned_letter_chords_take_priority_over_starting_quick_search() {
    use crate::app::cmdline::SearchKeys;
    let root = tree(&[("file.txt", "text")]);
    let mut h = Harness::open(root.path(), root.path()).await;
    for (key, mode) in [
        ("Ctrl+Alt+f", SearchKeys::CtrlAlt),
        ("Alt+a", SearchKeys::Alt),
    ] {
        h.app.cmdline.options.keys = mode;
        h.app
            .keymap
            .assign(key.parse().unwrap(), "tree_dialog")
            .unwrap();
        h.press(key).await;
        assert!(h.app.tree.dialog.take().is_some(), "{key}");
        assert!(h.app.cmdline.search.is_none());
    }
    h.app
        .keymap
        .assign("Ctrl+c".parse().unwrap(), "clipboard_copy_files")
        .unwrap();
    assert!(h.app.on_key("Ctrl+c".parse().unwrap(), true).is_empty());
    h.app.panes[0].state.view = rc_engine::PanelView::Terminal;
    assert!(h.app.on_key("Ctrl+c".parse().unwrap(), false).is_empty());
}

#[tokio::test]
async fn deactivate_workspace_alias_dispatches_without_a_default_shortcut() {
    let root = tree(&[]);
    let mut h = Harness::headless(root.path()).await;
    let effects = h.app.run_internal_row("cm_deactivateworkspace");
    assert!(effects.iter().any(|effect| matches!(effect,
        Effect::Dispatch(_, commands) if matches!(commands.as_slice(), [Command::DeactivateWorkspace {}])
    )));
}
