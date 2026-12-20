use super::*;

#[test]
fn configuration_opens_shortcuts_after_settings() {
    let menu = MENUS
        .iter()
        .find(|menu| menu.id == "configuration")
        .unwrap();
    assert!(menu.slots.starts_with(&[
        Slot::Entry("settings"),
        Slot::Dialog("settings.shortcuts", Dialog::Page(Page::Shortcuts)),
    ]));
    assert!(!menu.slots.contains(&Slot::Dialog(
        "settings.host_keys",
        Dialog::Page(Page::HostKeys)
    )));
    assert_eq!(
        i18n::code_text("menubar", "settings.shortcuts"),
        "Shortcuts"
    );
}

#[test]
fn view_programs_is_removed_while_other_filters_remain() {
    let view = MENUS.iter().find(|menu| menu.id == "view").unwrap();
    assert!(!view.slots.contains(&Slot::Entry("file_filter_programs")));
    assert!(view.slots.contains(&Slot::Entry("file_filter_all")));
    assert!(view.slots.contains(&Slot::Entry("panel.file_filter")));
    let entries = super::super::entries(&Keymap::standard(), &reach::standard(), false);
    assert!(
        !entries
            .iter()
            .any(|entry| entry.name == "file_filter_programs")
    );
}

#[test]
fn load_list_file_is_removed_from_commands_and_menus() {
    assert!(
        serde_json::from_value::<rc_engine::Command>(serde_json::json!({
            "command": "panel.load_list",
            "params": {"path": "list.txt"}
        }))
        .is_err()
    );
    assert!(MENUS.iter().flat_map(|menu| menu.slots).all(|slot| {
        !matches!(
            slot,
            Slot::Entry("panel.load_list") | Slot::Dialog("load_list", _)
        )
    }));
}

#[test]
fn commands_counts_folders_immediately_after_compare_by_content() {
    let keymap = Keymap::standard();
    let entries = super::super::entries(&keymap, &reach::standard(), false);
    let commands = MENUS.iter().find(|menu| menu.id == "commands").unwrap();
    let count = rc_engine::user_commands::tc_names::row_of("cm_countdircontent").unwrap();
    let rows = items(commands, &keymap, &entries, &[]);
    assert!(rows.windows(2).any(|pair| matches!(
        pair,
        [BarItem::Entry { id: "compare.by_content", .. }, BarItem::Entry { id, text, .. }]
            if *id == count && text.split('\t').next() == Some("Count the size of every folder")
    )));
    let entry = entries.iter().find(|entry| entry.name == count).unwrap();
    let binding = keymap
        .bindings()
        .iter()
        .find(|row| row.name == count)
        .unwrap();
    assert_eq!(
        entry.action,
        super::super::Action::Press(binding.chord.clone())
    );
    assert_eq!(
        binding.command,
        rc_engine::Command::CountDirContent { panel: None }
    );
}

#[test]
fn mark_menu_copies_names_before_names_with_paths() {
    use rc_engine::{Command, NameFormat};

    let keymap = Keymap::standard();
    let entries = super::super::entries(&keymap, &reach::standard(), false);
    let mark = MENUS.iter().find(|menu| menu.id == "mark").unwrap();
    let items = items(mark, &keymap, &entries, &[]);
    let names = items
        .iter()
        .position(|item| {
            matches!(
                item,
                BarItem::Entry {
                    id: "copy_names",
                    ..
                }
            )
        })
        .expect("Copy names is visible");
    let BarItem::Entry { text, .. } = &items[names] else {
        unreachable!()
    };
    assert_eq!(text.replace('&', ""), "Copy names");
    assert!(matches!(
        items.get(names + 1),
        Some(BarItem::Entry {
            id: "copy_full_paths",
            ..
        })
    ));
    let entry = entries
        .iter()
        .find(|entry| entry.name == "copy_names")
        .unwrap();
    assert_eq!(
        entry.action,
        super::super::Action::Bound(Box::new(Command::CopyNames {
            panel: None,
            format: NameFormat::Names,
        }))
    );
}

#[test]
fn mark_menu_places_save_selection_immediately_before_restore_selection() {
    let mark = MENUS.iter().find(|menu| menu.id == "mark").unwrap();
    let save = mark
        .slots
        .iter()
        .position(|slot| *slot == Slot::Entry("panel.save_selection"))
        .unwrap();
    assert_eq!(
        mark.slots.get(save + 1),
        Some(&Slot::Entry("panel.restore_selection"))
    );
}

