use super::QuitMsg;
use crate::app::harness::{Harness, tree};
use rc_engine::{JobKind, JobState, VfsPath};
use rc_ops::JobSpec;

#[tokio::test]
async fn f10_uses_shortcut_overrides_and_ignores_the_removed_preference() {
    let root = tree(&[("file.txt", "data")]);
    let db = rc_db::Db::open_in_memory().await.unwrap();
    db.set("keys.f10", &"off").await.unwrap();
    let mut h = Harness::open_on_db(root.path(), root.path(), db).await;
    assert!(rc_engine::settings::setting("keys.f10").is_none());

    h.app.panes[0].state.view = rc_engine::PanelView::Terminal;
    h.press("F10").await;
    assert!(!h.app.quit.leaving);
    h.app.panes[0].state.view = rc_engine::PanelView::Files;

    let key = "F10".parse().unwrap();
    h.app.keymap.unassign(&key).unwrap();
    h.press("F10").await;
    assert!(!h.app.quit.leaving);

    h.app.keymap.assign(key, "app.quit").unwrap();
    h.press("F10").await;
    assert!(h.app.quit.leaving);
}

#[tokio::test]
async fn f10_does_not_act_as_escape_in_settings() {
    use crate::app::{Message, settings::SettingsMessage};

    let root = tree(&[]);
    let mut h = Harness::open(root.path(), root.path()).await;
    h.send(Message::Settings(SettingsMessage::Open)).await;
    assert!(h.app.settings.is_some());
    h.press("F10").await;
    assert!(h.app.settings.is_some());
    assert!(!h.app.quit.leaving);
}

#[tokio::test]
async fn local_copy_always_prompts_and_only_confirm_pauses_it() {
    let left = tree(&[("source", "data")]);
    let right = tree(&[]);
    let db = rc_db::Db::open_in_memory().await.unwrap();
    db.set("app.confirm_quit_with_transfers", &false)
        .await
        .unwrap();
    let mut h = Harness::open_on_db(left.path(), right.path(), db).await;
    let engine = h.app.engine().clone();
    let queue = engine.ops();
    queue.pause_list(rc_ops::DEFAULT_LIST).unwrap();
    let job = queue
        .submit(JobSpec {
            kind: JobKind::Copy {
                sources: vec![VfsPath::local(left.path().join("source"))],
                target: VfsPath::local(right.path()),
            },
            options: Default::default(),
        })
        .unwrap();
    let main = iced::window::Id::unique();
    h.app.dialog_windows = crate::app::dialog_windows::DialogWindows::new(main, vec![]);
    use crate::app::palette::{PaletteMsg, menu_bar::MenuBarMsg};
    h.send(crate::app::Message::Palette(PaletteMsg::MenuBar(
        MenuBarMsg::Chosen(crate::platform::menu_bar::APP_QUIT.into()),
    )))
    .await;
    h.settle().await;
    assert_eq!(h.app.quit.asking, Some(1));
    assert!(h.app.quit.local_transfer);
    let _ = h.app.on_quit(QuitMsg::Cancel);
    assert!(!h.app.quit.leaving);
    assert_eq!(queue.job(job.id).unwrap().state, JobState::Queued);
    h.send(crate::app::Message::CloseRequested(main)).await;
    h.settle().await;
    let _ = h.app.on_quit(QuitMsg::Confirm);
    assert!(h.app.quit.leaving);
    assert_eq!(queue.job(job.id).unwrap().state, JobState::Paused);
    queue.cancel(job.id).unwrap();
    queue.wait(job.id).await.unwrap();
}

#[tokio::test]
async fn interrupted_local_move_is_consumed_once_without_touching_either_file() {
    let left = tree(&[("source", "left")]);
    let right = tree(&[("source", "kept")]);
    let db = rc_db::Db::open_in_memory().await.unwrap();
    let spec = JobSpec {
        kind: JobKind::Move {
            sources: vec![VfsPath::local(left.path().join("source"))],
            target: VfsPath::local(right.path()),
        },
        options: Default::default(),
    };
    db.save_transfer(&serde_json::to_string(&spec).unwrap())
        .await
        .unwrap();
    let h = Harness::open_on_db(left.path(), right.path(), db.clone()).await;
    let engine = h.app.engine();
    let jobs = engine.restore_transfers().await.unwrap();
    assert_eq!(jobs.len(), 1);
    assert_eq!(jobs[0].state, JobState::Cancelled);
    assert!(!jobs[0].resumable);
    assert_eq!(engine.ops().entries()[0].job.state, JobState::Cancelled);
    assert!(db.transfers().await.unwrap().is_empty());
    assert_eq!(std::fs::read(left.path().join("source")).unwrap(), b"left");
    assert_eq!(std::fs::read(right.path().join("source")).unwrap(), b"kept");
}
