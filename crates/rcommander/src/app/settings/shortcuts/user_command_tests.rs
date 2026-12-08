use super::{CommandKeyKind, options};
use crate::app::user_commands::picker;
use rc_engine::{CommandRef, Keymap, Overrides, UserCommand};

#[test]
fn shortcut_user_commands_match_the_shared_picker_and_keep_bindable_names() {
    let commands: Vec<_> = [("em_zebra", "First"), ("em_alpha", "Last")]
        .into_iter()
        .enumerate()
        .map(|(index, (name, tooltip))| UserCommand {
            id: index as i64 + 1,
            name: name.into(),
            action: CommandRef::default(),
            tooltip: tooltip.into(),
            icon_path: String::new(),
            icon_index: 0,
        })
        .collect();
    let shared = picker::choices(&commands);
    let shortcuts = options(CommandKeyKind::Own, &commands, &[]);
    assert_eq!(shortcuts[0].name, "em_alpha");
    for (option, shared) in shortcuts.iter().zip(&shared) {
        assert_eq!(option.name, shared.name);
        assert_eq!(option.label, shared.to_string());
        let mut map = Keymap::standard();
        let key = "Meta+Shift+F12".parse().unwrap();
        map.assign(key, &option.name).unwrap();
        let (restored, stale) =
            Keymap::with_overrides(&Overrides::parse(&map.overrides().to_string()).unwrap());
        assert!(stale.is_empty());
        assert_eq!(
            restored.holder(&"Meta+Shift+F12".parse().unwrap()),
            Some(option.name.as_str())
        );
    }
    assert!(options(CommandKeyKind::Own, &[], &[]).is_empty());
}
