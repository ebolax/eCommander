use super::*;
use iced::keyboard::{
    Key,
    key::{Code, Named, Physical},
};

#[test]
fn remapped_always_shortcuts_keep_named_keys_and_cmd_away_from_the_shell() {
    let mut map = Keymap::standard();
    map.unassign(&"Ctrl+Shift+a".parse().unwrap()).unwrap();
    map.assign("Meta+F11".parse().unwrap(), "tab_list").unwrap();
    let reserved = reserved_keys(&map);
    assert!(
        !reserved.iter().any(
            |key| key.character == "a" && key.modifiers == (Modifiers::CTRL | Modifiers::SHIFT)
        )
    );
    let key = reserved.iter().find(|key| key.character == "F11").unwrap();
    assert!(key.matches(
        &Key::Named(Named::F11),
        Physical::Code(Code::F11),
        Modifiers::LOGO
    ));
    assert!(!key.matches(
        &Key::Named(Named::F11),
        Physical::Code(Code::F11),
        Modifiers::empty()
    ));
    map.assign("Meta+t".parse().unwrap(), "tab_list").unwrap();
    let reserved = reserved_keys(&map);
    assert!(reserved.iter().any(|key| key.matches(
        &Key::Character("t".into()),
        Physical::Code(Code::KeyT),
        Modifiers::LOGO
    )));
    map.assign("Ctrl+c".parse().unwrap(), "clipboard_copy_files")
        .unwrap();
    assert!(
        !reserved_keys(&map)
            .iter()
            .any(|key| key.character == "c" && key.modifiers == Modifiers::CTRL)
    );
}

#[test]
fn terminal_keeps_only_effective_tab_navigation_shortcuts_from_the_shell() {
    use rc_engine::PanelView;

    for (shortcut, name, backwards, modifiers) in [
        ("Ctrl+Tab", "tabs.next", false, Modifiers::CTRL),
        (
            "Ctrl+Shift+Tab",
            "tab_previous",
            true,
            Modifiers::CTRL | Modifiers::SHIFT,
        ),
    ] {
        let mut map = Keymap::standard();
        let default = shortcut.parse().unwrap();
        let custom: rc_engine::Chord = "Meta+F11".parse().unwrap();
        let switches_tab = |map: &Keymap, chord| {
            matches!(map.lookup(chord, PanelView::Terminal),
                Some(Command::NextTab(request)) if request.backwards == backwards)
        };
        let reserves_default = |map: &Keymap| {
            reserved_keys(map).iter().any(|key| {
                key.matches(
                    &Key::Named(Named::Tab),
                    Physical::Code(Code::Tab),
                    modifiers,
                )
            })
        };
        assert!(switches_tab(&map, &default));
        assert!(reserves_default(&map));
        map.unassign(&default).unwrap();
        map.assign(custom.clone(), name).unwrap();
        let map = Keymap::with_overrides(&map.overrides()).0;
        assert!(map.lookup(&default, PanelView::Terminal).is_none());
        assert!(!reserves_default(&map));
        assert!(switches_tab(&map, &custom));
        assert!(reserved_keys(&map).iter().any(|key| key.matches(
            &Key::Named(Named::F11),
            Physical::Code(Code::F11),
            Modifiers::LOGO
        )));
    }
}
