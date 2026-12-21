use super::*;
use crate::app::{
    Effect, Message,
    dialog_windows::{DialogWindowMsg, questions::Question},
    harness::Harness,
    window_state::Geometry,
};

fn up(kind: DialogWindow) -> Up {
    Up {
        kind,
        id: window::Id::unique(),
    }
}

#[test]
fn job_questions_block_every_background_window_regardless_of_opening_order() {
    let main = window::Id::unique();
    for kind in [DialogWindow::Conflict, DialogWindow::JobError] {
        let question = up(kind);
        let progress = up(DialogWindow::Progress(1));
        let search = up(DialogWindow::Search);
        assert!(kind.modal());
        for windows in [[question, progress, search], [search, progress, question]] {
            assert_eq!(top(&windows), Some(question.id));
            for id in [main, progress.id, search.id] {
                assert_eq!(under(&windows, None, Some(main), id), Some(question.id));
            }
            assert_eq!(under(&windows, None, Some(main), question.id), None);
        }
    }
}

#[test]
fn small_questions_keep_priority_over_the_job_question() {
    let conflict = up(DialogWindow::Conflict);
    let password = up(DialogWindow::Question(Question::ArchivePassword));
    assert_eq!(top(&[password, conflict]), Some(password.id));
}

#[tokio::test]
async fn background_question_returns_to_queue_instead_of_its_main_window_opener() {
    use crate::app::{dialog_windows::DialogWindows, queue_window::QueueWindow};
    let (_root, mut harness, question, _progress) = asking().await;
    let main = window::Id::unique();
    let queue = up(DialogWindow::Queue);
    harness.app.dialog_windows = DialogWindows::new(main, Vec::new());
    harness.app.dialog_windows.own = true;
    harness.app.dialog_windows.queue_own = true;
    harness.app.queue_window = Some(QueueWindow::default());
    harness.app.file_ops.jobs.set_foreground(1, false);
    // A queued question must return to Queue even while an independent operation has a window.
    let mut other = harness.app.file_ops.jobs.get(1).unwrap().snapshot.clone();
    other.id = 2;
    other.question = None;
    other.state = rc_engine::JobState::Running;
    harness.app.file_ops.jobs.adopt(
        other,
        rc_engine::PanelId::Left,
        crate::app::file_ops::FollowUp::Refresh,
        true,
    );
    harness.app.dialog_windows.new_question(Some(1));
    let wanted = harness.app.wanted_windows();
    assert!(wanted.contains(&DialogWindow::Progress(2)));
    assert!(!wanted.contains(&DialogWindow::Progress(1)));
    harness
        .app
        .dialog_windows
        .opened(queue.kind, queue.id, Geometry::default());
    // F2 submission may raise the question before Queue receives its native focus event.
    harness.app.dialog_windows.focus(main, true);
    harness
        .app
        .dialog_windows
        .opened(question.kind, question.id, Geometry::default());
    harness.app.dialog_windows.focus(question.id, true);
    harness
        .app
        .file_ops
        .jobs
        .get_mut(1)
        .expect("job")
        .snapshot
        .question = None;
    assert_eq!(
        harness.app.dialog_windows.front_after(question.id),
        Some(main)
    );
    assert_eq!(
        harness.app.closing_dialog_front(question.id),
        Some(queue.id)
    );
    // The final answer may finish the job and auto-close Queue in this same update.
    harness.app.queue_window = None;
    assert_eq!(harness.app.closing_dialog_front(question.id), Some(main));
    // Do not steal focus from another app while its question is being resolved.
    harness.app.queue_window = Some(QueueWindow::default());
    harness.app.dialog_windows.focus(question.id, false);
    assert_eq!(harness.app.closing_dialog_front(question.id), None);
}

