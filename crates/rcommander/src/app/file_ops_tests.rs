use super::*;
use crate::app::{
    dialog_windows::{DialogWindow, DialogWindows},
    harness::{Harness, tree},
    window_state::Geometry,
};
use rc_engine::{JobChange, JobKind, JobSnapshot, JobState, VfsPath};

fn snapshot(id: JobId, batch: Option<u64>) -> JobSnapshot {
    JobSnapshot {
        id,
        batch,
        kind: JobKind::Copy {
            sources: vec![VfsPath::local(format!("/source/file{id}"))],
            target: VfsPath::local("/target"),
        },
        options: Default::default(),
        state: JobState::Running,
        progress: Default::default(),
        question: None,
        skipped: 0,
        failures: Vec::new(),
        report: None,
        resumable: false,
    }
}

pub(super) async fn active_copies() -> (tempfile::TempDir, Harness, iced::window::Id) {
    let root = tree(&[("source/file", "payload"), ("target/", "")]);
    let mut h = Harness::open(&root.path().join("source"), &root.path().join("target")).await;
    let main = iced::window::Id::unique();
    h.app.dialog_windows = DialogWindows::new(main, Vec::new());
    h.app.dialog_windows.own = true;
    h.app.dialog_windows.focus(main, true);
    for id in [1001, 1002] {
        h.app
            .file_ops
            .jobs
            .adopt(snapshot(id, None), PanelId::Left, FollowUp::Refresh, true);
        h.app.file_ops.jobs.set_foreground(id, true);
    }
    (root, h, main)
}

#[tokio::test]
async fn main_panel_opens_new_copy_and_move_without_hiding_active_windows() {
    let (_root, mut h, _main) = active_copies().await;
    h.press("ArrowDown").await;
    for key in ["F5", "F6"] {
        h.press(key).await;
        assert!(h.app.file_ops.dialog.is_some(), "{key}");
        let wanted = h.app.wanted_windows();
        for id in [1001, 1002] {
            assert!(wanted.contains(&DialogWindow::Progress(id)));
        }
        assert_eq!(h.app.file_ops.jobs.foreground_jobs().count(), 2);
        h.send(Message::FileOps(FileOpsMsg::Close)).await;
    }
    assert!(!h.app.main_locked());
    assert!(!h.app.file_ops_blocks_panel());
    assert!(h.app.file_ops_intercept(&Message::Press).is_none());
}

#[tokio::test]
async fn each_progress_window_routes_keys_controls_and_close_to_its_own_operation() {
    let (_root, mut h, main) = active_copies().await;
    let mut windows = Vec::new();
    for job in [1001, 1002] {
        let kind = DialogWindow::Progress(job);
        let id = iced::window::Id::unique();
        let geometry = h.app.dialog_windows.geometry(
            kind,
            Geometry {
                position: Some((0.0, 0.0)),
                ..Geometry::default()
            },
        );
        h.app.dialog_windows.opened(kind, id, geometry);
        windows.push((id, geometry));
        h.app.dialog_windows.focus(id, true);
        assert_eq!(h.app.progress_job_with_keys(), Some(job));
        assert_eq!(
            h.app.file_ops_title(kind),
            crate::i18n::t!("ops.title.copy")
        );
        for command in [FileOpsMsg::Pause(job), FileOpsMsg::Abort(job)] {
            let effects = h.app.on_file_ops(command);
            let [Effect::Dispatch(_, commands)] = effects.as_slice() else {
                panic!("job control");
            };
            assert_eq!(commands.len(), 1);
            assert!(
                matches!(&commands[0], Command::OpsPause { job: target } | Command::OpsCancel { job: target } if *target == job)
            );
        }
    }
    assert_ne!(windows[0].1.position, windows[1].1.position);
    assert_ne!(
        DialogWindow::Progress(1001).focus_id(),
        DialogWindow::Progress(1002).focus_id()
    );
    assert!(!h.app.file_ops.collapsed);
    h.send(Message::FileOps(FileOpsMsg::Expand(false))).await;
    assert!(h.app.file_ops.collapsed);
    h.press("F2").await;
    assert!(!h.app.file_ops.collapsed);
    assert!(h.app.file_ops.jobs.get(1001).unwrap().foreground);
    assert!(!h.app.file_ops.jobs.get(1002).unwrap().foreground);
    h.app.foreground_job(1002);
    h.app.dialog_windows.focus(windows[0].0, true);
    h.app.close_requested(windows[0].0);
    assert!(!h.app.file_ops.jobs.get(1001).unwrap().foreground);
    assert!(h.app.file_ops.jobs.get(1002).unwrap().foreground);
    h.app.dialog_windows.focus(main, true);
    assert!(h.app.progress_job_with_keys().is_none());
}

