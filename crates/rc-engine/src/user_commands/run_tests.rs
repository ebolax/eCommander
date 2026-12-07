use super::{RowCommand, row_command};
use crate::{
    Command, CommandKind, CommandRef, UserCommandDraft,
    test_support::{headless_with_db, tree},
    user_commands::{AskSource, tc_names},
};

#[test]
fn toggle_terminal_alias_uses_the_standard_binding_and_context() {
    assert!(
        tc_names::TC_NAMES
            .windows(2)
            .all(|pair| pair[0].0 < pair[1].0)
    );
    let row = tc_names::row_of("cm_toggleterminalandlist").unwrap();
    assert_eq!(row, "panel.toggle_terminal");
    assert!(
        matches!(row_command(row), Some(RowCommand::Binding(command))
        if matches!(*command, Command::ToggleTerminal { panel: None }))
    );
    let mut keymap = crate::Keymap::standard();
    keymap
        .assign("Meta+Shift+F12".parse().unwrap(), row)
        .unwrap();
    let binding = keymap
        .bindings()
        .iter()
        .find(|binding| binding.name == row)
        .unwrap();
    assert_eq!(binding.when, crate::KeyContext::Always);
}

#[tokio::test]
async fn external_terminal_alias_resolves_for_internal_actions() {
    assert!(
        tc_names::TC_NAMES
            .windows(2)
            .all(|pair| pair[0].0 < pair[1].0)
    );
    for name in ["cm_externalterminal", "CM_ExternalTerminal"] {
        assert!(crate::user_commands::is_row_name(name));
        let row = tc_names::row_of(name).unwrap();
        assert_eq!(row, "terminal.external");
        assert!(
            matches!(row_command(row), Some(RowCommand::Binding(command))
            if matches!(*command, Command::ExternalTerminal { panel: None }))
        );
        let root = tree(&[]);
        let engine = headless_with_db(root.path()).await;
        // Reach real dispatch without opening a native app: a remote folder is rejected.
        engine.state().panel_mut(crate::PanelId::Left).path.backend =
            rc_vfs::BackendId::Sftp { connection_id: 1 };
        let action = CommandRef {
            kind: CommandKind::Internal,
            command: name.into(),
            ..Default::default()
        };
        engine
            .dispatch(Command::SaveUserCommand {
                id: None,
                command: UserCommandDraft {
                    name: "em_external_terminal".into(),
                    action: action.clone(),
                    ..Default::default()
                },
            })
            .await
            .unwrap();
        let error = engine
            .dispatch(Command::RunUserCommand {
                name: "em_external_terminal".into(),
                panel: None,
                params: None,
            })
            .await
            .unwrap_err();
        assert!(matches!(
            error,
            crate::EngineError::ExternalTerminalLocalOnly
        ));
        let error = engine
            .run_command_ref(
                &action,
                "External terminal".into(),
                AskSource::Own {
                    name: "em_external_terminal".into(),
                },
                None,
                None,
                Vec::new(),
            )
            .await
            .unwrap_err();
        assert!(matches!(
            error,
            crate::EngineError::ExternalTerminalLocalOnly
        ));
    }
}

#[tokio::test]
async fn shell_execute_runs_as_an_internal_row_user_command_and_toolbar_action() {
    assert!(
        tc_names::TC_NAMES
            .windows(2)
            .all(|pair| pair[0].0 < pair[1].0)
    );
    let row = tc_names::row_of("cm_ShellExecute").unwrap();
    assert_eq!(row, "file.shell_execute");
    assert!(
        matches!(row_command(row), Some(RowCommand::Binding(command))
        if matches!(*command, Command::ShellExecute { panel: None, path: None }))
    );

    // An empty panel verifies engine execution without starting any native applications.
    let root = tree(&[]);
    for name in ["cm_ShellExecute", row] {
        let engine = headless_with_db(root.path()).await;
        let action = CommandRef {
            kind: CommandKind::Internal,
            command: name.into(),
            ..Default::default()
        };
        engine
            .dispatch(Command::SaveUserCommand {
                id: None,
                command: UserCommandDraft {
                    name: "em_shell_execute".into(),
                    action: action.clone(),
                    ..Default::default()
                },
            })
            .await
            .unwrap();
        engine
            .dispatch(Command::RunUserCommand {
                name: "em_shell_execute".into(),
                panel: None,
                params: None,
            })
            .await
            .unwrap();
        engine
            .run_command_ref(
                &action,
                "Shell Execute".into(),
                AskSource::Own {
                    name: "em_shell_execute".into(),
                },
                None,
                None,
                Vec::new(),
            )
            .await
            .unwrap();
    }
}
