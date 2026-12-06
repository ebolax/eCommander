use super::FileFilter;
use crate::{
    Command, Engine, Keymap, Overrides, PanelId, VfsPath, settings::setting, test_support::tree,
};

#[test]
fn programs_filter_is_removed_and_old_tab_filters_fall_back_to_all_files() {
    assert!(
        serde_json::from_value::<Command>(serde_json::json!({
            "command": "panel.file_filter",
            "params": {"filter": {"kind": "programs"}}
        }))
        .is_err()
    );
    assert_eq!(
        FileFilter::from_stored(r#"{"kind":"programs"}"#),
        FileFilter::All
    );
    assert!(setting("filters.programs").is_none());
    assert!(
        Keymap::standard()
            .holder(&"Ctrl+F11".parse().unwrap())
            .is_none()
    );
    let overrides = Overrides::parse("Meta+Shift+F12=file_filter_programs").unwrap();
    let (map, stale) = Keymap::with_overrides(&overrides);
    assert_eq!(stale.len(), 1);
    assert!(map.holder(&"Meta+Shift+F12".parse().unwrap()).is_none());
}

#[tokio::test]
async fn mask_filters_still_match_names_and_keep_folders_visible() {
    let root = tree(&[
        ("notes.txt", "text"),
        ("app.exe", "program"),
        ("folder/", ""),
    ]);
    let engine = Engine::open(VfsPath::local(root.path()), VfsPath::local(root.path()))
        .await
        .unwrap();
    let filter = FileFilter::Mask("*.txt".into());
    assert_eq!(FileFilter::from_stored(&filter.stored()), filter);
    let matcher = filter.matcher().unwrap();
    let state = engine.state();
    let entries = &state.panel(PanelId::Left).entries;
    for (name, visible) in [("notes.txt", true), ("app.exe", false), ("folder", true)] {
        let entry = entries.iter().find(|entry| entry.name == name).unwrap();
        assert_eq!(matcher.shows(entry), visible, "{name}");
    }
    let mut flat_entry = entries
        .iter()
        .find(|entry| entry.name == "notes.txt")
        .unwrap()
        .clone();
    flat_entry.name = "sub/notes.txt".into();
    assert!(matcher.shows(&flat_entry));
    assert!(FileFilter::All.matcher().is_none());
}
