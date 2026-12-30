use super::*;
use crate::app::{
    archive_ops::ArchiveDialog,
    harness::{Harness, tree},
};

#[tokio::test]
async fn here_actions_use_the_clicked_entry_and_panel_in_native_and_drawn_menus() {
    let left = tree(&[
        ("left.txt", "left"),
        ("left.zip", "archive"),
        ("old.log", "old selection"),
    ]);
    let right = tree(&[
        ("right.txt", "right"),
        ("right.zip", "archive"),
        ("old.log", "old selection"),
    ]);
    for (alias, pack) in [("cm_packfileshere", true), ("cm_unpackfileshere", false)] {
        for panel in [PanelId::Left, PanelId::Right] {
            for interaction in ["native", "click", "keyboard"] {
                let mut harness = Harness::open(left.path(), right.path()).await;
                let engine = harness.app.engine().clone();
                engine
                    .dispatch(Command::SelectByMask(rc_engine::MaskRequest {
                        panel: Some(panel),
                        mask: Some("*.log".into()),
                    }))
                    .await
                    .expect("old selection");
                harness.settle().await;
                let stem = if panel == PanelId::Left {
                    "left"
                } else {
                    "right"
                };
                let name = format!("{stem}.{}", if pack { "txt" } else { "zip" });
                let pane = harness.app.pane(panel);
                let row = pane
                    .entries()
                    .iter()
                    .position(|entry| entry.name == name)
                    .expect("clicked file")
                    + usize::from(pane.has_parent_row());
                harness
                    .send(Message::ContextMenu(ContextMessage::Row(panel, row)))
                    .await;
                let open = harness
                    .app
                    .context_menu
                    .as_ref()
                    .expect("context menu")
                    .clone();
                let index = open
                    .items
                    .iter()
                    .position(|item| item.choice == Choice::Internal(alias))
                    .expect("here action");
                assert_eq!(harness.app.active, panel);
                if interaction == "native" {
                    let request = harness.app.shell_request(&open);
                    assert_eq!(request.names, [name.clone()]);
                    assert_eq!(request.own[index].title, open.items[index].label);
                    assert!(request.own[index].key.is_none());
                    harness
                        .send(Message::ContextMenu(ContextMessage::Shell(
                            Box::new(open),
                            ShellOutcome::Run(index),
                        )))
                        .await;
                } else {
                    harness
                        .send(Message::ContextMenu(ContextMessage::Shell(
                            Box::new(open),
                            ShellOutcome::Failed,
                        )))
                        .await;
                    let choice = harness
                        .app
                        .context_menu
                        .as_ref()
                        .expect("drawn fallback")
                        .items[index]
                        .choice
                        .clone();
                    if interaction == "keyboard" {
                        for _ in 0..index {
                            harness.press("ArrowDown").await;
                        }
                        assert_eq!(harness.app.context_menu.as_ref().unwrap().cursor, index);
                        harness.press("Enter").await;
                    } else {
                        harness
                            .send(Message::ContextMenu(ContextMessage::Pick(choice)))
                            .await;
                    }
                }
                assert!(harness.app.context_menu.is_none());
                let folder = if panel == PanelId::Left {
                    left.path()
                } else {
                    right.path()
                };
                match harness.app.archive.as_ref().expect("archive options") {
                    ArchiveDialog::Pack(dialog) if pack => {
                        assert_eq!(dialog.sources, [name]);
                        assert_eq!(dialog.panel, panel);
                        assert_eq!(dialog.target_panel, panel);
                        assert_eq!(
                            dialog.name,
                            folder.join(format!("{stem}.zip")).display().to_string()
                        );
                    }
                    ArchiveDialog::Extract(dialog) if !pack => {
                        assert_eq!(dialog.archives, [name]);
                        assert_eq!(dialog.panel, panel);
                        assert_eq!(dialog.target_panel, panel);
                        assert_eq!(dialog.target, folder.display().to_string());
                    }
                    _ => panic!("{alias} must open its existing dialog"),
                }
                assert!(engine.ops().jobs().is_empty(), "confirmation required");
            }
        }
    }
}

