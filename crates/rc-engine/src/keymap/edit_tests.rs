use super::*;

fn reload(map: &Keymap) -> Keymap {
    let text = map.overrides().to_string();
    let (reloaded, stale) = Keymap::with_overrides(&Overrides::parse(&text).unwrap());
    assert!(stale.is_empty(), "{text}: {stale:?}");
    reloaded
}

#[test]
fn every_default_key_can_be_changed_removed_reloaded_and_reset() {
    let standard = Keymap::standard();
    let rows = standard.rows();
    assert!(rows.iter().all(|row| row.command.is_some()));
    for row in rows {
        let original: Chord = row.keys.parse().unwrap();
        let replacement: Chord = "Meta+Shift+F12".parse().unwrap();
        let mut map = standard.clone();
        map.unassign(&original).unwrap();
        map.assign(replacement.clone(), &row.name).unwrap();
        let mut restored = reload(&map);
        assert_eq!(restored.holder(&original), None, "{}", row.name);
        assert_eq!(restored.holder(&replacement), Some(row.name.as_str()));
        assert_eq!(
            restored
                .rows()
                .iter()
                .find(|r| r.keys == replacement.to_string())
                .unwrap()
                .when,
            row.when
        );
        restored.unassign(&replacement).unwrap();
        let mut restored = reload(&restored);
        assert_eq!(restored.holder(&replacement), None);
        restored.reset(&row.name);
        assert_eq!(restored.holder(&original), Some(row.name.as_str()));
        let restored = reload(&restored);
        assert_eq!(restored.holder(&original), Some(row.name.as_str()));
    }
}

#[test]
fn replacing_a_window_chord_really_removes_its_original_owner() {
    for window in Keymap::shared_standard().window() {
        let mut map = Keymap::standard();
        map.assign(window.chord.clone(), "panel.refresh").unwrap();
        let mut restored = reload(&map);
        assert_eq!(restored.holder(&window.chord), Some("panel.refresh"));
        assert!(
            restored
                .window_key(&window.chord, crate::PanelView::Files)
                .is_none()
        );
        assert!(matches!(
            restored.lookup(&window.chord, crate::PanelView::Files),
            Some(Command::Refresh { .. })
        ));
        restored.reset(&window.name);
        assert_eq!(
            restored.window_key(&window.chord, crate::PanelView::Files),
            Some(window.name.as_str())
        );
        assert!(
            restored
                .lookup(&window.chord, crate::PanelView::Files)
                .is_none()
        );
    }
}

#[test]
fn tab_escape_and_option_characters_are_assignable_and_survive_reload() {
    for key in [
        "Tab",
        "Shift+Tab",
        "Escape",
        "Ctrl+Escape",
        "Alt+a",
        "Meta+c",
    ] {
        let chord: Chord = key.parse().unwrap();
        let mut map = Keymap::standard();
        map.assign(chord.clone(), "tree_dialog").unwrap();
        let restored = reload(&map);
        assert_eq!(restored.holder(&chord), Some("tree_dialog"), "{key}");
    }
}

#[test]
fn removing_last_window_key_keeps_an_editable_placeholder_and_clean_reset() {
    for window in Keymap::shared_standard().window() {
        let mut map = Keymap::standard();
        map.unassign(&window.chord).unwrap();
        let mut restored = reload(&map);
        let row = restored
            .rows()
            .into_iter()
            .find(|row| row.name == window.name)
            .unwrap();
        assert!(row.keys.is_empty());
        assert!(row.changed);
        assert!(matches!(row.command, Some(Command::WindowAction { .. })));
        restored.reset(&window.name);
        assert!(restored.overrides().is_empty());
    }
}

#[tokio::test]
async fn the_entire_catalogue_can_be_rebound_in_one_persisted_configuration() {
    let standard = Keymap::standard();
    let mut map = standard.clone();
    for row in standard.rows() {
        map.unassign(&row.keys.parse().unwrap()).unwrap();
    }
    let mut keys = Vec::new();
    for bits in 1..8 {
        for letter in ('a'..='z').chain('0'..='9') {
            let key: Chord = format!(
                "Meta+{}{}{}{letter}",
                if bits & 1 != 0 { "Ctrl+" } else { "" },
                if bits & 2 != 0 { "Alt+" } else { "" },
                if bits & 4 != 0 { "Shift+" } else { "" }
            )
            .parse()
            .unwrap();
            if standard.holder(&key).is_none() {
                keys.push(key);
            }
        }
    }
    let aliases = crate::user_commands::tc_names::TC_NAMES;
    assert!(keys.len() >= aliases.len());
    for ((_, name), key) in aliases.iter().zip(&keys) {
        map.assign(key.clone(), name).unwrap();
    }
    let root = crate::test_support::tree(&[]);
    let engine = crate::test_support::headless_with_db(root.path()).await;
    engine
        .dispatch(Command::SetKeymap {
            overrides: map.overrides().to_string(),
        })
        .await
        .unwrap();
    let restored = engine.keymap().await;
    for ((_, name), key) in aliases.iter().zip(&keys) {
        assert_eq!(restored.holder(key), Some(*name));
    }
    for row in standard.rows() {
        assert!(restored.holder(&row.keys.parse().unwrap()).is_none());
    }
}
