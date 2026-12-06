use super::*;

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
    let items = items(file, &keymap, &entries);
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
    for (offset, label) in [(1, "Pack Here..."), (3, "Unpack Here...")] {
        let BarItem::Entry { text, .. } = &items[start + offset] else {
            unreachable!()
        };
        assert_eq!(text.replace('&', ""), label);
    }
}