#[tokio::test]
async fn permanent_delete_confirms_the_clicked_panel_before_any_removal() {
    let left = tree(&[("keep.txt", "keep")]);
    let right = tree(&[("target.txt", "target")]);
    let panel = PanelId::Right;
    for native in [true, false] {
        let mut harness = Harness::open(left.path(), right.path()).await;
        let row = usize::from(harness.app.pane(panel).has_parent_row());
        harness
            .send(Message::ContextMenu(ContextMessage::Row(panel, row)))
            .await;
        let open = harness.app.context_menu.clone().unwrap();
        let index = open
            .items
            .iter()
            .position(|item| matches!(item.choice, Choice::DeletePermanent(_)))
            .unwrap();
        assert_eq!(open.items[index - 1].key(), Some(&"F8".parse().unwrap()));
        assert_eq!(open.items[index].key(), Some(&"Shift+F8".parse().unwrap()));
        if native {
            harness
                .send(Message::ContextMenu(ContextMessage::Shell(
                    Box::new(open),
                    ShellOutcome::Run(index),
                )))
                .await;
        } else {
            harness
                .send(Message::ContextMenu(ContextMessage::Shell(
                    Box::new(open),
                    ShellOutcome::Failed,
                )))
                .await;
            let choice = harness.app.context_menu.as_ref().unwrap().items[index]
                .choice
                .clone();
            harness
                .send(Message::ContextMenu(ContextMessage::Pick(choice)))
                .await;
        }
        let dialog = harness.app.file_ops.dialog.as_ref().expect("confirmation");
        assert_eq!(dialog.kind, rc_engine::FileDialog::DeletePermanent);
        assert_eq!(dialog.panel, panel);
        assert_eq!(dialog.single.as_deref(), Some("target.txt"));
        assert!(left.path().join("keep.txt").exists());
        assert!(right.path().join("target.txt").exists());
    }
}

#[tokio::test]
async fn default_application_follows_open_and_targets_the_clicked_panel() {
    let left = tree(&[("other.png", "")]);
    let right = tree(&[("a.png", ""), ("b.png", "")]);
    let db = rc_db::Db::open_in_memory().await.unwrap();
    db.set(rc_engine::settings::INTERNAL_IMAGES_KEY, &true)
        .await
        .unwrap();
    let mut h = Harness::open_on_db(left.path(), right.path(), db).await;
    let panel = PanelId::Right;
    let pane = h.app.pane(panel);
    let row = pane.state.index_of("b.png").unwrap() + usize::from(pane.has_parent_row());
    h.send(Message::ContextMenu(ContextMessage::Row(panel, row)))
        .await;
    let open = h.app.context_menu.clone().unwrap();
    assert_eq!(h.app.pane(panel).cursor_row(), row);
    let index = open
        .items
        .iter()
        .position(|item| item.choice == Choice::OpenDefault)
        .unwrap();
    let native = h.app.shell_request(&open);
    assert_eq!(native.own[index - 1].title, "Open");
    assert_eq!(native.own[index].title, "Open with Default Application");
    assert!(native.own[index].key.is_none());
    let effects = h.app.shell_closed(open.clone(), ShellOutcome::Run(index));
    h.app.shell_closed(open, ShellOutcome::Failed);
    let drawn = h.app.context_menu.as_ref().unwrap();
    assert_eq!(drawn.items[index].choice, Choice::OpenDefault);
    let clicked = h
        .app
        .on_context_menu(ContextMessage::Pick(Choice::OpenDefault));
    for result in [effects, clicked] {
        assert!(
            matches!(result.as_slice(), [Effect::Dispatch(PanelId::Right, commands)]
            if matches!(commands.as_slice(), [Command::ShellExecute { panel: Some(PanelId::Right), path: None }]))
        );
    }
    assert!(h.app.context_menu.is_none());
}

#[tokio::test]
async fn make_alias_captures_only_local_entries_in_both_menus() {
    let left = tree(&[("other", "")]);
    let right = tree(&[("one", ""), ("two", "")]);
    let mut harness = Harness::open(left.path(), right.path()).await;
    let panel = PanelId::Right;
    let row = usize::from(harness.app.pane(panel).has_parent_row());
    harness
        .send(Message::ContextMenu(ContextMessage::Row(panel, row)))
        .await;
    let open = harness.app.context_menu.as_ref().unwrap();
    let request = harness.app.shell_request(open);
    let mut moved = request
        .own
        .iter()
        .enumerate()
        .filter(|(_, item)| item.after_finder_info);
    let (index, _) = moved.next().expect("entry after Finder info");
    assert!(matches!(open.items[index].choice, Choice::MakeAlias(_)));
    assert!(moved.next().is_none());

    let folder = &harness.app.pane(panel).state.path.path;
    let target = Target::Entries(vec!["one".into(), "two".into()]);
    for native in [true, false] {
        let items = harness.app.items(panel, &target, native);
        assert!(items.iter().any(|item| matches!(&item.choice,
            Choice::MakeAlias(paths) if paths.as_ref() == [folder.join("one"), folder.join("two")]
        )));
        assert!(
            !harness
                .app
                .items(panel, &Target::Folder, native)
                .iter()
                .any(|item| matches!(item.choice, Choice::MakeAlias(_)))
        );
    }
}