#[tokio::test]
async fn batch_keeps_its_window_identity_and_other_operations_when_advancing() {
    let (_root, mut h, _main) = active_copies().await;
    let jobs = &mut h.app.file_ops.jobs;
    jobs.adopt(
        snapshot(2001, Some(10)),
        PanelId::Left,
        FollowUp::Refresh,
        true,
    );
    jobs.adopt(
        snapshot(2002, Some(10)),
        PanelId::Left,
        FollowUp::Refresh,
        false,
    );
    jobs.apply(
        2001,
        JobChange::Finished {
            state: JobState::Completed,
        },
    );
    assert_eq!(jobs.progress_job(2001).unwrap().id(), 2002);
    assert_eq!(jobs.foreground_jobs().count(), 3);
    jobs.set_foreground(2002, true);
    assert_eq!(jobs.progress_job(2001).unwrap().id(), 2002);
    jobs.apply(
        1001,
        JobChange::Finished {
            state: JobState::Completed,
        },
    );
    assert!(jobs.progress_job(1001).is_none());
    assert!(jobs.progress_job(1002).is_some());
    jobs.set_foreground(2002, false);
    jobs.apply(
        2002,
        JobChange::Finished {
            state: JobState::Completed,
        },
    );
    assert_eq!(jobs.foreground_jobs().count(), 1);
}

#[tokio::test]
async fn completed_local_move_refreshes_while_another_copy_keeps_running() {
    let (root, mut h, _) = active_copies().await;
    h.app.file_ops.jobs.get_mut(1002).unwrap().snapshot.kind = JobKind::Move {
        sources: vec![VfsPath::local(root.path().join("source/file"))],
        target: VfsPath::local(root.path().join("target")),
    };
    // The small move has landed; the other operation is still running on the same backend.
    std::fs::write(root.path().join("target/moved.bin"), b"completed move").unwrap();
    h.send(Message::Engine(rc_engine::EngineEvent::Job {
        job: 1002,
        change: JobChange::Finished {
            state: JobState::Completed,
        },
    }))
    .await;
    assert_eq!(
        h.app.file_ops.jobs.get(1001).unwrap().snapshot.state,
        JobState::Running
    );
    assert!(
        h.app
            .engine
            .panel(PanelId::Right)
            .entries
            .iter()
            .any(|entry| entry.name == "moved.bin")
    );
    // A later explicit refresh must also run while that copy remains active.
    std::fs::write(root.path().join("target/later.bin"), b"new entry").unwrap();
    h.press("Tab").await;
    h.press("Ctrl+R").await;
    assert!(
        h.app
            .engine
            .panel(PanelId::Right)
            .entries
            .iter()
            .any(|entry| entry.name == "later.bin")
    );
    assert_eq!(
        h.app.file_ops.jobs.get(1001).unwrap().snapshot.state,
        JobState::Running
    );
}

