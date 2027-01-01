use super::*;
use rc_engine::{DEFAULT_LIST, JobKind, JobSnapshot, Progress, VfsPath};

fn entry(id: u64, kind: JobKind, progress: Progress) -> QueueEntry {
    QueueEntry {
        job: JobSnapshot {
            id,
            kind,
            options: Default::default(),
            state: JobState::Running,
            progress,
            question: None,
            skipped: 0,
            failures: Vec::new(),
            report: None,
            resumable: false,
            batch: None,
        },
        lane: None,
        place: None,
        list: DEFAULT_LIST,
        at_once: true,
    }
}

fn copy() -> JobKind {
    JobKind::Copy {
        sources: vec![VfsPath::local("/source/file")],
        target: VfsPath::local("/target/file"),
    }
}

#[test]
fn collapsed_bar_tracks_byte_progress_and_weights_multiple_transfers_by_size() {
    let mut first = entry(
        1,
        copy(),
        Progress {
            files_total: 1,
            bytes_done: 25,
            bytes_total: 100,
            ..Default::default()
        },
    );
    assert_eq!(
        background_progress(&[&first]),
        (0.25, crate::format::percent(0.25))
    );
    first.job.progress.bytes_done = 75;
    assert_eq!(background_progress(&[&first]).0, 0.75);
    let second = entry(
        2,
        copy(),
        Progress {
            files_total: 1,
            bytes_done: 125,
            bytes_total: 300,
            ..Default::default()
        },
    );
    assert_eq!(background_progress(&[&first, &second]).0, 0.5);
}

#[test]
fn delete_without_byte_totals_uses_file_counts_and_unknown_work_is_estimated() {
    let delete = entry(
        1,
        JobKind::Delete {
            sources: vec![VfsPath::local("/source/file")],
            mode: Default::default(),
        },
        Progress {
            files_done: 3,
            files_total: 4,
            ..Default::default()
        },
    );
    assert_eq!(background_progress(&[&delete]).0, 0.75);
    let mut unknown = entry(2, copy(), Progress::default());
    unknown.job.state = JobState::Counting;
    let (share, label) = background_progress(&[&delete, &unknown]);
    assert_eq!(share, 0.375);
    assert!(label.starts_with('~'));
    assert_eq!(background_progress(&[&unknown]).0, 0.0);
}

#[tokio::test]
async fn folder_copy_final_progress_clears_success_including_skipped_overwrites() {
    use crate::app::harness::{Harness, tree};
    use rc_engine::{ConflictChoice, JobChange, JobOptions};
    use rc_ops::JobSpec;

    for conflict in [false, true] {
        let src = tree(&[("folder/nested/a.txt", "new"), ("folder/b.txt", "b")]);
        let dst = if conflict {
            tree(&[("folder/nested/a.txt", "old")])
        } else {
            tree(&[])
        };
        let mut h = Harness::open(src.path(), dst.path()).await;
        let engine = h.app.engine().clone();
        let queue = engine.ops();
        let job = queue
            .submit_into(
                JobSpec {
                    kind: JobKind::Copy {
                        sources: vec![VfsPath::local(src.path().join("folder"))],
                        target: VfsPath::local(dst.path()),
                    },
                    options: JobOptions {
                        on_conflict: Some(ConflictChoice::Skip),
                        ..JobOptions::default()
                    },
                },
                None,
                DEFAULT_LIST,
            )
            .unwrap();
        h.app.open_background_queue();
        let done = queue.wait(job.id).await.unwrap();
        assert_eq!(done.state, JobState::Completed);
        assert!(done.failures.is_empty(), "{:?}", done.failures);
        assert_eq!(done.skipped, u64::from(conflict));
        assert!(dst.path().join("folder/b.txt").is_file());
        // The runner publishes its last progress after changing state, before Finished.
        h.app.job_changed(
            job.id,
            JobChange::Progress {
                progress: done.progress,
            },
        );
        assert!(h.app.file_ops.bar.is_empty());
        assert!(h.app.queue_window.is_none());
        assert_eq!(
            std::fs::read_to_string(dst.path().join("folder/nested/a.txt")).unwrap(),
            if conflict { "old" } else { "new" }
        );
        h.app
            .job_changed(job.id, JobChange::Finished { state: done.state });
        assert!(h.app.queue_window.is_none());
    }
}

