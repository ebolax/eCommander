use iced::{
    Element, Font, Pixels, Size,
    advanced::{layout, renderer::Headless, widget::Tree},
};

use super::{FilteredCommand, command_line};
use crate::{app::Message, theme};

#[tokio::test]
async fn toggle_terminal_internal_command_matches_the_commands_menu_without_default_keys() {
    use super::{InternalCmdMsg, InternalCommandDialog};
    use crate::app::{
        Effect,
        harness::{Harness, tree},
        palette::{PaletteMsg, menu_bar::MenuBarMsg},
    };
    use rc_engine::Command;
    let root = tree(&[]);
    let mut harness = Harness::open(root.path(), root.path()).await;
    let item = super::all_commands()
        .into_iter()
        .find(|item| item.tc_name == "cm_toggleterminalandlist")
        .unwrap();
    assert_eq!(item.row, "panel.toggle_terminal");
    let keys: Vec<_> = harness
        .app
        .keymap
        .bindings()
        .iter()
        .filter(|binding| binding.name == item.row)
        .map(|binding| binding.chord.clone())
        .collect();
    for key in keys {
        harness.app.keymap.unassign(&key).unwrap();
    }
    for selector in [false, true] {
        let effects = if selector {
            harness.app.internal_command = Some(InternalCommandDialog::new());
            harness
                .app
                .on_internal_command(InternalCmdMsg::Filter(item.tc_name.into()));
            harness.app.on_internal_command(InternalCmdMsg::Choose(0));
            harness.app.on_internal_command(InternalCmdMsg::Run)
        } else {
            harness
                .app
                .apply(Message::Palette(PaletteMsg::MenuBar(MenuBarMsg::Chosen(
                    item.row.into(),
                ))))
        };
        assert!(effects.iter().any(|effect| matches!(effect,
            Effect::Dispatch(_, commands) if matches!(commands.as_slice(),
                [Command::ToggleTerminal { panel: None }]))));
    }
}

#[tokio::test]
async fn external_terminal_selector_palette_and_assigned_key_dispatch_the_same_action() {
    use super::{InternalCmdMsg, InternalCommandDialog};
    use crate::app::{
        Effect,
        harness::{Harness, tree},
        palette::reach,
    };
    use rc_engine::Command;
    let root = tree(&[]);
    let mut harness = Harness::open(root.path(), root.path()).await;
    let item = super::all_commands()
        .into_iter()
        .find(|item| item.tc_name == "cm_externalterminal")
        .unwrap();
    assert_eq!(item.row, "terminal.external");
    assert_eq!(
        item.description,
        "Open external terminal in the active panel folder"
    );
    harness.app.internal_command = Some(InternalCommandDialog::new());
    harness
        .app
        .on_internal_command(InternalCmdMsg::Filter(item.tc_name.into()));
    harness.app.on_internal_command(InternalCmdMsg::Choose(0));
    let effects = harness.app.on_internal_command(InternalCmdMsg::Run);
    assert!(effects.iter().any(|effect| matches!(effect,
        Effect::Dispatch(_, commands) if matches!(commands.as_slice(),
            [Command::ExternalTerminal { panel: None }]))));
    assert!(matches!(
        reach::palette_command(item.row),
        Some(Command::ExternalTerminal { panel: None })
    ));
    harness
        .app
        .keymap
        .assign("Meta+Shift+F12".parse().unwrap(), item.row)
        .unwrap();
    assert!(
        harness
            .app
            .keymap
            .bindings()
            .iter()
            .any(|binding| binding.name == item.row
                && matches!(binding.command, Command::ExternalTerminal { panel: None }))
    );
}

