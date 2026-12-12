use crate::app::{
    Effect, Message,
    harness::{Harness, tree},
};

#[tokio::test]
async fn rclone_sync_adopts_foreground_progress_and_can_background_and_cancel() {
    use crate::app::file_ops::FileOpsMsg;
    use std::{fs, os::unix::fs::PermissionsExt as _};
    let root = tree(&[("source/a.txt", "source"), ("target/", "")]);
    let binary = root.path().join("rclone-test");
    fs::write(&binary, "#!/bin/sh\nif [ \"$1\" = version ]; then echo 'rclone vtest'; exit 0; fi\nif [ \"$1\" = lsjson ]; then echo '[{\"Path\":\"a.txt\",\"IsDir\":false}]'; exit 0; fi\necho '{\"stats\":{\"transfers\":2,\"totalTransfers\":7,\"transferring\":[{\"name\":\"child.txt\",\"bytes\":10,\"size\":100}]}}' >&2\nwhile :; do /bin/sleep 1; done\n").unwrap();
    fs::set_permissions(&binary, fs::Permissions::from_mode(0o755)).unwrap();
    let mut h =
        Harness::open_with_db(&root.path().join("source"), &root.path().join("target")).await;
    h.app
        .engine()
        .set_protected_setting(
            rc_engine::settings::RCLONE_COMMAND_KEY,
            &serde_json::json!(binary),
        )
        .await
        .unwrap();
    h.press("ArrowDown").await;
    let effects = h.app.run_internal_row("cm_rclonesync");
    let [Effect::Rclone(prepare)] = effects.as_slice() else {
        panic!("review")
    };
    h.send(Message::FileOps(
        prepare.clone().run(h.app.engine().clone()).await,
    ))
    .await;
    assert!(h.app.file_ops.dialog.is_some());
    assert!(h.app.engine().ops().jobs().is_empty());
    let effects = h.app.on_file_ops(FileOpsMsg::Start { background: false });
    let [Effect::Rclone(submit)] = effects.as_slice() else {
        panic!("tracked operation")
    };
    let FileOpsMsg::Submitted(submitted) = submit.clone().run(h.app.engine().clone()).await else {
        panic!("expected the reviewed operation")
    };
    assert_eq!(h.app.engine().ops().entries()[0].list, rc_engine::AT_ONCE);
    let id = submitted.result.as_ref().unwrap()[0].id;
    let rc_engine::JobKind::RcloneSync { spec } = &submitted.result.as_ref().unwrap()[0].kind
    else {
        panic!("rclone job")
    };
    assert_eq!(spec.sources.len(), 1);
    assert_eq!(spec.sources[0].path.file_name().unwrap(), "a.txt");
    assert_eq!(spec.target.path.file_name().unwrap(), "target");
    h.send(Message::FileOps(FileOpsMsg::Submitted(submitted)))
        .await;
    assert!(h.app.file_ops.jobs.foreground().is_some());
    tokio::time::timeout(std::time::Duration::from_secs(5), async {
        while !h
            .app
            .engine()
            .ops()
            .job(id)
            .unwrap()
            .progress
            .rclone
            .as_ref()
            .is_some_and(|status| status.transfers == 2)
        {
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }
    })
    .await
    .unwrap();
    h.settle().await;
    let shown = &h.app.file_ops.jobs.foreground().unwrap().snapshot.progress;
    let status = shown.rclone.as_ref().unwrap();
    assert_eq!(status.entry_name, "a.txt");
    assert_eq!((status.transfers, status.total_transfers), (2, 7));
    assert_eq!(
        shown.current.as_ref().unwrap().path.to_str(),
        Some("child.txt")
    );

    // The ongoing rclone window must not block a new Copy/Move form in the main panel.
    let main = iced::window::Id::unique();
    h.app.dialog_windows = crate::app::dialog_windows::DialogWindows::new(main, Vec::new());
    h.app.dialog_windows.own = true;
    h.app.dialog_windows.focus(main, true);
    h.press("ArrowDown").await;
    for key in ["F5", "F6"] {
        h.press(key).await;
        assert!(h.app.file_ops.dialog.is_some(), "{key} while rclone runs");
        assert!(h.app.file_ops.jobs.get(id).unwrap().foreground);
        h.send(Message::FileOps(FileOpsMsg::Close)).await;
    }

    h.send(Message::FileOps(FileOpsMsg::Background(id))).await;
    assert!(h.app.file_ops.jobs.foreground().is_none());
    assert!(!h.app.engine().ops().job(id).unwrap().state.is_finished());
    h.send(Message::FileOps(FileOpsMsg::Foreground(id))).await;
    assert!(h.app.file_ops.jobs.foreground().is_some());
    h.send(Message::FileOps(FileOpsMsg::Abort(id))).await;
    let done = tokio::time::timeout(
        std::time::Duration::from_secs(10),
        h.app.engine().ops().wait(id),
    )
    .await
    .unwrap()
    .unwrap();
    assert_eq!(done.state, rc_engine::JobState::Cancelled);
    h.settle().await;
    assert!(h.app.file_ops.jobs.foreground().is_none());
    assert_eq!(
        fs::read(root.path().join("source/a.txt")).unwrap(),
        b"source"
    );
}
