use crate::app::{
    Message,
    harness::{Harness, tree},
    palette::{
        PaletteMsg,
        menu_bar::{self, MenuBarMsg},
    },
};
use crate::platform::menu_bar::BarItem;

fn checked(harness: &Harness, id: &str) -> bool {
    harness
        .app
        .menu_checks()
        .into_iter()
        .find(|(name, _)| *name == id)
        .unwrap()
        .1
}

async fn choose(harness: &mut Harness, id: &str) {
    harness
        .send(Message::Palette(PaletteMsg::MenuBar(MenuBarMsg::Chosen(
            id.into(),
        ))))
        .await;
}

#[test]
fn stateful_native_items_are_checkable_but_actions_remain_plain() {
    let keys = rc_engine::Keymap::standard();
    let entries =
        crate::app::palette::entries(&keys, &crate::app::palette::reach::standard(), false);
    let menus = menu_bar::build(&keys, &entries, &[]);
    let item = |name: &str| {
        menus
            .iter()
            .flat_map(|menu| &menu.items)
            .find_map(|item| match item {
                BarItem::Entry { id, checked, .. } if *id == name => Some(*checked),
                _ => None,
            })
            .unwrap()
    };
    for id in super::IDS {
        assert_eq!(item(id), Some(false), "{id}");
    }
    for id in [
        "copy",
        "panel.refresh",
        "settings",
        "columns.configure",
        "archive.pack",
    ] {
        assert_eq!(item(id), None, "{id}");
    }
}

#[tokio::test]
async fn menu_and_shortcut_changes_follow_active_panel_without_leaking_view_or_sort() {
    let left = tree(&[("one.txt", "one")]);
    let right = tree(&[("two.txt", "two")]);
    let mut harness = Harness::open(left.path(), right.path()).await;
    assert!(checked(&harness, "view_full"));
    choose(&mut harness, "view_brief").await;
    choose(&mut harness, "sort_size").await;
    choose(&mut harness, "panel.toggle_hidden").await;
    assert!(checked(&harness, "view_brief"));
    assert!(!checked(&harness, "view_full"));
    assert!(checked(&harness, "sort_size"));
    assert!(!checked(&harness, "sort_name"));
    assert!(checked(&harness, "panel.toggle_hidden"));
    // Selecting the same sort reverses its direction and must keep its menu mark.
    choose(&mut harness, "sort_size").await;
    assert!(checked(&harness, "sort_size"));
    harness.press("Tab").await;
    assert!(checked(&harness, "view_full"));
    assert!(!checked(&harness, "view_brief"));
    assert!(checked(&harness, "sort_name"));
    assert!(!checked(&harness, "sort_size"));
    assert!(checked(&harness, "panel.toggle_hidden"));
    harness.press("Ctrl+F1").await;
    assert!(checked(&harness, "view_brief"));
    harness.press("Tab").await;
    assert!(checked(&harness, "sort_size"));
}

#[tokio::test]
async fn filters_and_persistent_switches_report_actual_state() {
    use rc_engine::{Command, EngineEvent, PanelChange, PanelId, file_filter::FileFilter};
    let root = tree(&[("one.txt", "one"), ("two.json", "two")]);
    let mut harness = Harness::headless(root.path()).await;
    harness
        .send(Message::Palette(PaletteMsg::MenuBar(
            MenuBarMsg::Settings {
                shown: true,
                automatic_columns: true,
                ignore_list: false,
            },
        )))
        .await;
    assert!(checked(&harness, "panel.toggle_auto_columns"));
    assert!(!checked(&harness, "panel.toggle_ignore_list"));
    assert!(checked(&harness, "file_filter_all"));
    harness
        .app
        .engine
        .dispatch(Command::SetFileFilter {
            panel: Some(PanelId::Left),
            filter: Some(FileFilter::Mask("*.txt".into())),
        })
        .await
        .unwrap();
    harness
        .send(Message::Engine(EngineEvent::Panel {
            panel: PanelId::Left,
            change: PanelChange::Listing,
        }))
        .await;
    assert!(checked(&harness, "panel.file_filter"));
    assert!(!checked(&harness, "file_filter_all"));
    choose(&mut harness, "file_filter_all").await;
    assert!(!checked(&harness, "panel.file_filter"));
    assert!(checked(&harness, "file_filter_all"));
    harness
        .send(Message::Palette(PaletteMsg::MenuBar(
            MenuBarMsg::Settings {
                shown: true,
                automatic_columns: false,
                ignore_list: true,
            },
        )))
        .await;
    assert!(!checked(&harness, "panel.toggle_auto_columns"));
    assert!(checked(&harness, "panel.toggle_ignore_list"));
}
