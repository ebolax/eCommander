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
    let mut spec = review.plan.spec().clone();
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
    h.send(filters(Filters::Clear)).await;
    assert_eq!(draft(&h), "");
    h.send(filters(Filters::Reset)).await;
    assert_eq!(draft(&h), spec.excludes);
    h.send(filters(Filters::Clear)).await;
    h.send(paste("cancelled/**")).await;
    h.press("Escape").await;
    assert!(h.app.file_ops.dialog.is_none());
    assert!(engine.ops().jobs().is_empty());

    h.send(open).await;
    assert_eq!(draft(&h), spec.excludes);
    h.send(filters(Filters::Clear)).await;
    h.send(paste("*.tmp\n\n cache folder/** ")).await;
    spec.excludes = "*.tmp\ncache folder/**".into();
    assert_eq!(
        engine
            .prepare_rclone(PanelId::Left)
            .await
            .unwrap()
            .spec()
            .excludes,
        "*.tmp\n.git/**"
    );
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

fn filters(edit: Filters) -> Message {
    Message::FileOps(FileOpsMsg::RcloneFilters(edit))
}

fn paste(value: &str) -> Message {
    filters(Filters::Edit(text_editor::Action::Edit(
        text_editor::Edit::Paste(value.to_owned().into()),
    )))
}

fn draft(h: &Harness) -> String {
    h.app
        .file_ops
        .dialog
        .as_ref()
        .unwrap()
        .rclone
        .as_ref()
        .unwrap()
        .filters
        .text()
}

#[tokio::test]
async fn ok_validates_edits_and_applies_them_only_to_the_current_sync() {
    let root = tree(&[("source/a.txt", "one"), ("target/", "")]);
    let binary = root.path().join("rclone");
    fs::write(
        &binary,
        r#"#!/bin/sh
if [ "$1" = version ]; then echo 'rclone vtest'; else
    printf '%s\n' "$@" > "$0.args"
    echo '[]'
fi
"#,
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
            value: serde_json::json!("*.tmp"),
        })
        .await
        .unwrap();
    engine
        .dispatch(Command::ToggleSelection {
            panel: Some(PanelId::Left),
            names: vec!["a.txt".into()],
        })
        .await
        .unwrap();
    h.settle().await;
    h.send(Message::Palette(PaletteMsg::MenuBar(MenuBarMsg::Chosen(
        "rclone.sync".into(),
    ))))
    .await;
    h.send(filters(Filters::Clear)).await;
    h.send(paste(&"x".repeat(65537))).await;
    h.press("Enter").await;
    assert_eq!(
        h.app.file_ops.dialog.as_ref().unwrap().error,
        Some("rclone_invalid_exclusions")
    );
    assert!(engine.ops().jobs().is_empty());
    h.send(filters(Filters::Clear)).await;
    h.send(paste("*.log")).await;
    h.send(filters(Filters::Edit(text_editor::Action::Edit(
        text_editor::Edit::Enter,
    ))))
    .await;
    h.send(Message::KeyCaptured("Enter".parse().unwrap())).await;
    assert!(engine.ops().jobs().is_empty());
    h.send(paste("photos/**")).await;
    h.press("Enter").await;
    let job = engine.ops().jobs().pop().unwrap();
    let JobKind::RcloneSync { spec } = job.kind else {
        panic!("sync")
    };
    assert_eq!(spec.excludes, "*.log\nphotos/**");
    let done = engine.ops().wait(job.id).await.unwrap();
    assert!(done.failures.is_empty(), "{:?}", done.failures);
    let args = fs::read_to_string(root.path().join("rclone.args")).unwrap();
    assert!(args.contains("--exclude\n*.log\n--exclude\nphotos/**\n"));
    assert!(!args.contains("*.tmp"));
    assert_eq!(
        engine
            .prepare_rclone(PanelId::Left)
            .await
            .unwrap()
            .spec()
            .excludes,
        "*.tmp"
    );
}
