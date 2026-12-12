//! Track queued work across all lists, independently of the visible window and history.

use super::{Shown, shown};
use std::{
    collections::BTreeSet,
    time::{Duration, Instant},
};

const ALERT_THRESHOLD: Duration = Duration::from_secs(5);

use rc_engine::{JobChange, JobId, JobKind, JobState, QueueEntry};

#[derive(Debug, Default)]
pub(in crate::app) struct QueueAlert {
    pending: BTreeSet<JobId>,
    active_since: Option<Instant>,
    elapsed: Duration,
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
        if self.pending.is_empty() {
            self.active_since = None;
            self.elapsed = Duration::ZERO;
        }
    }

    pub(super) fn update(
        &mut self,
        entries: &[QueueEntry],
        event: Option<(JobId, &JobChange)>,
    ) -> bool {
        self.update_at(entries, event, Instant::now())
    }

    fn update_at(
        &mut self,
        entries: &[QueueEntry],
        event: Option<(JobId, &JobChange)>,
        now: Instant,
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
        // Count overlapping jobs once. Held lists, pauses and questions alone
        // do not contribute time, but still delay the final alert.
        let active = entries.iter().any(|entry| {
            matches!(entry.job.state, JobState::Counting | JobState::Running)
                && self.pending.contains(&entry.job.id)
        });
        if active {
            self.active_since.get_or_insert(now);
        } else if let Some(start) = self.active_since.take() {
            self.elapsed += now.saturating_duration_since(start);
        }
        if let Some((id, JobChange::Finished { state })) = event
            && self.pending.remove(&id)
            && self.pending.is_empty()
        {
            let elapsed = std::mem::take(&mut self.elapsed);
            return elapsed > ALERT_THRESHOLD && *state != JobState::Cancelled && !self.muted;
        }
        false
    }
}

#[cfg(test)]
#[path = "alert_tests.rs"]
mod tests;