async fn asking() -> (tempfile::TempDir, Harness, Up, Up) {
    use crate::app::file_ops::FollowUp;
    use rc_engine::{EntryInfo, JobKind, JobSnapshot, JobState, PanelId, VfsPath};
    let (root, mut harness) = Harness::temp().await;
    let question = up(DialogWindow::Conflict);
    let progress = up(DialogWindow::Progress(1));
    harness.app.dialog_windows.own = true;
    harness
        .app
        .dialog_windows
        .opened(question.kind, question.id, Geometry::default());
    harness
        .app
        .dialog_windows
        .opened(progress.kind, progress.id, Geometry::default());
    let source = VfsPath::local("/source/file.txt");
    let target = VfsPath::local("/target/file.txt");
    let info = |path| EntryInfo {
        path,
        is_dir: false,
        size: 1,
        modified_unix: None,
    };
    harness.app.file_ops.jobs.adopt(
        JobSnapshot {
            id: 1,
            kind: JobKind::Copy {
                sources: vec![source.clone()],
                target: target.clone(),
            },
            options: Default::default(),
            state: JobState::Waiting,
            progress: Default::default(),
            question: Some(rc_engine::Question::Conflict {
                source: info(source),
                target: info(target),
                resumable: false,
            }),
            skipped: 0,
            failures: Vec::new(),
            report: None,
            resumable: false,
            batch: None,
        },
        PanelId::Left,
        FollowUp::Refresh,
        true,
    );
    (root, harness, question, progress)
}

#[tokio::test]
async fn copying_window_routes_tab_and_background_keys_to_file_operations() {
    let (_root, mut harness, _question, progress) = asking().await;
    let job = harness.app.file_ops.jobs.get_mut(1).expect("tracked job");
    job.snapshot.question = None;
    job.snapshot.state = rc_engine::JobState::Running;
    harness.app.dialog_windows.focus(progress.id, true);
    for (key, expected) in [("Tab", false), ("Shift+Tab", true)] {
        assert!(matches!(
            harness.app.apply(Message::Key(key.parse().expect("Tab chord"))).as_slice(),
            [Effect::WalkFields { back, .. }] if *back == expected
        ));
    }
    harness
        .app
        .apply(Message::Key("F2".parse().expect("F2 chord")));
    assert!(harness.app.file_ops.jobs.foreground().is_none());
    assert!(harness.app.queue_window.is_none());
}

#[tokio::test]
async fn progress_background_does_not_open_or_raise_queue_for_copy_move_delete() {
    use crate::app::file_ops::FileOpsMsg;
    use rc_engine::{JobKind, JobState, VfsPath};
    let (_root, mut harness, _question, progress) = asking().await;
    harness.app.dialog_windows.focus(progress.id, true);
    let sources = vec![VfsPath::local("/source/file.txt")];
    let target = VfsPath::local("/target/file.txt");
    for kind in [
        JobKind::Copy {
            sources: sources.clone(),
            target: target.clone(),
        },
        JobKind::Move {
            sources: sources.clone(),
            target,
        },
        JobKind::Delete {
            sources,
            mode: Default::default(),
        },
    ] {
        for key in [None, Some("F2"), Some("Escape")] {
            let job = harness.app.file_ops.jobs.get_mut(1).expect("tracked job");
            job.snapshot.question = None;
            job.snapshot.state = JobState::Running;
            job.snapshot.kind = kind.clone();
            job.foreground = true;
            harness.app.queue_window = None;
            let message = key.map_or(Message::FileOps(FileOpsMsg::Background(1)), |key| {
                Message::Key(key.parse().expect("background key"))
            });
            harness.app.apply(message);
            assert!(harness.app.queue_window.is_none());
            assert!(harness.app.file_ops.jobs.foreground().is_none());
        }
    }
    let queue = up(DialogWindow::Queue);
    harness
        .app
        .dialog_windows
        .opened(queue.kind, queue.id, Geometry::default());
    harness.app.queue_window = Some(crate::app::queue_window::QueueWindow::default());
    harness.app.file_ops.jobs.set_foreground(1, true);
    let effects = harness
        .app
        .apply(Message::FileOps(FileOpsMsg::Background(1)));
    assert!(effects.is_empty());
    assert!(harness.app.queue_window.is_some());
    assert!(harness.app.file_ops.jobs.foreground().is_none());
    assert_eq!(
        harness.app.dialog_windows.id_of(DialogWindow::Queue),
        Some(queue.id)
    );
    // A late click for a job no longer tracked must not reopen a dismissed queue.
    harness.app.queue_window = None;
    harness
        .app
        .apply(Message::FileOps(FileOpsMsg::Background(999)));
    assert!(harness.app.queue_window.is_none());
}

