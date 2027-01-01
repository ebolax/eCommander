use super::*;
use crate::app::{
    Message,
    file_ops::FileOpsMsg,
    harness::{Harness, tree},
    palette::{PaletteMsg, menu_bar::MenuBarMsg},
};
use rc_engine::Command;
use rc_vfs::BackendId;

#[tokio::test]
async fn same_folder_copy_and_move_warn_from_keys_menu_and_engine_handoff() {
    let root = tree(&[("file.txt", "original")]);
    for panel in PanelId::BOTH {
        for (key, row, kind) in [
            ("F5", "copy", FileDialog::Copy),
            ("F6", "move", FileDialog::Move),
        ] {
            for route in 0..3 {
                let mut h = Harness::open(root.path(), root.path()).await;
                if panel == PanelId::Right {
                    h.press("Tab").await;
                }
                h.press("ArrowDown").await;
                match route {
                    0 => h.press(key).await,
                    1 => {
                        h.send(Message::Palette(PaletteMsg::MenuBar(MenuBarMsg::Chosen(
                            row.into(),
                        ))))
                        .await
                    }
                    _ => {
                        h.app
                            .engine()
                            .dispatch(Command::FileDialog {
                                panel: Some(panel),
                                dialog: kind,
                            })
                            .await
                            .unwrap();
                        h.settle().await;
                    }
                }
                assert!(h.app.file_ops.dialog.is_none());
                assert_eq!(h.app.info.as_deref(), Some(t!("ops.same_panel_folder")));
                assert!(h.app.engine().ops().jobs().is_empty());
                assert_eq!(
                    std::fs::read_to_string(root.path().join("file.txt")).unwrap(),
                    "original"
                );
            }
        }
    }
}

#[tokio::test]
async fn different_folders_open_copy_and_move_but_converged_panels_cannot_submit() {
    let left = tree(&[("file.txt", "original")]);
    let right = tree(&[]);
    for key in ["F5", "F6"] {
        for background in [false, true] {
            let mut h = Harness::open(left.path(), right.path()).await;
            h.press("ArrowDown").await;
            h.press(key).await;
            assert!(h.app.file_ops.dialog.is_some());
            h.app.pane_mut(PanelId::Right).state.path =
                h.app.pane(PanelId::Left).state.path.clone();
            h.send(Message::FileOps(FileOpsMsg::Start { background }))
                .await;
            assert!(h.app.file_ops.dialog.is_none());
            assert_eq!(h.app.info.as_deref(), Some(t!("ops.same_panel_folder")));
            assert!(h.app.engine().ops().jobs().is_empty());
            assert!(!right.path().join("file.txt").exists());
            assert!(h.app.queue_window.is_none());
        }
    }
}

#[tokio::test]
async fn copy_and_move_queue_button_and_f2_open_queue_after_submission() {
    for key in ["F5", "F6"] {
        for via_button in [false, true] {
            let left = tree(&[("file.txt", "original")]);
            let right = tree(&[]);
            let mut h = Harness::open(left.path(), right.path()).await;
            h.app.dialog_windows.own = false;
            h.press("ArrowDown").await;
            h.press(key).await;
            assert!(h.app.file_ops.dialog.is_some());
            assert!(h.app.queue_window.is_none());
            if via_button {
                h.send(Message::FileOps(FileOpsMsg::Start { background: true }))
                    .await;
            } else {
                h.press("F2").await;
            }
            assert!(h.app.file_ops.dialog.is_none());
            assert!(h.app.queue_window.is_some(), "{key}, button: {via_button}");
            assert!(h.app.file_ops.jobs.foreground().is_none());
            assert!(!h.app.engine().ops().jobs().is_empty());
        }
    }
}

#[tokio::test]
async fn folder_identity_includes_the_backend_and_in_place_actions_remain_available() {
    let root = tree(&[("file.txt", "original")]);
    let mut h = Harness::open(root.path(), root.path()).await;
    h.app.pane_mut(PanelId::Left).state.path.backend = BackendId::Sftp { connection_id: 1 };
    h.app.pane_mut(PanelId::Right).state.path.backend = BackendId::Sftp { connection_id: 2 };
    assert!(
        !h.app
            .refuse_same_panel_transfer(PanelId::Left, FileDialog::Copy)
    );
    h.app.pane_mut(PanelId::Right).state.path.backend = BackendId::Sftp { connection_id: 1 };
    assert!(
        h.app
            .refuse_same_panel_transfer(PanelId::Left, FileDialog::Move)
    );
    let mut h = Harness::open(root.path(), root.path()).await;
    h.press("ArrowDown").await;
    h.press("Shift+F5").await;
    assert_eq!(
        h.app.file_ops.dialog.as_ref().unwrap().kind,
        FileDialog::CopyHere
    );
    h.send(Message::FileOps(FileOpsMsg::Close)).await;
    h.press("Shift+F6").await;
    assert!(h.app.file_ops.rename.is_some());
}

fn fixture(name: &str) -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../rc-vfs/tests/fixtures/archives")
        .join(name)
}