#[tokio::test]
async fn shell_execute_selector_palette_and_shortcut_dispatch_the_system_action() {
    use super::{InternalCmdMsg, InternalCommandDialog};
    use crate::app::{
        Effect,
        harness::{Harness, tree},
        palette::reach,
    };
    use rc_engine::{Command, PanelId};

    let root = tree(&[("Editor.app/", "")]);
    let mut harness = Harness::open(root.path(), root.path()).await;
    harness
        .app
        .pane_mut(PanelId::Left)
        .through_parent_row(Command::MoveCursor {
            panel: None,
            step: rc_engine::CursorStep::Down,
        });
    let item = super::all_commands()
        .into_iter()
        .find(|item| item.tc_name == "cm_shellexecute")
        .unwrap();
    assert_eq!(item.row, "file.shell_execute");
    assert_eq!(item.description, "Open with macOS (Shell Execute)");
    harness.app.internal_command = Some(InternalCommandDialog::new());
    harness
        .app
        .on_internal_command(InternalCmdMsg::Filter("cm_shellexecute".into()));
    harness.app.on_internal_command(InternalCmdMsg::Choose(0));
    let effects = harness.app.on_internal_command(InternalCmdMsg::Run);
    assert!(effects.iter().any(|effect| matches!(effect,
        Effect::Dispatch(_, commands) if matches!(commands.as_slice(),
            [Command::ShellExecute { panel: None, path: None }]))));
    assert!(matches!(
        reach::palette_command(item.row),
        Some(Command::ShellExecute { .. })
    ));
    let effects = harness.app.apply(crate::app::Message::Palette(
        crate::app::palette::PaletteMsg::MenuBar(
            crate::app::palette::menu_bar::MenuBarMsg::Chosen(item.row.into()),
        ),
    ));
    assert!(effects.iter().any(|effect| matches!(effect,
        Effect::Dispatch(_, commands) if matches!(commands.as_slice(),
            [Command::ShellExecute { panel: None, path: None }]))));
    harness
        .app
        .keymap
        .assign("Meta+Shift+F12".parse().unwrap(), item.row)
        .unwrap();
    assert!(matches!(
        harness
            .app
            .keymap
            .bindings()
            .iter()
            .find(|b| b.name == item.row)
            .unwrap()
            .command,
        Command::ShellExecute { .. }
    ));
    // The synthetic parent row must never launch the real entry behind the engine cursor.
    let pane = harness.app.pane_mut(PanelId::Left);
    pane.through_parent_row(Command::MoveCursor {
        panel: None,
        step: rc_engine::CursorStep::First,
    });
    assert!(
        matches!(pane.through_parent_row(Command::ShellExecute { panel: None, path: None }),
        Some(Command::ShellExecute { path: Some(path), .. }) if path == "..")
    );
}

#[tokio::test]
async fn compare_dirs_internal_command_matches_mark_menu() {
    use super::InternalCmdMsg;
    use crate::app::{
        harness::{Harness, tree},
        palette::{PaletteMsg, menu_bar::MenuBarMsg},
    };
    use rc_engine::{Command, CommandKind, CommandRef, PanelId, UserCommandDraft};

    let left = tree(&[("same.txt", "same"), ("left.txt", "left")]);
    let right = tree(&[("same.txt", "same"), ("right.txt", "right")]);
    let command = super::all_commands()
        .into_iter()
        .find(|command| command.tc_name == "cm_comparedirs")
        .expect("Compare Directories internal command");
    assert_eq!(command.row, "compare.select_differences");
    assert_eq!(command.description, "Compare Directories");

    for mode in ["menu", "selector", "user_command", "shortcut"] {
        let mut harness = Harness::open_with_db(left.path(), right.path()).await;
        // Removing the default key must not disable menu or internal execution.
        harness
            .app
            .keymap
            .unassign(&"Shift+F2".parse().unwrap())
            .unwrap();
        match mode {
            "menu" => {
                harness
                    .send(Message::Palette(PaletteMsg::MenuBar(MenuBarMsg::Chosen(
                        command.row.into(),
                    ))))
                    .await;
            }
            "selector" => {
                harness
                    .send(Message::Palette(PaletteMsg::MenuBar(MenuBarMsg::Chosen(
                        "commands.execute_internal".into(),
                    ))))
                    .await;
                for message in [
                    InternalCmdMsg::Filter("cm_comparedirs".into()),
                    InternalCmdMsg::Choose(0),
                    InternalCmdMsg::Run,
                ] {
                    harness.send(Message::InternalCommand(message)).await;
                }
            }
            "user_command" => {
                let engine = harness.app.engine().clone();
                engine
                    .dispatch(Command::SaveUserCommand {
                        id: None,
                        command: UserCommandDraft {
                            name: "em_compare".into(),
                            action: CommandRef {
                                kind: CommandKind::Internal,
                                command: "cm_comparedirs".into(),
                                ..Default::default()
                            },
                            ..Default::default()
                        },
                    })
                    .await
                    .unwrap();
                engine
                    .dispatch(Command::RunUserCommand {
                        name: "em_compare".into(),
                        panel: None,
                        params: None,
                    })
                    .await
                    .unwrap();
                harness.settle().await;
            }
            _ => {
                harness
                    .app
                    .keymap
                    .assign("Meta+Shift+F12".parse().unwrap(), command.row)
                    .unwrap();
                harness.press("Meta+Shift+F12").await;
            }
        }
        for (panel, expected) in [(PanelId::Left, "left.txt"), (PanelId::Right, "right.txt")] {
            let selection = &harness.app.pane(panel).state.selection;
            assert_eq!(selection.len(), 1, "{mode}: {panel:?}");
            assert!(selection.contains(expected), "{mode}: {panel:?}");
        }
    }
}

