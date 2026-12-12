use super::*;
use crate::app::{
    harness::{Harness, tree},
    palette::{PaletteMsg, menu_bar::MenuBarMsg},
};
use rc_engine::{
    Command, JobKind,
    settings::{RCLONE_COMMAND_KEY, RCLONE_EXCLUDES_KEY},
};
use std::{fs, os::unix::fs::PermissionsExt as _};

#[tokio::test]
async fn review_cancel_and_queue_keep_the_displayed_paths_entries_and_filters() {
    let root = tree(&[
        ("source/a.txt", "one"),
        ("source/photos/", ""),
        ("target/", ""),
    ]);
    let binary = root.path().join("rclone");
    fs::write(
        &binary,
        "#!/bin/sh\n[ \"$1\" = version ] || exit 1\necho 'rclone vtest'\n",
    )
    .unwrap();
    fs::set_permissions(&binary, fs::Permissions::from_mode(0o755)).unwrap();
    let mut h =
        Harness::open_with_db(&root.path().join("source"), &root.path().join("target")).await;
    h.app.dialog_windows.own = false;
    let engine = h.app.engine().clone();
    engine
        .set_protected_setting(RCLONE_COMMAND_KEY, &serde_json::json!(binary))
        .await
        .unwrap();
    engine
        .dispatch(Command::SetSetting {
            key: RCLONE_EXCLUDES_KEY.into(),
            value: serde_json::json!("*.tmp\n.git/**"),
        })
        .await
        .unwrap();
    let toggle = Command::ToggleSelection {
        panel: Some(PanelId::Left),
        names: vec!["a.txt".into(), "photos".into()],
    };
    engine.dispatch(toggle.clone()).await.unwrap();
    h.settle().await;
    let list = engine.ops().create_list("Later").unwrap();
    let open = Message::Palette(PaletteMsg::MenuBar(MenuBarMsg::Chosen(
        "rclone.sync".into(),
    )));
    h.send(open.clone()).await;
    let dialog = h.app.file_ops.dialog.as_ref().expect("review");
    assert!(!dialog.has_field() && dialog.queues());
    let review = dialog.rclone.as_ref().unwrap();
    assert_eq!(review.names.lines().count(), 2);
    assert!(review.names.lines().any(|name| name == "photos"));
    assert!(review.names.lines().any(|name| name == "a.txt"));
    drop(super::super::view::dialog_card(
        dialog,
        &[],
        theme::fixed(false),
    ));
    let spec = review.plan.spec().clone();
    assert_eq!(
        spec.root.path,
        root.path().join("source").canonicalize().unwrap()
    );
    assert_eq!(
        spec.target.path,
        root.path().join("target").canonicalize().unwrap()
    );
    assert_eq!(spec.sources.len(), 2);
    assert_eq!(spec.excludes, "*.tmp\n.git/**");
    assert!(engine.ops().jobs().is_empty());
    h.press("Escape").await;
    assert!(h.app.file_ops.dialog.is_none());
    assert!(engine.ops().jobs().is_empty());

    h.send(open).await;
    h.send(Message::FileOps(FileOpsMsg::QueueList(list.id)))
        .await;
    engine.dispatch(toggle).await.unwrap();
    engine
        .dispatch(Command::SetSetting {
            key: RCLONE_EXCLUDES_KEY.into(),
            value: serde_json::json!("*.bak"),
        })
        .await
        .unwrap();
    h.press("F2").await;
    assert!(h.app.file_ops.dialog.is_none());
    assert!(h.app.queue_window.is_some());
    assert!(h.app.file_ops.jobs.foreground().is_none());
    let entries = engine.ops().entries();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].list, list.id);
    let JobKind::RcloneSync { spec: queued } = &entries[0].job.kind else {
        panic!("sync")
    };
    assert_eq!(queued.as_ref(), &spec);
    assert!(!root.path().join("target/a.txt").exists());
}
