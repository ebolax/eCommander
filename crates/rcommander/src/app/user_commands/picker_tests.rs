use super::choices;
use rc_engine::{CommandRef, UserCommand};

fn command(id: i64, name: &str, tooltip: &str) -> UserCommand {
    UserCommand {
        id,
        name: name.into(),
        action: CommandRef::default(),
        tooltip: tooltip.into(),
        icon_path: String::new(),
        icon_index: 0,
    }
}

#[test]
fn picker_sorts_by_command_name_and_keeps_tooltips_and_identities_distinct() {
    let source = vec![
        command(1, "em_zebra", "First tooltip"),
        command(2, "em_alpha", "  Last tooltip  "),
        command(3, "em_beta", "   "),
    ];
    let options = choices(&source);
    assert_eq!(
        options
            .iter()
            .map(|option| option.name.as_str())
            .collect::<Vec<_>>(),
        ["em_alpha", "em_beta", "em_zebra"]
    );
    assert_eq!(options[0].to_string(), "em_alpha - Last tooltip");
    assert_eq!(options[1].to_string(), "em_beta");
    // Reading choices must not reorder the shared source or alter saved tooltips.
    assert_eq!(source[0].name, "em_zebra");
    assert_eq!(source[1].tooltip, "  Last tooltip  ");
}

#[test]
fn picker_reflects_empty_changed_and_deleted_catalogue_entries() {
    assert!(choices(&[]).is_empty());
    let mut source = vec![command(1, "em_old", "Original")];
    let before = choices(&source);
    source[0].name = "em_new".into();
    source[0].tooltip = "Updated".into();
    let after = choices(&source);
    assert_eq!(before[0].name, "em_old");
    assert_eq!(after[0].to_string(), "em_new - Updated");
    source.clear();
    assert!(choices(&source).is_empty());
}
