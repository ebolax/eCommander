use super::*;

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
    let archives: Vec<_> = items[start..start + 5]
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
            "archive.test",
        ]
    );
    for (offset, label) in [(1, "Pack Here..."), (3, "Unpack Here...")] {
        let BarItem::Entry { text, .. } = &items[start + offset] else {
            unreachable!()
        };
        assert_eq!(text.replace('&', ""), label);
    }
}