#[tokio::test]
async fn waiting_question_blocks_background_keys_clicks_drops_and_close_requests() {
    let (_root, mut harness, question, progress) = asking().await;
    let search = up(DialogWindow::Search);
    harness
        .app
        .dialog_windows
        .opened(search.kind, search.id, Geometry::default());
    assert!(harness.app.main_locked());
    assert_eq!(harness.app.front_for_question(), Some(question.id));
    for id in [window::Id::unique(), progress.id, search.id] {
        harness.app.dialog_windows.focus(id, true);
        assert!(harness.app.job_window_blocked(id));
        assert!(harness.app.dialog_open());
        assert!(matches!(
            harness
                .app
                .apply(Message::Key("Tab".parse().unwrap()))
                .as_slice(),
            [Effect::Task(_)]
        ));
        assert!(matches!(
            harness.app.apply(Message::Press).as_slice(),
            [Effect::Task(_)]
        ));
        assert!(matches!(
            harness.app.close_requested(id).as_slice(),
            [Effect::Task(_)]
        ));
    }
    harness.app.dialog_windows.focus(question.id, true);
    assert!(!harness.app.job_window_blocked(question.id));
    assert!(harness.app.job_question_has_keys());
    for arrow in ["ArrowLeft", "ArrowUp", "ArrowRight", "ArrowDown"] {
        let chord = arrow.parse().expect("arrow chord");
        assert!(matches!(
            harness.app.apply(Message::Key(chord)).as_slice(),
            [Effect::Task(_)]
        ));
        assert!(
            harness
                .app
                .apply(Message::KeyCaptured(arrow.parse().expect("arrow chord")))
                .is_empty()
        );
    }
    assert!(matches!(
        harness
            .app
            .apply(Message::Key("Tab".parse().unwrap()))
            .as_slice(),
        [Effect::WalkFields { .. }]
    ));
    assert!(matches!(
        harness
            .app
            .apply(Message::Drag(crate::app::drag::DragMsg::FileDropped(
                "/other.txt".into()
            )))
            .as_slice(),
        [Effect::Task(_)]
    ));
    // Answering/removing the question releases other windows without changing their state.
    harness
        .app
        .file_ops
        .jobs
        .get_mut(1)
        .unwrap()
        .snapshot
        .question = None;
    assert!(harness.app.job_modal_window().is_none());
    assert!(!harness.app.job_window_blocked(progress.id));
}

#[tokio::test]
async fn late_progress_shown_event_refocuses_the_modal_question() {
    let (_root, mut harness, question, progress) = asking().await;
    harness.app.dialog_windows.focus(progress.id, true);
    let shown = |id| DialogWindowMsg::Shown {
        id,
        since: Instant::now(),
    };
    assert!(matches!(
        harness.app.on_dialog_window(shown(progress.id)).as_slice(),
        [Effect::Task(_)]
    ));
    assert!(matches!(
        harness.app.on_dialog_window(shown(question.id)).as_slice(),
        [Effect::Task(_)]
    ));
}

