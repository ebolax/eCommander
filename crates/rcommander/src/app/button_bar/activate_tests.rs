use rc_engine::{BarPlace, ButtonBar, PanelId};

use crate::app::{
    Message,
    archive_ops::ArchiveDialog,
    button_bar::{BbMsg, MenuMsg},
    harness::{Harness, tree},
    palette::{PaletteMsg, menu_bar::MenuBarMsg},
};

#[tokio::test]
async fn archive_buttons_open_the_file_menu_dialog_before_running() {
    let root = tree(&[
        ("one.txt", "one"),
        ("two.zip", "not extracted before confirmation"),
    ]);
    let target = tree(&[]);
    for (row, alias) in [
        ("archive.pack", "cm_PackFiles"),
        ("archive.extract", "cm_UnpackFiles"),
        ("archive.pack_here", "cm_PackFilesHere"),
        ("archive.extract_here", "cm_UnpackFilesHere"),
    ] {
        for command in [row, alias] {
            for overflow in [false, true] {
                let mut harness = Harness::open(root.path(), target.path()).await;
                let mut spec = rc_engine::button_bars::default_spec();
                let index = rc_engine::button_bars::DEFAULT_ROWS
                    .iter()
                    .position(|candidate| {
                        *candidate
                            == Some(match row {
                                "archive.pack" => "archive.pack_here",
                                "archive.extract" => "archive.extract_here",
                                _ => row,
                            })
                    })
                    .expect("default archive button");
                let rc_engine::BarItem::Button(button) = &mut spec.items[index] else {
                    panic!("archive button");
                };
                let rc_engine::ButtonAction::Command(action) = &mut button.action else {
                    panic!("archive command");
                };
                action.command = command.into();
                harness.app.button_bar.bars = vec![ButtonBar {
                    id: 1,
                    name: "Default".into(),
                    spec,
                }];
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
                if overflow {
                    harness
                        .send(Message::ButtonBar(BbMsg::More(BarPlace::Horizontal, index)))
                        .await;
                    harness
                        .send(Message::ButtonBar(BbMsg::Menu(MenuMsg::Pick(index))))
                        .await;
                } else {
                    harness
                        .send(Message::ButtonBar(BbMsg::Press(
                            BarPlace::Horizontal,
                            index,
                        )))
                        .await;
                }
                match (
                    menu,
                    harness
                        .app
                        .archive
                        .as_ref()
                        .expect("toolbar archive dialog"),
                ) {
                    (ArchiveDialog::Pack(menu), ArchiveDialog::Pack(toolbar)) => {
                        assert_eq!(toolbar.panel, menu.panel);
                        assert_eq!(toolbar.target_panel, menu.target_panel);
                        assert_eq!(toolbar.sources, menu.sources);
                        assert_eq!(toolbar.name, menu.name);
                        assert_eq!(toolbar.settings, menu.settings);
                        assert_eq!(toolbar.step, menu.step);
                        assert_eq!(toolbar.adding, menu.adding);
                    }
                    (ArchiveDialog::Extract(menu), ArchiveDialog::Extract(toolbar)) => {
                        assert_eq!(toolbar.panel, menu.panel);
                        assert_eq!(toolbar.target_panel, menu.target_panel);
                        assert_eq!(toolbar.archives, menu.archives);
                        assert_eq!(toolbar.target, menu.target);
                        assert_eq!(toolbar.mask, menu.mask);
                        assert_eq!(toolbar.own_folder, menu.own_folder);
                        assert_eq!(toolbar.keep_paths, menu.keep_paths);
                        assert_eq!(toolbar.conflict, menu.conflict);
                    }
                    _ => panic!("toolbar and File menu must open the same kind of dialog"),
                }
                assert!(harness.app.engine().ops().jobs().is_empty());
                assert!(
                    std::fs::read_dir(target.path())
                        .expect("target folder")
                        .next()
                        .is_none()
                );
                assert!(root.path().join("one.txt").exists());
                assert!(root.path().join("two.zip").exists());
            }
        }
    }
}

