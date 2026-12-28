use crate::{Keymap, Overrides};

#[test]
fn internal_actions_without_default_keys_survive_reload_and_reset() {
    for name in [
        "workspaces.deactivate",
        "file.shell_execute",
        "files.feed_to_list",
        "terminal.external",
        "panel.save_selection",
        "archive.pack_here",
        "archive.extract_here",
        "toggle_bar.button_bar",
    ] {
        let chord = "Meta+Shift+F12".parse().unwrap();
        let mut map = Keymap::standard();
        map.assign(chord, name).unwrap();
        let text = map.overrides().to_string();
        let (mut restored, stale) = Keymap::with_overrides(&Overrides::parse(&text).unwrap());
        assert!(stale.is_empty());
        let row = restored
            .rows()
            .into_iter()
            .find(|row| row.name == name)
            .unwrap();
        assert_eq!(
            row.command.unwrap().id(),
            if name.starts_with("toggle_bar.") {
                "view.toggle_button_bar"
            } else {
                name
            }
        );
        restored.reset(name);
        assert!(!restored.rows().iter().any(|row| row.name == name));
    }
    assert!(
        Keymap::standard()
            .assign("Meta+Shift+F12".parse().unwrap(), "unknown.internal")
            .is_err()
    );
}
