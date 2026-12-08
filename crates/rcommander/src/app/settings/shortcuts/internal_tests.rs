use super::{InternalKeyMsg, resolve};
use crate::app::{
    archive_ops::ArchiveDialog,
    harness::{Harness, tree},
    settings::{
        SettingsDialog,
        draft::{Draft, Loaded},
        shortcuts::{self, ShortcutsMsg},
    },
};
use rc_engine::{Chord, Keymap, Overrides};

fn open(harness: &mut Harness) {
    let mut dialog = SettingsDialog::new();
    dialog.draft = Some(Draft::new(Loaded {
        values: Vec::new(),
        retention: Vec::new(),
        shells: Vec::new(),
        workspaces: Vec::new(),
        fonts: Vec::new(),
    }));
    dialog.busy = false;
    harness.app.settings = Some(dialog);
}

fn send(harness: &mut Harness, message: InternalKeyMsg) {
    harness
        .app
        .shortcuts_message(ShortcutsMsg::Internal(message));
}

#[tokio::test]
async fn internal_shortcut_records_reloads_and_opens_here_dialog() {
    let root = tree(&[("file.txt", "data")]);
    let mut harness = Harness::open(root.path(), root.path()).await;
    harness.press("Meta+A").await;
    open(&mut harness);
    send(&mut harness, InternalKeyMsg::Open);
    send(
        &mut harness,
        InternalKeyMsg::Edit(" CM_PackFilesHere ".into()),
    );
    send(&mut harness, InternalKeyMsg::Record);
    harness.press("Meta+Shift+F12").await;
    let dialog = harness.app.settings.as_ref().unwrap();
    let map = shortcuts::keymap_of(dialog.draft.as_ref().unwrap());
    let selected = dialog.shortcuts.selected.as_ref().unwrap();
    assert_eq!(selected.name, "archive.pack_here");
    assert!(shortcuts::row_of(&map.rows(), selected).is_some());
    let overrides = Overrides::parse(&map.overrides().to_string()).unwrap();
    let (reloaded, stale) = Keymap::with_overrides(&overrides);
    assert!(stale.is_empty());
    assert_eq!(
        reloaded.holder(&"Meta+Shift+F12".parse::<Chord>().unwrap()),
        Some("archive.pack_here")
    );
    harness.app.keymap = reloaded;
    harness.app.settings = None;
    harness.press("Meta+Shift+F12").await;
    assert!(matches!(harness.app.archive, Some(ArchiveDialog::Pack(_))));
    assert!(harness.app.engine().ops().jobs().is_empty());
}

#[tokio::test]
async fn internal_shortcut_validates_cancels_and_confirms_conflicts() {
    let (_root, mut harness) = Harness::temp().await;
    open(&mut harness);
    send(&mut harness, InternalKeyMsg::Open);
    send(&mut harness, InternalKeyMsg::Edit("cm_unknown".into()));
    send(&mut harness, InternalKeyMsg::Record);
    let dialog = harness.app.settings.as_ref().unwrap();
    assert!(dialog.note.as_ref().unwrap().1);
    assert!(dialog.shortcuts.recording.is_none());
    send(
        &mut harness,
        InternalKeyMsg::Edit("cm_packfileshere".into()),
    );
    send(&mut harness, InternalKeyMsg::Record);
    harness.press("Escape").await;
    assert!(
        harness
            .app
            .settings
            .as_ref()
            .unwrap()
            .shortcuts
            .recording
            .is_none()
    );
    send(&mut harness, InternalKeyMsg::Open);
    send(
        &mut harness,
        InternalKeyMsg::Edit("cm_packfileshere".into()),
    );
    send(&mut harness, InternalKeyMsg::Record);
    harness.press("F5").await;
    assert!(
        harness
            .app
            .settings
            .as_ref()
            .unwrap()
            .shortcuts
            .asking
            .is_some()
    );
    harness
        .send(shortcuts::page_message(ShortcutsMsg::Replace))
        .await;
    let draft = harness
        .app
        .settings
        .as_ref()
        .unwrap()
        .draft
        .as_ref()
        .unwrap();
    assert_eq!(
        shortcuts::keymap_of(draft).holder(&"F5".parse().unwrap()),
        Some("archive.pack_here")
    );
    assert_eq!(resolve("cm_srcbrief").as_deref(), Some("view_brief"));
    assert_eq!(
        resolve("archive.extract_here").as_deref(),
        Some("archive.extract_here")
    );
    assert!(resolve("cm_unknown").is_none());
    assert!(resolve("").is_none());
    // Selection must retain the standard row's parameters rather than parse a bare command.
    let mut map = shortcuts::keymap_of(draft);
    let expected = map
        .bindings()
        .iter()
        .find(|binding| binding.name == "view_brief")
        .unwrap()
        .command
        .clone();
    let key: Chord = "Meta+Shift+F11".parse().unwrap();
    map.assign(key.clone(), &resolve("cm_srcbrief").unwrap())
        .unwrap();
    let (reloaded, stale) =
        Keymap::with_overrides(&Overrides::parse(&map.overrides().to_string()).unwrap());
    assert!(stale.is_empty());
    assert_eq!(
        reloaded.lookup(&key, rc_engine::PanelView::Files),
        Some(&expected)
    );
}

#[test]
fn shell_execute_alias_is_assignable_without_a_default_key() {
    assert_eq!(
        resolve("CM_ShellExecute").as_deref(),
        Some("file.shell_execute")
    );
}

#[test]
fn feed_to_list_alias_is_assignable_without_a_default_key() {
    assert_eq!(
        resolve(" CM_FeedToList ").as_deref(),
        Some("files.feed_to_list")
    );
    assert!(
        !Keymap::standard()
            .rows()
            .iter()
            .any(|row| row.name == "files.feed_to_list")
    );
}
