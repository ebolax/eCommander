//! Open a specific queue row without resubmitting it or changing its queue position.
use rc_engine::{JobId, JobKind, JobState, QueueEntry};

use super::selection::started;
use crate::app::{
    App, Effect,
    file_ops::{FileOpsMsg, FollowUp},
};

fn active(state: JobState) -> bool {
    matches!(
        state,
        JobState::Running | JobState::Counting | JobState::Paused
    )
}

pub(super) fn can_open(entry: &QueueEntry, tracked: bool) -> bool {
    active(entry.job.state)
        && started(entry)
        && (tracked
            || matches!(
                entry.job.kind,
                JobKind::Copy { .. } | JobKind::CopyAs { .. }
            ))
}

impl App {
    pub(super) fn open_queue_progress(&mut self, id: JobId) -> Vec<Effect> {
        let Some(entry) = self.queue_window.as_ref().and_then(|w| w.entry(id)) else {
            return Vec::new();
        };
        let jobs = &mut self.file_ops.jobs;
        let tracked = jobs.get(id).is_some();
        if !can_open(entry, tracked) {
            return Vec::new();
        }
        // The row might have finished while its context menu was open.
        let ops = self.engine.ops();
        let Ok(snapshot) = ops.job(id) else {
            return Vec::new();
        };
        if !active(snapshot.state) {
            return Vec::new();
        }
        if !tracked {
            // Restored copies have no submitting panel. Follow the remaining batch
            // without clearing a selection the user may have made since the restart.
            let batch = snapshot.batch;
            let mut adopted = vec![id];
            jobs.adopt_unmeasured(snapshot, self.active, FollowUp::Refresh, false);
            if let Some(batch) = batch {
                for other in ops
                    .jobs()
                    .into_iter()
                    .filter(|j| j.batch == Some(batch) && !j.state.is_finished())
                {
                    if jobs.get(other.id).is_none() {
                        adopted.push(other.id);
                        jobs.adopt_unmeasured(other, self.active, FollowUp::Refresh, false);
                    }
                }
            }
            jobs.measure_adopted(&adopted);
        }
        let mut effects = self.on_file_ops(FileOpsMsg::Foreground(id));
        if !self.dialog_windows.own {
            effects.extend(self.main_window_front());
        }
        effects
    }
}

#[cfg(test)]
#[path = "open_tests.rs"]
mod tests;
