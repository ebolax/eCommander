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
