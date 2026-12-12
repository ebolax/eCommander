use super::*;
use rc_engine::{DEFAULT_LIST, JobSnapshot, VfsPath};

fn entry(id: JobId, state: JobState) -> QueueEntry {
    QueueEntry {
        job: JobSnapshot {
            id,
            kind: JobKind::Mkdir {
                path: VfsPath::local("/target"),
            },
            options: Default::default(),
            state,
            progress: Default::default(),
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
        at_once: false,
    }
}

fn start_long_batch(alert: &mut QueueAlert, entries: &[QueueEntry]) {
    assert!(!alert.update_at(entries, None, Instant::now() - Duration::from_secs(6)));
}

fn finish(alert: &mut QueueAlert, entries: &[QueueEntry], index: usize) -> bool {
    finish_at(alert, entries, index, Instant::now())
}

fn finish_at(alert: &mut QueueAlert, entries: &[QueueEntry], index: usize, now: Instant) -> bool {
    let job = &entries[index].job;
    alert.update_at(
        entries,
        Some((job.id, &JobChange::Finished { state: job.state })),
        now,
    )
}

#[test]
fn waits_for_paused_work_then_rings_only_once() {
    let mut alert = QueueAlert::default();
    let mut jobs = [entry(1, JobState::Running), entry(2, JobState::Paused)];
    start_long_batch(&mut alert, &jobs);
    jobs[0].job.state = JobState::Completed;
    assert!(!finish(&mut alert, &jobs, 0));
    jobs[1].job.state = JobState::Completed;
    assert!(!alert.update(&jobs, None));
    assert!(finish(&mut alert, &jobs, 1));
    assert!(!finish(&mut alert, &jobs, 1));
}

#[test]
fn fast_jobs_already_finished_when_announced_stay_silent() {
    let mut alert = QueueAlert::default();
    let jobs = [entry(1, JobState::Completed), entry(2, JobState::Completed)];
    for id in [1, 2] {
        assert!(!alert.update(&jobs, Some((id, &JobChange::Queued))));
    }
    assert!(!finish(&mut alert, &jobs, 0));
    assert!(!finish(&mut alert, &jobs, 1));
}

#[test]
fn ignores_history_cancellation_and_muted_work() {
    let mut alert = QueueAlert::default();
    let mut jobs = [entry(1, JobState::Completed)];
    assert!(!alert.update(&jobs, None));
    assert!(!finish(&mut alert, &jobs, 0));
    jobs[0].job.state = JobState::Running;
    start_long_batch(&mut alert, &jobs);
    jobs[0].job.state = JobState::Cancelled;
    assert!(!alert.update(&jobs, Some((1, &JobChange::Queued))));
    assert!(!finish(&mut alert, &jobs, 0));
    jobs[0].at_once = true;
    jobs[0].job.state = JobState::Running;
    start_long_batch(&mut alert, &jobs);
    jobs[0].job.state = JobState::Completed;
    assert!(!alert.update(&jobs, Some((1, &JobChange::Queued))));
    alert.muted = true;
    assert!(!finish(&mut alert, &jobs, 0));
    alert.muted = false;
    assert!(!finish(&mut alert, &jobs, 0));
}

#[test]
fn long_direct_copies_and_moves_ring_once() {
    let source = VfsPath::local("/source");
    let target = VfsPath::local("/other/target");
    for kind in [
        JobKind::Copy {
            sources: vec![source.clone()],
            target: target.clone(),
        },
        JobKind::Move {
            sources: vec![source.clone()],
            target: target.clone(),
        },
        JobKind::CopyAs {
            source: source.clone(),
            target: target.clone(),
        },
        JobKind::MoveAs { source, target },
    ] {
        let mut alert = QueueAlert::default();
        let mut jobs = [entry(1, JobState::Completed)];
        jobs[0].at_once = true;
        jobs[0].job.kind = kind;
        jobs[0].job.state = JobState::Running;
        start_long_batch(&mut alert, &jobs);
        assert!(!alert.update(&jobs, Some((1, &JobChange::Queued))));
        jobs[0].job.state = JobState::Completed;
        assert!(finish(&mut alert, &jobs, 0));
        assert!(!finish(&mut alert, &jobs, 0));
    }
}

#[test]
fn direct_and_queued_transfers_share_one_alert_in_either_finish_order() {
    for first in [0, 1] {
        let mut alert = QueueAlert::default();
        let mut jobs = [entry(1, JobState::Running), entry(2, JobState::Running)];
        jobs[0].at_once = true;
        for job in &mut jobs {
            job.job.kind = JobKind::Copy {
                sources: vec![VfsPath::local("/source")],
                target: VfsPath::local("/target"),
            };
        }
        start_long_batch(&mut alert, &jobs);
        jobs[first].job.state = JobState::Completed;
        assert!(!finish(&mut alert, &jobs, first));
        jobs[1 - first].job.state = JobState::Completed;
        assert!(finish(&mut alert, &jobs, 1 - first));
    }
}

#[test]
fn inline_and_multi_rename_stay_silent() {
    for kind in [
        JobKind::MoveAs {
            source: VfsPath::local("/dir/old"),
            target: VfsPath::local("/dir/new"),
        },
        JobKind::rename(VfsPath::local("/dir"), Vec::new()),
    ] {
        let mut alert = QueueAlert::default();
        let mut jobs = [entry(1, JobState::Running)];
        jobs[0].job.kind = kind;
        jobs[0].job.state = JobState::Running;
        start_long_batch(&mut alert, &jobs);
        assert!(!alert.update(&jobs, Some((1, &JobChange::Queued))));
        jobs[0].job.state = JobState::Completed;
        assert!(!alert.update(&jobs, Some((1, &JobChange::Started))));
        assert!(!finish(&mut alert, &jobs, 0));
    }
}

#[test]
fn rclone_sync_shares_queue_completion_with_other_jobs() {
    for first in [0, 1] {
        let mut alert = QueueAlert::default();
        let mut jobs = [entry(1, JobState::Running), entry(2, JobState::Running)];
        jobs[0].at_once = true;
        jobs[0].job.kind = JobKind::RcloneSync {
            spec: Box::new(rc_ops::rclone::Spec {
                root: VfsPath::local("/dir"),
                sources: vec![VfsPath::local("/dir/source")],
                target: VfsPath::local("/other"),
                command: "rclone".into(),
                excludes: String::new(),
                clean_metadata: false,
            }),
        };
        start_long_batch(&mut alert, &jobs);
        jobs[first].job.state = JobState::Completed;
        assert!(!finish(&mut alert, &jobs, first));
        jobs[1 - first].job.state = JobState::Completed;
        assert!(finish(&mut alert, &jobs, 1 - first));
    }
}

#[test]
fn only_more_than_five_seconds_rings_and_batches_start_fresh() {
    let mut alert = QueueAlert::default();
    let mut now = Instant::now();
    for (id, milliseconds, rings) in [
        (1, 4999, false),
        (2, 5000, false),
        (3, 5001, true),
        (4, 1, false),
    ] {
        let mut jobs = [entry(id, JobState::Running)];
        assert!(!alert.update_at(&jobs, None, now));
        now += Duration::from_millis(milliseconds);
        jobs[0].job.state = JobState::Completed;
        assert_eq!(finish_at(&mut alert, &jobs, 0, now), rings);
    }
}

#[test]
fn successive_short_jobs_count_together_but_overlapping_work_counts_once() {
    let start = Instant::now();
    let three = Duration::from_secs(3);
    for parallel in [false, true] {
        let mut alert = QueueAlert::default();
        let mut jobs = [
            entry(1, JobState::Running),
            entry(
                2,
                if parallel {
                    JobState::Running
                } else {
                    JobState::Queued
                },
            ),
        ];
        assert!(!alert.update_at(&jobs, None, start));
        jobs[0].job.state = JobState::Completed;
        jobs[1].job.state = JobState::Running;
        assert!(!finish_at(&mut alert, &jobs, 0, start + three));
        jobs[1].job.state = JobState::Completed;
        let end = if parallel {
            start + three
        } else {
            start + three + three
        };
        assert_eq!(finish_at(&mut alert, &jobs, 1, end), !parallel);
    }
}

#[test]
fn idle_time_does_not_make_a_short_queue_audible() {
    let mut alert = QueueAlert::default();
    let start = Instant::now();
    let mut jobs = [entry(1, JobState::Queued)];
    for (second, state) in [
        (0, JobState::Queued),
        (10, JobState::Counting),
        (11, JobState::Paused),
        (21, JobState::Running),
        (22, JobState::Waiting),
        (32, JobState::Running),
    ] {
        jobs[0].job.state = state;
        assert!(!alert.update_at(&jobs, None, start + Duration::from_secs(second)));
    }
    jobs[0].job.state = JobState::Completed;
    assert!(!finish_at(
        &mut alert,
        &jobs,
        0,
        start + Duration::from_secs(33)
    ));
}
