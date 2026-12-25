use super::{RowCommand, row_command};
use crate::{
    Command, CommandKind, CommandRef, UserCommandDraft,
    test_support::{headless_with_db, tree},
    user_commands::{AskSource, tc_names},
};

#[tokio::test]
async fn feed_to_list_internal_command_dispatches_to_the_window_without_a_default_key() {
    let root = tree(&[]);
    let engine = headless_with_db(root.path()).await;
    let mut events = engine.subscribe();
    assert_eq!(
        tc_names::row_of("CM_FeedToList"),
        Some("files.feed_to_list")
    );
    engine
        .dispatch(Command::SaveUserCommand {
            id: None,
            command: UserCommandDraft {
                name: "em_feed".into(),
                action: CommandRef {
                    kind: CommandKind::Internal,
                    command: "cm_feedtolist".into(),
                    ..Default::default()
                },
                ..Default::default()
            },
        })
        .await
        .unwrap();
    engine
        .dispatch(Command::RunUserCommand {
            name: "em_feed".into(),
            panel: None,
            params: None,
        })
        .await
        .unwrap();
    let mut announced = false;
    while let Ok(event) = events.try_recv() {
        if matches!(event, crate::EngineEvent::WindowRow { name } if name == "files.feed_to_list") {
            announced = true;
        }
    }
    assert!(announced);
}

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

#[tokio::test]
async fn elevated_programs_share_launch_routing_and_keep_parameters_and_folder() {
    use crate::recover::LockOrRecover as _;
    use crate::{
        Outcome, StartItemDraft, StartItemKind,
        user_commands::{UserCommandsOutcome, launch::STARTED},
    };

    let root = tree(&[("sample.txt", "data")]);
    let engine = headless_with_db(root.path()).await;
    let marker = root.path().to_str().unwrap().to_owned();
    let action = CommandRef {
        command: "/bin/echo".into(),
        params: format!("\"{marker}\" %P%N"),
        folder: marker.clone(),
        elevated: true,
        ..Default::default()
    };
    engine
        .save_user_command(
            None,
            UserCommandDraft {
                name: "em_admin_probe".into(),
                action: action.clone(),
                ..Default::default()
            },
        )
        .await
        .unwrap();
    let saved = engine
        .save_start_item(
            None,
            None,
            StartItemDraft {
                kind: StartItemKind::Item,
                title: "Admin probe".into(),
                action: Some(action.clone()),
            },
        )
        .await
        .unwrap();
    let Outcome::UserCommands(saved) = saved else {
        panic!("saved start item")
    };
    let UserCommandsOutcome::Saved { id } = *saved else {
        panic!("saved id")
    };
    engine
        .run_user_command("em_admin_probe", None, None)
        .await
        .unwrap();
    engine.run_start_item(id, None, None).await.unwrap();
    engine
        .run_command_ref(
            &action,
            "Admin probe".into(),
            AskSource::Own {
                name: "em_admin_probe".into(),
            },
            None,
            None,
            Vec::new(),
        )
        .await
        .unwrap();
    let launches = STARTED.lock_or_recover("tests.admin_launches");
    let launches: Vec<_> = launches
        .iter()
        .filter(|launch| launch.args.first() == Some(&marker))
        .collect();
    assert_eq!(launches.len(), 3);
    for launch in launches {
        assert!(launch.elevated);
        assert_eq!(launch.folder.as_deref(), Some(root.path()));
        assert_eq!(
            launch.args[1],
            root.path().join("sample.txt").to_str().unwrap()
        );
    }
}

#[test]
fn removed_aliases_are_unknown_and_current_commands_still_resolve() {
    for name in [
        "cm_settingsappearance",
        "cm_exchange",
        "cm_exchangewithtabs",
        "cm_exchangeselection",
    ] {
        assert_eq!(tc_names::row_of(name), None, "{name}");
    }
    assert!(row_command("settings.appearance").is_none());
    for (name, row) in [
        ("cm_settings", "settings"),
        ("cm_swappanels", "panel.swap"),
        ("cm_swappanelswithtabs", "swap_with_tabs"),
        ("cm_invertselection", "panel.invert_selection"),
    ] {
        assert_eq!(tc_names::row_of(&name.to_ascii_uppercase()), Some(row));
        assert!(row_command(row).is_some(), "{name}");
    }
}