#[tokio::test]
async fn mark_menu_restores_the_other_panels_saved_selection() {
    use crate::app::{
        Message,
        harness::{Harness, tree},
        palette::PaletteMsg,
    };
    use rc_engine::PanelId;
    let left = tree(&[("beko.zip", "zip")]);
    let right = tree(&[("beko.zip", "zip"), ("other.rar", "rar")]);
    let mut harness = Harness::open(left.path(), right.path()).await;
    harness.press("Meta+A").await;
    harness
        .send(Message::Palette(PaletteMsg::MenuBar(MenuBarMsg::Chosen(
            "panel.save_selection".into(),
        ))))
        .await;
    harness.press("Tab").await;
    harness
        .send(Message::Palette(PaletteMsg::MenuBar(MenuBarMsg::Chosen(
            "panel.restore_selection".into(),
        ))))
        .await;
    let selection = &harness.app.pane(PanelId::Right).state.selection;
    assert_eq!(selection.len(), 1);
    assert!(selection.contains("beko.zip"));
}

#[test]
fn file_menu_places_here_actions_immediately_after_their_original_actions() {
    let keymap = Keymap::standard();
    let entries = super::super::entries(&keymap, &reach::standard(), false);
    let file = MENUS
        .iter()
        .find(|menu| menu.id == "file")
        .expect("File menu");
    let items = items(file, &keymap, &entries, &[]);
    let start = items
        .iter()
        .position(|item| {
            matches!(
                item,
                BarItem::Entry {
                    id: "archive.pack",
                    ..
                }
            )
        })
        .expect("Pack");
    let archives: Vec<_> = items[start..start + 4]
        .iter()
        .map(|item| match item {
            BarItem::Entry { id, .. } => *id,
            _ => panic!("contiguous archive actions"),
        })
        .collect();
    assert_eq!(
        archives,
        [
            "archive.pack",
            "archive.pack_here",
            "archive.extract",
            "archive.extract_here",
        ]
    );
    assert_eq!(items.get(start + 4), Some(&BarItem::Separator));
    for (offset, label) in [
        (1, "Pack Here\u{2026}"),
        (3, "Unpack Here\u{2026}"),
    ] {
        let BarItem::Entry { text, .. } = &items[start + offset] else {
            unreachable!()
        };
        assert_eq!(text.replace('&', ""), label);
    }
}

#[test]
fn file_comments_have_no_menu_palette_internal_command_or_shortcut_entry_points() {
    let name = "panel.toggle_comments";
    assert!(
        MENUS
            .iter()
            .all(|menu| !menu.slots.contains(&Slot::Entry(name)))
    );
    let mut keymap = Keymap::standard();
    assert!(!keymap.bindings().iter().any(|binding| binding.name == name));
    assert!(
        keymap
            .assign("Meta+Shift+F12".parse().unwrap(), name)
            .is_err()
    );
    assert!(rc_engine::user_commands::tc_names::row_of("cm_togglecomments").is_none());
    assert!(
        serde_json::from_value::<rc_engine::Command>(
            serde_json::json!({"command": name, "params": {}})
        )
        .is_err()
    );
    let entries = super::super::entries(&keymap, &reach::standard(), false);
    assert!(!entries.iter().any(|entry| entry.name == name));
}

#[test]
fn menu_uses_the_current_shortcut_after_assignment_and_removal() {
    let mut map = Keymap::standard();
    let file = MENUS.iter().find(|menu| menu.id == "file").unwrap();
    let label = |map: &Keymap| {
        let entries = super::super::entries(map, &reach::standard(), false);
        items(file, map, &entries, &[])
            .into_iter()
            .find_map(|item| match item {
                BarItem::Entry {
                    id: "archive.pack_here",
                    text,
                    ..
                } => Some(text),
                _ => None,
            })
            .unwrap()
    };
    let original = label(&map);
    let key = "Meta+Shift+F12".parse::<rc_engine::Chord>().unwrap();
    map.assign(key.clone(), "archive.pack_here").unwrap();
    assert_eq!(label(&map), format!("{original}\t⇧⌘F12"));
    map.unassign(&key).unwrap();
    assert_eq!(label(&map), original);
}

#[test]
fn menu_labels_distinguish_prompts_from_immediate_actions_and_windows() {
    for (id, label) in [
        ("copy", "Copy\u{2026}"),
        ("mkdir", "New folder\u{2026}"),
        ("checksum_create", "Create checksum files\u{2026}"),
        ("checksum_verify", "Verify checksums"),
        ("compare.by_content", "Compare by content"),
        ("file.properties", "Properties"),
        ("queue.window", "Queue"),
        ("settings", "Settings"),
    ] {
        assert_eq!(i18n::code_text("menubar", id), label, "{id}");
    }
}
