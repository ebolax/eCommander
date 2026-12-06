use crate::{Command, Engine, Outcome, PanelId, test_support::tree};

fn select(engine: &Engine, panel: PanelId, names: &[&str]) {
    engine.state().panel_mut(panel).selection =
        names.iter().map(|name| (*name).to_owned()).collect();
}
use rc_vfs::VfsPath;

#[tokio::test]
async fn saved_names_restore_in_either_panel_and_after_navigation() {
    use crate::PanelId::{Left, Right};
    let left = tree(&[
        ("beko.zip", "zip"),
        ("left.txt", "left"),
        ("sub/beko.zip", "zip"),
    ]);
    let right = tree(&[
        ("beko.zip", "zip"),
        ("right.txt", "right"),
        ("sub/beko.zip", "zip"),
    ]);
    for (source, target, source_only) in [(Left, Right, "left.txt"), (Right, Left, "right.txt")] {
        let engine = Engine::open(VfsPath::local(left.path()), VfsPath::local(right.path()))
            .await
            .unwrap();
        select(&engine, source, &["beko.zip", source_only]);
        engine.save_selection(Some(source));
        engine.select_all(Some(target));
        let Outcome::Panel(restored) = engine.restore_selection(Some(target)) else {
            panic!("panel");
        };
        assert_eq!(
            restored
                .selection
                .iter()
                .map(String::as_str)
                .collect::<Vec<_>>(),
            ["beko.zip"]
        );
        engine
            .dispatch(Command::Navigate {
                panel: Some(target),
                path: "sub".into(),
            })
            .await
            .unwrap();
        let Outcome::Panel(restored) = engine.restore_selection(Some(target)) else {
            panic!("panel");
        };
        assert!(restored.selection.contains("beko.zip"));
        engine.deselect_all(Some(source));
        let Outcome::Panel(restored) = engine.restore_selection(Some(source)) else {
            panic!("panel");
        };
        assert!(restored.selection.contains("beko.zip"));
        assert!(restored.selection.contains(source_only));
    }
}

#[tokio::test]
async fn explicit_and_automatic_saves_replace_one_shared_record() {
    use crate::PanelId::{Left, Right};
    let root = tree(&[("one.txt", "one"), ("two.txt", "two")]);
    let engine = Engine::open(VfsPath::local(root.path()), VfsPath::local(root.path()))
        .await
        .unwrap();
    select(&engine, Left, &["one.txt"]);
    engine.save_selection(Some(Left));
    select(&engine, Right, &["two.txt"]);
    engine.save_selection(Some(Right));
    let Outcome::Panel(restored) = engine.restore_selection(Some(Left)) else {
        panic!("panel");
    };
    assert_eq!(
        restored
            .selection
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>(),
        ["two.txt"]
    );
    engine.deselect_all(Some(Left));
    select(&engine, Left, &["one.txt"]);
    engine.remember_selection(Left, &[]);
    let Outcome::Panel(restored) = engine.restore_selection(Some(Right)) else {
        panic!("panel");
    };
    assert_eq!(
        restored
            .selection
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>(),
        ["one.txt"]
    );
    engine.deselect_all(Some(Left));
    engine.save_selection(Some(Left));
    let Outcome::Panel(restored) = engine.restore_selection(Some(Right)) else {
        panic!("panel");
    };
    assert!(
        restored.selection.contains("one.txt"),
        "empty shared record leaves the current selection alone"
    );
}

#[test]
fn removed_selection_import_export_commands_are_no_longer_accepted() {
    for id in [
        "panel.selection_to_file",
        "panel.selection_from_file",
        "panel.selection_from_text",
    ] {
        let params = if id == "panel.selection_from_text" {
            serde_json::json!({"text": "one.txt"})
        } else {
            serde_json::json!({"path": "selection.txt"})
        };
        assert!(
            serde_json::from_value::<Command>(serde_json::json!({
                "command": id, "params": params
            }))
            .is_err()
        );
    }
}