async fn in_archive(name: &str, source: &std::path::Path, target: &std::path::Path) -> Harness {
    let path = fixture(name);
    if name.starts_with("multipart/") {
        for part in std::fs::read_dir(path.parent().unwrap()).unwrap() {
            let part = part.unwrap();
            std::fs::copy(part.path(), source.join(part.file_name())).unwrap();
        }
    } else {
        std::fs::copy(&path, source.join(path.file_name().unwrap())).unwrap();
    }
    let mut h = Harness::open_with_db(source, target).await;
    h.app.dialog_windows.own = false;
    h.press("ArrowDown").await;
    h.press("Ctrl+PageDown").await;
    assert!(
        matches!(
            h.app.pane(PanelId::Left).state.path.backend,
            BackendId::Archive { .. }
        ),
        "{name}"
    );
    h
}

#[tokio::test]
async fn f5_copies_archive_files_and_folders_to_the_other_panel_but_f6_is_refused() {
    for (name, file, nested, data) in [
        (
            "tree.zip",
            "hello.txt",
            "docs/readme.md",
            "# Readme\n\nInside an archive.\n",
        ),
        (
            "tree.7z",
            "hello.txt",
            "docs/readme.md",
            "# Readme\n\nInside an archive.\n",
        ),
        (
            "stored-rar4.rar",
            "empty.txt",
            "docs/hello.txt",
            "hello rar4\n",
        ),
        (
            "solid-rar5.rar",
            "empty.txt",
            "docs/hello.txt",
            "hello rar5\n",
        ),
    ] {
        let source = tree(&[]);
        let target = tree(&[]);
        let mut h = in_archive(name, source.path(), target.path()).await;
        let engine = h.app.engine().clone();
        engine
            .dispatch(Command::ToggleSelection {
                panel: None,
                names: vec!["docs".into(), file.into()],
            })
            .await
            .unwrap();
        h.settle().await;
        h.press("F6").await;
        assert!(h.app.file_ops.dialog.is_none() && h.app.archive.is_none());
        assert!(engine.ops().jobs().is_empty());
        h.press("F5").await;
        assert_eq!(
            h.app.file_ops.dialog.as_ref().expect("copy form").kind,
            FileDialog::Copy
        );
        h.press(if name == "tree.7z" { "F2" } else { "Enter" })
            .await;
        let jobs = engine.ops().jobs();
        assert!(
            !jobs.is_empty(),
            "{name}: {:?}",
            h.app.pane(PanelId::Left).error
        );
        for job in jobs {
            let done =
                tokio::time::timeout(std::time::Duration::from_secs(5), engine.ops().wait(job.id))
                    .await
                    .unwrap()
                    .unwrap();
            assert!(done.failures.is_empty(), "{name}: {:?}", done.failures);
        }
        assert_eq!(
            std::fs::read_to_string(target.path().join(nested)).unwrap(),
            data
        );
        assert_eq!(
            std::fs::read_to_string(target.path().join(file)).unwrap(),
            if file == "hello.txt" {
                "hello archive\n"
            } else {
                ""
            }
        );
        assert_eq!(
            std::fs::read(source.path().join(name)).unwrap(),
            std::fs::read(fixture(name)).unwrap()
        );
    }
}

#[tokio::test]
async fn f5_refuses_encrypted_and_multipart_archives_without_creating_a_job() {
    for name in [
        "encrypted-aes.zip",
        "encrypted.7z",
        "encrypted-rar5.rar",
        "multipart/zip/data.zip",
        "multipart/7z/data.7z.001",
        "multipart/rar5/data.part1.rar",
    ] {
        let source = tree(&[]);
        let target = tree(&[]);
        let mut h = in_archive(name, source.path(), target.path()).await;
        h.press("ArrowDown").await;
        h.press("F5").await;
        assert!(
            h.app.file_ops.dialog.is_none() && h.app.archive.is_none(),
            "{name}"
        );
        assert_eq!(
            h.app.pane(PanelId::Left).error.as_deref(),
            Some(crate::i18n::error_text("archive_copy_restricted").as_str()),
            "{name}"
        );
        assert!(h.app.engine().ops().jobs().is_empty());
        assert!(std::fs::read_dir(target.path()).unwrap().next().is_none());
    }
}

#[tokio::test]
async fn copy_selection_is_one_job_unless_per_item_is_enabled() {
    for split in [false, true] {
        let source = tree(&[("folder/nested", "inside"), ("file", "outside")]);
        let target = tree(&[]);
        let mut h = Harness::open_with_db(source.path(), target.path()).await;
        let engine = h.app.engine().clone();
        if split {
            engine
                .dispatch(Command::SetSetting {
                    key: rc_engine::settings::ONE_JOB_PER_ITEM_KEY.into(),
                    value: serde_json::json!(true),
                })
                .await
                .unwrap();
        }
        engine
            .dispatch(Command::ToggleSelection {
                panel: None,
                names: vec!["folder".into(), "file".into()],
            })
            .await
            .unwrap();
        h.settle().await;
        h.press("F5").await;
        h.press("Enter").await;
        let jobs = engine.ops().jobs();
        assert_eq!(jobs.len(), if split { 2 } else { 1 });
        if split {
            assert!(jobs[0].batch.is_some());
            assert_eq!(jobs[0].batch, jobs[1].batch);
        }
        for job in jobs {
            let done =
                tokio::time::timeout(std::time::Duration::from_secs(5), engine.ops().wait(job.id))
                    .await
                    .unwrap()
                    .unwrap();
            assert_eq!(done.state, rc_engine::JobState::Completed);
        }
        for (name, data) in [("folder/nested", "inside"), ("file", "outside")] {
            assert_eq!(
                std::fs::read_to_string(target.path().join(name)).unwrap(),
                data
            );
        }
    }
}