#[tokio::test]
async fn compare_launched_by_question_is_its_only_interactive_child() {
    let (_root, mut harness, question, progress) = asking().await;
    let compare = up(DialogWindow::Compare);
    // Model the engine's response to the question's Compare action without running filesystem IO.
    let _ = harness.app.compare_question(1);
    let _ = harness
        .app
        .apply(Message::Engine(rc_engine::EngineEvent::CompareFiles {
            left: rc_engine::VfsPath::local("/source/file.txt"),
            right: rc_engine::VfsPath::local("/target/file.txt"),
        }));
    harness
        .app
        .dialog_windows
        .opened(compare.kind, compare.id, Geometry::default());
    harness.app.dialog_windows.focus(compare.id, true);
    assert_eq!(harness.app.job_modal_window(), Some(DialogWindow::Compare));
    assert!(!harness.app.job_window_blocked(compare.id));
    assert!(harness.app.job_window_blocked(question.id));
    assert!(harness.app.job_window_blocked(progress.id));
    let _ = harness.app.apply(Message::Key("Escape".parse().unwrap()));
    assert_eq!(harness.app.job_modal_window(), Some(DialogWindow::Conflict));
}

#[tokio::test]
async fn copying_window_is_hidden_during_question_and_restored_for_foreground_job() {
    let (_root, mut harness, question, progress) = asking().await;
    let wanted = harness.app.wanted_windows();
    assert!(wanted.contains(&DialogWindow::Conflict));
    assert!(!wanted.contains(&DialogWindow::Progress(1)));
    let (_, closing) = harness.app.dialog_windows.difference(&wanted);
    assert!(closing.contains(&progress.id));
    assert!(!closing.contains(&question.id));
    assert!(harness.app.file_ops.jobs.foreground().is_some());
    // Answering changes which window is shown, without resetting or backgrounding the job.
    harness
        .app
        .file_ops
        .jobs
        .get_mut(1)
        .unwrap()
        .snapshot
        .question = None;
    let wanted = harness.app.wanted_windows();
    assert!(wanted.contains(&DialogWindow::Progress(1)));
    assert!(!wanted.contains(&DialogWindow::Conflict));
    assert_eq!(harness.app.file_ops.jobs.foreground().unwrap().id(), 1);
    // An operation sent to the background must not acquire a new progress window.
    harness.app.file_ops.jobs.set_foreground(1, false);
    assert!(
        !harness
            .app
            .wanted_windows()
            .contains(&DialogWindow::Progress(1))
    );
}

#[tokio::test]
async fn file_dialog_reopens_with_a_fresh_window_after_close_or_early_cancel() {
    use crate::app::dialog_windows::DialogWindows;

    let (_root, mut harness) = Harness::temp().await;
    let app = &mut harness.app;
    let main = window::Id::unique();
    app.dialog_windows = DialogWindows::new(main, Vec::new());
    app.dialog_windows.own = true;
    for kind in [
        DialogWindow::Transfer,
        DialogWindow::Delete,
        DialogWindow::NewItem,
        DialogWindow::Conflict,
        DialogWindow::JobError,
    ] {
        app.dialog_windows.focus(main, true);
        let _ = app.open_dialog_window(kind);
        let first = app.dialog_windows.id_of(kind).unwrap();
        app.dialog_windows.advance(first, false);
        app.dialog_windows.focus(first, true);
        assert!(app.dialog_windows.modal_open());
        let _ = app.close_dialog_window(first);
        assert!(!app.dialog_windows.modal_open());

        let _ = app.open_dialog_window(kind);
        let second = app.dialog_windows.id_of(kind).unwrap();
        assert_ne!(second, first);
        // A late close request from the previous window must not close this one.
        assert!(app.close_requested(first).is_empty());
        assert_eq!(app.dialog_windows.id_of(kind), Some(second));
        let _ = app.drop_dialog_window(second);

        let _ = app.open_dialog_window(kind);
        let third = app.dialog_windows.id_of(kind).unwrap();
        assert_ne!(third, second);
        let _ = app.drop_dialog_window(third);
        assert!(app.dialog_windows.open_geometries().is_empty());
    }
}