#[tokio::test]
async fn internal_save_and_restore_selection_work_across_panels_from_every_entry_point() {
    use super::InternalCmdMsg;
    use crate::app::{
        harness::{Harness, tree},
        palette::{PaletteMsg, menu_bar::MenuBarMsg},
    };
    use rc_engine::{
        Command, CommandKind, CommandRef, PanelId, UserCommandDraft, user_commands::tc_names,
    };
    let left = tree(&[("beko.zip", "zip")]);
    let right = tree(&[("beko.zip", "zip"), ("other.rar", "rar")]);
    for mode in ["selector", "user_command", "shortcut"] {
        let mut harness = Harness::open_with_db(left.path(), right.path()).await;
        if mode == "selector" {
            harness
                .app
                .keymap
                .unassign(&"NumDivide".parse().unwrap())
                .unwrap();
        }
        harness.press("Meta+A").await;
        for (alias, key) in [
            ("cm_saveselection", "Meta+Shift+F11"),
            ("cm_restoreselection", "Meta+Shift+F12"),
        ] {
            match mode {
                "selector" => {
                    harness
                        .send(Message::Palette(PaletteMsg::MenuBar(MenuBarMsg::Chosen(
                            "commands.execute_internal".into(),
                        ))))
                        .await;
                    for message in [
                        InternalCmdMsg::Filter(alias.into()),
                        InternalCmdMsg::Choose(0),
                        InternalCmdMsg::Run,
                    ] {
                        harness.send(Message::InternalCommand(message)).await;
                    }
                }
                "user_command" => {
                    let engine = harness.app.engine().clone();
                    engine
                        .dispatch(Command::SaveUserCommand {
                            id: None,
                            command: UserCommandDraft {
                                name: format!("em_{alias}"),
                                action: CommandRef {
                                    kind: CommandKind::Internal,
                                    command: alias.into(),
                                    ..Default::default()
                                },
                                ..Default::default()
                            },
                        })
                        .await
                        .unwrap();
                    engine
                        .dispatch(Command::RunUserCommand {
                            name: format!("em_{alias}"),
                            panel: None,
                            params: None,
                        })
                        .await
                        .unwrap();
                    harness.settle().await;
                }
                _ => {
                    harness
                        .app
                        .keymap
                        .assign(key.parse().unwrap(), tc_names::row_of(alias).unwrap())
                        .unwrap();
                    harness.press(key).await;
                }
            }
            if alias == "cm_saveselection" {
                harness.press("Tab").await;
            }
        }
        let selection = &harness.app.pane(PanelId::Right).state.selection;
        assert_eq!(selection.len(), 1, "{mode}");
        assert!(selection.contains("beko.zip"), "{mode}");
    }
}