#[test]
fn expanded_bar_keeps_a_row_for_every_job_even_when_scrolling() {
    use iced::advanced::widget::Tree;

    let entries: Vec<_> = (1..=7)
        .map(|id| entry(id, copy(), Progress::default()))
        .collect();
    let jobs: Vec<_> = entries.iter().collect();
    let look = Look {
        expanded: true,
        rows: DEFAULT_ROWS,
        tracked: &jobs::Jobs::default(),
    };
    let bar = background_bar(&jobs[..2], &look, theme::tokens(false));
    let tree = Tree::new(bar.as_widget());
    assert_eq!(tree.children[1].children.len(), 2);

    let bar = background_bar(&jobs, &look, theme::tokens(false));
    let tree = Tree::new(bar.as_widget());
    let scroll = &tree.children[1];
    assert_eq!(scroll.children[0].children.len(), jobs.len());
}

#[tokio::test]
async fn show_on_second_background_row_restores_only_that_operation() {
    use crate::app::file_ops::tests::active_copies;
    use iced::{
        Event, Font, Pixels, Renderer, Size,
        advanced::{Layout, Shell, clipboard, layout::Limits, renderer::Headless, widget::Tree},
        mouse,
    };

    let (_root, mut h, _) = active_copies().await;
    for id in [1001, 1002] {
        h.send(wrap(FileOpsMsg::Background(id))).await;
        h.app
            .file_ops
            .bar
            .push(entry(id, copy(), Progress::default()));
    }
    h.app.file_ops.hide_bar = true;
    let renderer = <Renderer as Headless>::new(Font::DEFAULT, Pixels(13.0), Some("tiny-skia"))
        .await
        .unwrap();
    let mut messages = Vec::new();
    {
        let mut bar = h.app.file_ops_bottom(theme::tokens(false));
        let mut tree = Tree::new(bar.as_widget());
        let limits = Limits::new(Size::ZERO, Size::new(1000., 300.));
        let node = bar.as_widget_mut().layout(&mut tree, &renderer, &limits);
        let layout = Layout::new(&node);
        let lines = layout.children().next().unwrap().children().next().unwrap();
        let mut parts = lines.children();
        assert_eq!(parts.next().unwrap().children().count(), 5);
        let second = parts.next().unwrap().children().nth(1).unwrap();
        let show = second.children().last().unwrap().bounds().center();
        bar.as_widget_mut().update(
            &mut tree,
            &Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
            layout,
            mouse::Cursor::Available(show),
            &renderer,
            &mut clipboard::Null,
            &mut Shell::new(&mut messages),
            &node.bounds(),
        );
    }
    assert!(matches!(
        messages.as_slice(),
        [Message::FileOps(FileOpsMsg::Foreground(1002))]
    ));
    h.send(messages.pop().unwrap()).await;
    assert!(!h.app.file_ops.jobs.get(1001).unwrap().foreground);
    assert!(h.app.file_ops.jobs.get(1002).unwrap().foreground);
}

#[tokio::test]
async fn foreground_batch_stays_out_of_the_bar_until_backgrounded() {
    use crate::app::file_ops::tests::active_copies;
    let (_root, mut h, _) = active_copies().await;
    let app = &mut h.app;
    app.file_ops.jobs.get_mut(1001).unwrap().snapshot.batch = Some(7);
    for id in [1001, 1002, 1003] {
        let mut row = entry(id, copy(), Progress::default());
        if id != 1002 {
            row.job.batch = Some(7);
        }
        app.file_ops.bar.push(row);
    }
    let visible = |app: &App| {
        app.background()
            .iter()
            .map(|row| row.job.id)
            .collect::<Vec<_>>()
    };
    assert!(visible(app).is_empty());
    app.background_job(1002);
    assert_eq!(visible(app), [1002]);
    app.foreground_job(1002);
    app.background_job(1001);
    assert_eq!(visible(app), [1001, 1003]);
    app.foreground_job(1001);
    assert!(visible(app).is_empty());
}