#[tokio::test]
async fn group_buttons_match_mark_menu_and_apply_only_the_entered_mask() {
    let root = tree(&[("one.txt", "one"), ("two.log", "two")]);
    for (row, index, deselect) in [
        ("panel.select_by_mask", 8, false),
        ("panel.deselect_by_mask", 9, true),
    ] {
        for overflow in [false, true] {
            let mut harness = Harness::open(root.path(), root.path()).await;
            harness.app.button_bar.bars = vec![ButtonBar {
                id: 1,
                name: "Default".into(),
                spec: rc_engine::button_bars::default_spec(),
            }];
            if deselect {
                harness
                    .send(Message::Key("Meta+A".parse().expect("chord")))
                    .await;
            }
            let before = harness.app.pane(PanelId::Left).state.selection.clone();
            harness
                .send(Message::Palette(PaletteMsg::MenuBar(MenuBarMsg::Chosen(
                    row.into(),
                ))))
                .await;
            let menu_prompt = harness.app.prompt.take().expect("Mark menu prompt");
            if overflow {
                harness
                    .send(Message::ButtonBar(BbMsg::More(BarPlace::Horizontal, 6)))
                    .await;
                harness
                    .send(Message::ButtonBar(BbMsg::Menu(MenuMsg::Pick(index))))
                    .await;
            } else {
                harness
                    .send(Message::ButtonBar(BbMsg::Press(
                        BarPlace::Horizontal,
                        index,
                    )))
                    .await;
            }
            assert_eq!(harness.app.prompt.as_ref(), Some(&menu_prompt));
            assert_eq!(harness.app.pane(PanelId::Left).state.selection, before);
            harness.send(Message::PromptInput("*.txt".into())).await;
            harness.send(Message::PromptSubmit).await;
            let selected = &harness.app.pane(PanelId::Left).state.selection;
            assert_eq!(selected.contains("one.txt"), !deselect);
            assert_eq!(selected.contains("two.log"), deselect);
            assert_eq!(selected.len(), 1);
        }
    }
}

#[tokio::test]
async fn compare_toolbar_button_matches_mark_menu_without_a_shortcut() {
    let left = tree(&[("same.txt", "same"), ("left.txt", "left")]);
    let right = tree(&[("same.txt", "same"), ("right.txt", "right")]);
    let index = rc_engine::button_bars::DEFAULT_ROWS
        .iter()
        .position(|row| *row == Some("compare.select_differences"))
        .unwrap();
    for overflow in [false, true] {
        let mut harness = Harness::open_with_db(left.path(), right.path()).await;
        harness
            .app
            .keymap
            .unassign(&"Shift+F2".parse().unwrap())
            .unwrap();
        harness
            .send(Message::Palette(PaletteMsg::MenuBar(MenuBarMsg::Chosen(
                "compare.select_differences".into(),
            ))))
            .await;
        let expected = [PanelId::Left, PanelId::Right]
            .map(|panel| harness.app.pane(panel).state.selection.clone());
        harness
            .app
            .engine()
            .dispatch(rc_engine::Command::DeselectAll {
                panel: Some(PanelId::Left),
            })
            .await
            .unwrap();
        harness
            .app
            .engine()
            .dispatch(rc_engine::Command::DeselectAll {
                panel: Some(PanelId::Right),
            })
            .await
            .unwrap();
        harness.settle().await;
        harness.app.button_bar.bars = vec![ButtonBar {
            id: 1,
            name: "Default".into(),
            spec: rc_engine::button_bars::default_spec(),
        }];
        if overflow {
            harness
                .send(Message::ButtonBar(BbMsg::More(BarPlace::Horizontal, index)))
                .await;
            harness
                .send(Message::ButtonBar(BbMsg::Menu(MenuMsg::Pick(index))))
                .await;
        } else {
            harness
                .send(Message::ButtonBar(BbMsg::Press(
                    BarPlace::Horizontal,
                    index,
                )))
                .await;
        }
        for (panel, names) in [PanelId::Left, PanelId::Right].into_iter().zip(expected) {
            assert!(!names.is_empty());
            assert_eq!(harness.app.pane(panel).state.selection, names);
        }
    }
}