#[tokio::test]
async fn execute_internal_archive_commands_match_file_menu_dialogs() {
    use super::InternalCmdMsg;
    use crate::app::{
        archive_ops::ArchiveDialog,
        harness::{Harness, tree},
        palette::{PaletteMsg, menu_bar::MenuBarMsg},
    };

    let left = tree(&[("left.txt", "left"), ("left.zip", "not yet extracted")]);
    let right = tree(&[("right.txt", "right"), ("right.zip", "not yet extracted")]);
    for (row, alias) in [
        ("archive.pack", "cm_packfiles"),
        ("archive.extract", "cm_unpackfiles"),
    ] {
        for right_active in [false, true] {
            let mut harness = Harness::open(left.path(), right.path()).await;
            if right_active {
                harness.press("Tab").await;
            }
            harness.press("Meta+A").await;
            harness
                .send(Message::Palette(PaletteMsg::MenuBar(MenuBarMsg::Chosen(
                    row.into(),
                ))))
                .await;
            let menu = harness
                .app
                .archive
                .take()
                .expect("File menu archive dialog");
            harness
                .send(Message::Palette(PaletteMsg::MenuBar(MenuBarMsg::Chosen(
                    "commands.execute_internal".into(),
                ))))
                .await;
            assert!(harness.app.internal_command.is_some());
            for message in [
                InternalCmdMsg::Filter(alias.into()),
                InternalCmdMsg::Choose(0),
                InternalCmdMsg::Run,
            ] {
                harness.send(Message::InternalCommand(message)).await;
            }
            assert!(harness.app.internal_command.is_none());
            let dialog = harness
                .app
                .archive
                .as_ref()
                .expect("Execute Internal Command archive dialog");
            match (menu, dialog) {
                (ArchiveDialog::Pack(menu), ArchiveDialog::Pack(internal)) => {
                    assert_eq!(internal.panel, menu.panel);
                    assert_eq!(internal.sources, menu.sources);
                    assert_eq!(internal.name, menu.name);
                    assert_eq!(internal.settings, menu.settings);
                    assert_eq!(internal.step, menu.step);
                    assert_eq!(internal.adding, menu.adding);
                }
                (ArchiveDialog::Extract(menu), ArchiveDialog::Extract(internal)) => {
                    assert_eq!(internal.panel, menu.panel);
                    assert_eq!(internal.archives, menu.archives);
                    assert_eq!(internal.target, menu.target);
                    assert_eq!(internal.mask, menu.mask);
                    assert_eq!(internal.own_folder, menu.own_folder);
                    assert_eq!(internal.keep_paths, menu.keep_paths);
                    assert_eq!(internal.conflict, menu.conflict);
                }
                _ => panic!("{alias} must open the File menu's archive dialog"),
            }
            assert!(
                harness.app.engine().ops().jobs().is_empty(),
                "wait for confirmation"
            );
        }
    }
}

#[tokio::test]
async fn columns_align_for_different_text_lengths_and_widths() {
    let renderer =
        <iced::Renderer as Headless>::new(Font::DEFAULT, Pixels(13.0), Some("tiny-skia"))
            .await
            .expect("software renderer");
    let tokens = theme::tokens(true);
    let commands = [
        FilteredCommand {
            tc_name: "cm_copy",
            row: "copy",
            description: "Copy files".to_owned(),
        },
        FilteredCommand {
            tc_name: "cm_addpathandfilenametocmdline",
            row: "compare.select_differences",
            description: "A substantially longer command description".to_owned(),
        },
    ];

    for width in [350.0, 660.0, 1000.0] {
        let positions: Vec<_> = commands
            .iter()
            .map(|cmd| {
                let mut element: Element<'_, Message> = command_line(cmd, tokens).into();
                let mut tree = Tree::new(element.as_widget());
                let limits = layout::Limits::new(Size::ZERO, Size::new(width, 100.0));
                let node = element
                    .as_widget_mut()
                    .layout(&mut tree, &renderer, &limits);
                node.children()
                    .iter()
                    .map(|child| child.bounds())
                    .collect::<Vec<_>>()
            })
            .collect();

        assert_eq!(positions[0], positions[1], "column layout at width {width}");
        assert_eq!(positions[0].len(), 3);
        for pair in positions[0].windows(2) {
            assert!(pair[0].x + pair[0].width <= pair[1].x);
        }
        assert!(positions[0][2].x + positions[0][2].width <= width);
    }
}
