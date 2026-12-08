use super::*;
use crate::{
    Command, Keymap, Overrides,
    user_commands::{
        run::{RowCommand, row_command},
        tc_names,
    },
};

#[test]
fn aliases_are_lowercase_sorted_documented_and_resolve_to_runnable_actions() {
    let aliases = tc_names::TC_NAMES;
    assert!(aliases.windows(2).all(|pair| pair[0].0 < pair[1].0));
    let docs = include_str!("../../../../COMMANDS.md");
    for (alias, row) in aliases {
        assert!(
            alias
                .strip_prefix("cm_")
                .unwrap()
                .bytes()
                .all(|c| c.is_ascii_lowercase() || c == b'2'),
            "{alias}"
        );
        assert!(
            docs.contains(&format!("`{alias}`")),
            "undocumented: {alias}"
        );
        assert!(row_command(row).is_some(), "unrunnable: {alias} ({row})");
    }
}

#[test]
fn window_shortcuts_round_trip_with_context_and_without_arbitrary_registry_ids() {
    assert!(ROWS.windows(2).all(|pair| pair[0] < pair[1]));
    for name in ROWS {
        let key: crate::Chord = "Meta+Shift+F12".parse().unwrap();
        let mut map = Keymap::standard();
        map.assign(key.clone(), name).unwrap();
        let text = map.overrides().to_string();
        let (mut reloaded, stale) = Keymap::with_overrides(&Overrides::parse(&text).unwrap());
        assert!(stale.is_empty(), "{name}");
        let binding = reloaded
            .bindings()
            .iter()
            .find(|b| b.name == *name)
            .unwrap();
        assert!(
            matches!(&binding.command, Command::WindowAction { name: action } if action == name)
        );
        if let Some(window) = Keymap::shared_standard()
            .window()
            .iter()
            .find(|r| r.name == *name)
        {
            assert_eq!(binding.when, window.when);
        }
        reloaded.unassign(&key).unwrap();
        assert!(!reloaded.bindings().iter().any(|b| b.name == *name));
        assert!(matches!(row_command(name), Some(RowCommand::Window(action)) if action == *name));
    }
    assert!(
        Keymap::standard()
            .assign("Meta+Shift+F12".parse().unwrap(), "ops.delete")
            .is_err()
    );
}

#[tokio::test]
async fn ui_handoff_only_accepts_known_actions() {
    let root = crate::test_support::tree(&[]);
    let engine = crate::test_support::headless_with_db(root.path()).await;
    let mut events = engine.subscribe();
    engine
        .dispatch(Command::WindowAction {
            name: "tree_dialog".into(),
        })
        .await
        .unwrap();
    let mut found = false;
    while let Ok(event) = events.try_recv() {
        if matches!(event, crate::EngineEvent::WindowRow { name } if name == "tree_dialog") {
            found = true;
        }
    }
    assert!(found);
    assert!(
        engine
            .dispatch(Command::WindowAction {
                name: "ops.delete".into()
            })
            .await
            .is_err()
    );
    while let Ok(event) = events.try_recv() {
        assert!(!matches!(event, crate::EngineEvent::WindowRow { .. }));
    }
}

#[test]
fn pack_and_delete_internal_action_keeps_the_app_owned_dialog_handoff() {
    assert!(
        matches!(row_command(tc_names::row_of("cm_packanddelete").unwrap()),
        Some(RowCommand::Window(name)) if name == "pack_and_delete")
    );
}
