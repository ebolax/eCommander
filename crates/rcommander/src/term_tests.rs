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
