use super::{assignable_row, choices};
use rc_engine::{Keymap, Overrides, user_commands::tc_names};

#[test]
fn shared_catalogue_is_alphabetic_and_keeps_all_aliases_and_descriptions() {
    let all = choices(false);
    assert_eq!(all.len(), tc_names::TC_NAMES.len());
    assert!(all.windows(2).all(|pair| pair[0].name < pair[1].name));
    for option in &all {
        assert_eq!(tc_names::row_of(option.name), Some(option.row));
        assert!(!option.description.is_empty());
    }
    assert!(all.iter().any(|option| option.name == "cm_feedtolist"));
}

#[test]
fn shortcut_choices_only_offer_bindings_that_survive_reload() {
    let options = choices(true);
    assert!(!options.is_empty());
    assert!(options.windows(2).all(|pair| pair[0].name < pair[1].name));
    assert!(options.iter().any(|option| option.name == "cm_feedtolist"));
    for option in options {
        let row = assignable_row(option.name).expect("assignable choice");
        let mut map = Keymap::standard();
        let chord = "Meta+Shift+F12".parse().unwrap();
        map.assign(chord, &row).unwrap();
        let overrides = Overrides::parse(&map.overrides().to_string()).unwrap();
        let (reloaded, stale) = Keymap::with_overrides(&overrides);
        assert!(stale.is_empty(), "{}", option.name);
        assert!(
            reloaded
                .bindings()
                .iter()
                .any(|binding| binding.name == row)
        );
    }
    assert!(assignable_row("unknown.command").is_none());
}
