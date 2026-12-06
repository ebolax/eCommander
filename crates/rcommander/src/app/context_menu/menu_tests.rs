use super::*;

#[test]
fn native_menu_preserves_all_existing_commands_and_copy_formats() {
    for target in [Target::Folder, Target::Entries(vec!["file.txt".to_owned()])] {
        for checksums in [false, true] {
            let own = items(&target, false, checksums, |key| Some(key.clone()));
            let native = items(&target, true, checksums, |key| Some(key.clone()));
            assert_eq!(
                own.iter().map(|item| &item.choice).collect::<Vec<_>>(),
                native.iter().map(|item| &item.choice).collect::<Vec<_>>(),
            );
        }
    }
}

#[test]
fn moving_an_existing_shortcut_is_respected_by_the_native_menu() {
    let moved: Chord = "Meta+Shift+R".parse().expect("new rename chord");
    let native = items(
        &Target::Entries(vec!["file".to_owned()]),
        true,
        false,
        |key| (key == &rename_chord()).then(|| moved.clone()),
    );
    assert_eq!(native[0].key(), Some(&moved));
    assert_eq!(
        native.len(),
        5,
        "rename, archive actions, name and full-path copy"
    );
}

#[test]
fn here_actions_are_available_without_shortcuts_for_entries_only() {
    for native in [false, true] {
        let entries = items(
            &Target::Entries(vec!["file.zip".into()]),
            native,
            false,
            |_| None,
        );
        let archives: Vec<_> = entries
            .iter()
            .filter(|item| matches!(item.choice, Choice::Internal(_)))
            .collect();
        assert_eq!(archives.len(), 2);
        assert_eq!(archives[0].choice, Choice::Internal("cm_packfileshere"));
        assert_eq!(archives[1].choice, Choice::Internal("cm_unpackfileshere"));
        assert!(archives.iter().all(|item| item.key().is_none()));
        assert!(
            !items(&Target::Folder, native, false, |_| None)
                .iter()
                .any(|item| matches!(item.choice, Choice::Internal(_)))
        );
    }
}
