use super::*;

#[test]
fn native_menu_preserves_all_existing_commands_and_copy_formats() {
    for target in [Target::Folder, Target::Entries(vec!["file.txt".to_owned()])] {
        for checksums in [false, true] {
            let own = items(&target, false, checksums, true, |key| Some(key.clone()));
            let native = items(&target, true, checksums, true, |key| Some(key.clone()));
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
        false,
        |key| (key == &rename_chord()).then(|| moved.clone()),
    );
    assert_eq!(native[0].choice, Choice::OpenDefault);
    assert_eq!(native[1].key(), Some(&moved));
    assert_eq!(
        native.len(),
        6,
        "default application, rename, archive actions, name and full-path copy"
    );
}

#[test]
fn here_actions_are_available_without_shortcuts_for_entries_only() {
    for native in [false, true] {
        let entries = items(
            &Target::Entries(vec!["file.zip".into()]),
            native,
            false,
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
            !items(&Target::Folder, native, false, true, |_| None)
                .iter()
                .any(|item| matches!(item.choice, Choice::Internal(_)))
        );
    }
}

#[test]
fn clipboard_actions_depend_on_the_target_and_pasteboard_not_key_assignments() {
    let entry = Target::Entries(vec!["a".into()]);
    assert!(clipboard_items(&Target::Folder, true, false, |_| None).is_empty());
    let copy = clipboard_items(&entry, false, false, |_| None);
    assert_eq!(copy.len(), 1);
    assert_eq!(
        copy[0].choice,
        Choice::Clipboard("clipboard_copy_files", None)
    );
    let moved: Chord = "Meta+Shift+V".parse().unwrap();
    let paste = clipboard_items(&Target::Folder, true, true, |_| Some(moved.clone()));
    assert_eq!(paste.len(), 1);
    assert_eq!(
        paste[0].choice,
        Choice::Clipboard("clipboard_paste_files", Some(moved))
    );
    assert_eq!(clipboard_items(&entry, false, true, |_| None).len(), 2);
}

#[test]
fn cut_requires_local_entries_and_uses_the_assigned_shortcut() {
    let entries = Target::Entries(vec!["a".into(), "b".into()]);
    let moved: Chord = "Meta+Shift+X".parse().unwrap();
    let items = clipboard_items(&entries, true, true, |name| {
        (name == "clipboard_cut_files").then(|| moved.clone())
    });
    assert_eq!(items.len(), 3);
    assert_eq!(
        items[0].choice,
        Choice::Clipboard("clipboard_cut_files", Some(moved))
    );
    assert_eq!(
        clipboard_items(&entries, true, false, |_| None)[0].choice,
        Choice::Clipboard("clipboard_cut_files", None)
    );
    assert!(clipboard_items(&Target::Entries(vec![]), true, false, |_| None).is_empty());
}

#[test]
fn permanent_delete_requires_eligible_entries_and_survives_unbinding() {
    let entry = Target::Entries(vec!["a".into(), "b".into()]);
    for native in [false, true] {
        for (target, enabled) in [
            (&Target::Folder, true),
            (&Target::Entries(vec![]), true),
            (&entry, false),
        ] {
            assert!(
                !items(target, native, false, enabled, |key| Some(key.clone()))
                    .iter()
                    .any(|item| matches!(item.choice, Choice::DeletePermanent(_)))
            );
        }
        let unbound = items(&entry, native, false, true, |_| None);
        assert!(
            unbound
                .iter()
                .any(|item| item.choice == Choice::DeletePermanent(None))
        );
    }
}
