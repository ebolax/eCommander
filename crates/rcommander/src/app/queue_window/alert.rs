//! Track queued work across all lists, independently of the visible window and history.

use super::{Shown, shown};
use std::collections::BTreeSet;

use rc_engine::{JobChange, JobId, JobKind, JobState, QueueEntry};

#[derive(Debug, Default)]
pub(in crate::app) struct QueueAlert {
    pending: BTreeSet<JobId>,
    pub muted: bool,
}

impl QueueAlert {
    fn track(&mut self, entry: &QueueEntry) {
        // Inline rename is a move to a new name within the same directory.
        let rename = match &entry.job.kind {
            JobKind::Rename { .. } => true,
            JobKind::MoveAs { source, target } => source.parent() == target.parent(),
            _ => false,
        };
        if !rename {
            self.pending.insert(entry.job.id);
        }
    }

    // A dropped Finished event must not keep future batches silent.
    pub fn resync(&mut self, entries: &[QueueEntry]) {
        let live: BTreeSet<_> = entries.iter().map(|entry| entry.job.id).collect();
        self.pending.retain(|id| live.contains(id));
    }

    pub(super) fn update(
        &mut self,
        entries: &[QueueEntry],
        event: Option<(JobId, &JobChange)>,
    ) -> bool {
        // Follow the same unfinished jobs as the queue bar across all lists.
        for entry in shown(entries, Shown::Bar) {
            self.track(entry);
        }
        // A fast job can already be in history when the UI receives Queued.
        if let Some((id, JobChange::Queued | JobChange::Started)) = event
            && let Some(entry) = entries
                .iter()
                .find(|entry| entry.job.id == id && entry.job.state.is_finished())
        {
            self.track(entry);
        }
        self.resync(entries);
        if let Some((id, JobChange::Finished { state })) = event {
            return self.pending.remove(&id)
                && self.pending.is_empty()
                && *state != JobState::Cancelled
                && !self.muted;
        }
        false
    }
}

#[cfg(test)]
#[path = "alert_tests.rs"]
mod tests;