#[tokio::test]
async fn destination_wait_does_not_lock_the_main_window_or_open_a_question() {
    let (_root, mut h, _main) = active_copies().await;
    let progress = rc_engine::Progress {
        waiting_for_target: Some(VfsPath::local("/target/file")),
        ..Default::default()
    };
    h.send(Message::Engine(rc_engine::EngineEvent::Job {
        job: 1002,
        change: JobChange::Progress { progress },
    }))
    .await;
    let job = &h.app.file_ops.jobs.get(1002).unwrap().snapshot;
    assert!(job.progress.waiting_for_target.is_some());
    assert!(job.question.is_none());
    assert!(!h.app.main_locked());
    h.press("ArrowDown").await;
    h.press("F5").await;
    assert!(h.app.file_ops.dialog.is_some());
}

#[tokio::test]
async fn escape_confirmation_is_optional_and_scoped_to_the_focused_copy() {
    let (_root, mut h, _) = active_copies().await;
    let window = iced::window::Id::unique();
    let kind = DialogWindow::Progress(1002);
    let app = &mut h.app;
    app.dialog_windows.opened(kind, window, Geometry::default());
    app.dialog_windows.focus(window, true);
    let escape = || Message::Key("Escape".parse().unwrap());
    app.apply(escape());
    assert!(app.file_ops.jobs.progress_job(1002).is_none());
    app.foreground_job(1002);
    app.on_file_ops(FileOpsMsg::Settings(strip::Stored {
        escape_cancel_copy: true,
        ..Default::default()
    }));
    let asking = |app: &App, id| {
        app.file_ops
            .jobs
            .progress_job(id)
            .unwrap()
            .confirming_cancel
    };
    assert!(app.apply(escape()).is_empty());
    assert!(asking(app, 1002));
    assert!(!asking(app, 1001));
    assert!(
        app.file_ops_body(kind, crate::theme::tokens(false))
            .is_some()
    );
    assert!(app.apply(escape()).is_empty());
    assert!(!asking(app, 1002));
    app.apply(escape());
    assert!(
        app.on_file_ops(FileOpsMsg::AnswerCancelCopy {
            progress: 1002,
            cancel: false
        })
        .is_empty()
    );
    assert!(!asking(app, 1002));
    app.apply(escape());
    app.apply(Message::Key("F2".parse().unwrap()));
    assert!(app.file_ops.jobs.progress_job(1002).is_none());
    app.foreground_job(1002);
    assert!(!asking(app, 1002));
    app.close_requested(window);
    assert!(app.file_ops.jobs.progress_job(1002).is_none());
    assert!(!asking(app, 1001));
}

#[tokio::test]
async fn confirmed_escape_follows_the_copy_batch_and_ignores_stale_answers() {
    let (_root, mut h, _) = active_copies().await;
    let app = &mut h.app;
    app.file_ops.escape_cancel_copy = true;
    let jobs = &mut app.file_ops.jobs;
    jobs.get_mut(1001).unwrap().snapshot.batch = Some(7);
    for id in [1003, 1004] {
        jobs.adopt(
            snapshot(id, Some(7)),
            PanelId::Left,
            FollowUp::Refresh,
            false,
        );
    }
    let confirm = || FileOpsMsg::AnswerCancelCopy {
        progress: 1001,
        cancel: true,
    };
    assert!(app.on_file_ops(confirm()).is_empty());
    assert!(app.on_file_ops(FileOpsMsg::EscapeProgress(1001)).is_empty());
    app.file_ops.jobs.apply(
        1001,
        JobChange::Finished {
            state: JobState::Completed,
        },
    );
    let effects = app.on_file_ops(confirm());
    let [Effect::Dispatch(_, commands)] = effects.as_slice() else {
        panic!("expected cancellation")
    };
    assert!(matches!(
        commands.as_slice(),
        [
            Command::OpsCancel { job: 1003 },
            Command::OpsCancel { job: 1004 }
        ]
    ));
    assert!(app.on_file_ops(confirm()).is_empty());
    app.file_ops.jobs.get_mut(1002).unwrap().snapshot.kind = JobKind::Move {
        sources: vec![VfsPath::local("/source/file")],
        target: VfsPath::local("/target"),
    };
    app.on_file_ops(FileOpsMsg::EscapeProgress(1002));
    assert!(app.file_ops.jobs.progress_job(1002).is_none());
}
