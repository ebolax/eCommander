//! Which of the queue's jobs the queue window and the background bar under the panels show, in
//! one order (RC-010-25, owner 2026-10-20): the queue's own (`rc_ops::Queue::entries`), only
//! filtered here and never sorted again, so the bar's rows are the window's first ones.
//!
//! The window shows one list at a time: its jobs and, on the default list while
//! `queue.show_at_once` is on, the jobs run at once (F5, F6, F8 confirmed with OK) - a group of
//! their own ahead of the list's. Successful jobs disappear automatically; failed, cancelled
//! and completed jobs with errors remain available for inspection. A named list is the
//! person's own and shows its jobs alone. The bar shows every unfinished job of every list and
//! every job run at once, whatever the setting: off, a copy run at once would otherwise be shown
//! nowhere once its progress window went into the background.

use rc_engine::{DEFAULT_LIST, JobSnapshot, JobState, QueueEntry, QueueListId};

pub(super) fn succeeded(job: &JobSnapshot) -> bool {
    job.state == JobState::Completed && job.failures.is_empty()
}

pub(super) fn partial(job: &JobSnapshot) -> bool {
    job.state == JobState::Completed && (job.skipped != 0 || !job.failures.is_empty())
}

/// For whom the jobs are chosen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shown {
    /// The window on the list `list`; `at_once` is `queue.show_at_once`.
    List { list: QueueListId, at_once: bool },
    /// The background bar: the unfinished jobs, of every list and run at once.
    Bar,
}

/// The entries of `entries` that `scope` shows, in their order.
pub fn shown(entries: &[QueueEntry], scope: Shown) -> impl Iterator<Item = &QueueEntry> {
    entries.iter().filter(move |entry| {
        if succeeded(&entry.job) {
            return false;
        }
        match scope {
            Shown::List { list, at_once } if entry.at_once => at_once && list == DEFAULT_LIST,
            Shown::List { list, .. } => entry.list == list,
            Shown::Bar => !entry.job.state.is_finished(),
        }
    })
}

#[cfg(test)]
mod tests {
    use super::super::QueueWindow;
    use super::*;
    use rc_engine::{Failure, JobKind, JobSnapshot, VfsPath};

    fn entry(id: u64, state: JobState, list: QueueListId, at_once: bool) -> QueueEntry {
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
            list,
            at_once,
        }
    }

    fn refresh(window: &mut QueueWindow, entries: &[QueueEntry]) -> bool {
        window.entries = shown(
            entries,
            Shown::List {
                list: DEFAULT_LIST,
                at_once: true,
            },
        )
        .cloned()
        .collect();
        window.completed_and_empty(entries)
    }

    #[test]
    fn queue_closes_only_after_all_work_succeeds() {
        let mut window = QueueWindow::default();
        let mut entries = vec![entry(1, JobState::Running, DEFAULT_LIST, true)];
        assert!(!refresh(&mut window, &[])); // A manually opened empty manager stays open.
        assert!(!refresh(&mut window, &entries));
        entries[0].job.state = JobState::Completed;
        entries.push(entry(2, JobState::Running, 42, false));
        assert!(!refresh(&mut window, &entries)); // Work in another list still counts.
        entries[1].job.state = JobState::Completed;
        entries[1].job.skipped = 1; // Declining an overwrite still allows automatic closure.
        assert!(refresh(&mut window, &entries));
        let mut manual = QueueWindow::default();
        assert!(!refresh(&mut manual, &entries)); // Retained history is not new work.
        manual.close_when_done = true;
        assert!(refresh(&mut manual, &entries)); // A queued job may finish before first draw.
    }

    #[test]
    fn failed_cancelled_or_manually_removed_work_does_not_close_queue() {
        for state in [JobState::Failed, JobState::Cancelled, JobState::Completed] {
            let mut window = QueueWindow::default();
            let mut entries = vec![entry(1, JobState::Running, DEFAULT_LIST, true)];
            assert!(!refresh(&mut window, &entries));
            entries[0].job.state = state;
            if state == JobState::Completed {
                entries[0].job.failures.push(Failure {
                    path: VfsPath::local("/target"),
                    code: "access_denied".into(),
                    message: "Denied".into(),
                    target: None,
                });
            }
            assert!(!refresh(&mut window, &entries));
            assert!(!refresh(&mut window, &[]));
        }
    }

    #[test]
    fn successful_jobs_disappear_in_default_and_named_lists() {
        for list in [DEFAULT_LIST, 42] {
            for at_once in [false, true] {
                let mut entries = vec![
                    entry(1, JobState::Running, list, at_once),
                    entry(2, JobState::Completed, list, at_once),
                    entry(3, JobState::Failed, list, at_once),
                    entry(4, JobState::Cancelled, list, at_once),
                    entry(5, JobState::Completed, list, at_once),
                    entry(6, JobState::Completed, list, at_once),
                ];
                entries[4].job.skipped = 1;
                entries[5].job.failures.push(Failure {
                    path: VfsPath::local("/target"),
                    code: "access_denied".into(),
                    message: "Denied".into(),
                    target: None,
                });
                for (index, expected) in [
                    (4, "1 item skipped, 0 errors"),
                    (5, "0 items skipped, 1 error"),
                ] {
                    let job = &entries[index].job;
                    assert!(partial(job));
                    assert_eq!(
                        super::super::figures::detail(job).as_deref(),
                        Some(expected)
                    );
                }
                let scope = Shown::List {
                    list: if at_once { DEFAULT_LIST } else { list },
                    at_once: true,
                };
                let ids: Vec<_> = shown(&entries, scope).map(|entry| entry.job.id).collect();
                assert_eq!(ids, vec![1, 3, 4, 6]);
                // Background previews still contain only unfinished jobs.
                let ids: Vec<_> = shown(&entries, Shown::Bar)
                    .map(|entry| entry.job.id)
                    .collect();
                assert_eq!(ids, vec![1]);
            }
        }
    }
}
