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
async fn folder_copy_final_progress_filters_success_and_keeps_skips_before_finished_event() {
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
        if conflict {
            let entry = h.app.queue_window.as_ref().unwrap().entry(job.id).unwrap();
            assert_eq!(entry.job.skipped, 1);
        } else {
            assert!(h.app.queue_window.is_none());
        }
        h.app
            .job_changed(job.id, JobChange::Finished { state: done.state });
        assert_eq!(h.app.queue_window.is_some(), conflict);
    }
}
