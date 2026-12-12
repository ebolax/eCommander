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

fn finish(alert: &mut QueueAlert, entries: &[QueueEntry], index: usize) -> bool {
    let job = &entries[index].job;
    alert.update(
        entries,
        Some((job.id, &JobChange::Finished { state: job.state })),
    )
}

#[test]
fn waits_for_paused_work_then_rings_only_once() {
    let mut alert = QueueAlert::default();
    let mut jobs = [entry(1, JobState::Running), entry(2, JobState::Paused)];
    assert!(!alert.update(&jobs, None));
    jobs[0].job.state = JobState::Completed;
    assert!(!finish(&mut alert, &jobs, 0));
    jobs[1].job.state = JobState::Completed;
    assert!(!alert.update(&jobs, None));
    assert!(finish(&mut alert, &jobs, 1));
    assert!(!finish(&mut alert, &jobs, 1));
}

#[test]
fn fast_jobs_already_finished_when_announced_ring_together() {
    let mut alert = QueueAlert::default();
    let jobs = [entry(1, JobState::Completed), entry(2, JobState::Completed)];
    for id in [1, 2] {
        assert!(!alert.update(&jobs, Some((id, &JobChange::Queued))));
    }
    assert!(!finish(&mut alert, &jobs, 0));
    assert!(finish(&mut alert, &jobs, 1));
}

#[test]
fn ignores_history_cancellation_and_muted_work() {
    let mut alert = QueueAlert::default();
    let mut jobs = [entry(1, JobState::Completed)];
    assert!(!alert.update(&jobs, None));
    assert!(!finish(&mut alert, &jobs, 0));
    jobs[0].job.state = JobState::Cancelled;
    assert!(!alert.update(&jobs, Some((1, &JobChange::Queued))));
    assert!(!finish(&mut alert, &jobs, 0));
    jobs[0].at_once = true;
    jobs[0].job.state = JobState::Completed;
    assert!(!alert.update(&jobs, Some((1, &JobChange::Queued))));
    alert.muted = true;
    assert!(!finish(&mut alert, &jobs, 0));
    alert.muted = false;
    assert!(!finish(&mut alert, &jobs, 0));
}

#[test]
fn direct_copies_and_moves_ring_even_if_already_finished_when_announced() {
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
        assert!(!alert.update(&jobs, Some((1, &JobChange::Queued))));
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
        assert!(!alert.update(&jobs, None));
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
        assert!(!alert.update(&jobs, None));
        jobs[first].job.state = JobState::Completed;
        assert!(!finish(&mut alert, &jobs, first));
        jobs[1 - first].job.state = JobState::Completed;
        assert!(finish(&mut alert, &jobs, 1 - first));
    }
}
