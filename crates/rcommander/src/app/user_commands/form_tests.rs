use super::{CmdMsg, edit};
use rc_engine::{CommandKind, CommandRef};

#[test]
fn choosing_internal_commands_builds_a_sequence_without_losing_existing_rows() {
    for (initial, expected) in [
        ("", "cm_feedtolist"),
        ("cm_copy", "cm_copy,cm_feedtolist"),
        ("cm_copy, cm_list", "cm_copy, cm_list,cm_feedtolist"),
        ("cm_copy, ", "cm_copy, cm_feedtolist"),
        ("legacy_row", "legacy_row,cm_feedtolist"),
    ] {
        let mut action = CommandRef {
            kind: CommandKind::Internal,
            command: initial.into(),
            ..Default::default()
        };
        edit(&mut action, CmdMsg::InsertInternal("cm_feedtolist".into()));
        assert_eq!(action.command, expected);
        edit(
            &mut action,
            CmdMsg::InsertInternal("cm_packfileshere".into()),
        );
        assert_eq!(action.rows().last(), Some(&"cm_packfileshere"));
        let before = action.clone();
        edit(
            &mut action,
            CmdMsg::InsertInternal("unknown.command".into()),
        );
        assert_eq!(action, before);
    }
}

#[test]
fn internal_choice_does_not_modify_program_or_own_command_actions() {
    for kind in [CommandKind::Program, CommandKind::Own] {
        let mut action = CommandRef {
            kind,
            command: "existing".into(),
            params: "literal arguments".into(),
            ..Default::default()
        };
        let before = action.clone();
        edit(&mut action, CmdMsg::InsertInternal("cm_feedtolist".into()));
        assert_eq!(action, before);
    }
}

#[test]
fn user_command_choice_replaces_a_single_reference_and_preserves_other_draft_fields() {
    let mut action = CommandRef {
        kind: CommandKind::Own,
        command: "em_deleted".into(),
        params: "existing draft".into(),
        ..Default::default()
    };
    edit(&mut action, CmdMsg::SelectUserCommand("em_alpha".into()));
    assert_eq!(action.command, "em_alpha");
    edit(&mut action, CmdMsg::SelectUserCommand("em_beta".into()));
    assert_eq!(action.command, "em_beta");
    assert_eq!(action.params, "existing draft");
    assert_eq!(action.kind, CommandKind::Own);
}

#[test]
fn user_command_choice_appends_to_internal_sequences_but_cannot_change_a_program() {
    let mut action = CommandRef {
        kind: CommandKind::Internal,
        command: "cm_copy, em_existing, ".into(),
        ..Default::default()
    };
    edit(&mut action, CmdMsg::SelectUserCommand("em_alpha".into()));
    edit(&mut action, CmdMsg::SelectUserCommand("em_beta".into()));
    assert_eq!(
        action.rows(),
        ["cm_copy", "em_existing", "em_alpha", "em_beta"]
    );
    let before = action.clone();
    for invalid in ["cm_copy", "em_", "not a command"] {
        edit(&mut action, CmdMsg::SelectUserCommand(invalid.into()));
        assert_eq!(action, before);
    }
    action.kind = CommandKind::Program;
    let before = action.clone();
    edit(&mut action, CmdMsg::SelectUserCommand("em_alpha".into()));
    assert_eq!(action, before);
}
