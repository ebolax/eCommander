//! Queue-local destination leases: wait before checking conflicts or touching a live writer.
use crate::{
    control::Control,
    recover::LockOrRecover as _,
    runner::{Runner, Stop},
};
use rc_vfs::{BackendId, VfsPath};
use std::{
    collections::BTreeMap,
    path::{Component, Path, PathBuf},
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::sync::Notify;

#[derive(Clone)]
struct Key {
    backend: BackendId,
    parts: Vec<String>,
    subtree: bool,
}
impl Key {
    fn overlaps(&self, other: &Self) -> bool {
        self.backend == other.backend
            && (self.parts == other.parts
                || (self.subtree && other.parts.starts_with(&self.parts))
                || (other.subtree && self.parts.starts_with(&other.parts)))
    }
}
struct Reservation {
    key: Key,
    control: Control,
    job: crate::JobId,
}
#[derive(Default)]
struct Held {
    next: u64,
    active: BTreeMap<u64, Reservation>,
    waiting: BTreeMap<u64, Reservation>,
}
#[derive(Default)]
pub(crate) struct TargetWrites {
    held: Mutex<Held>,
    pub(crate) interrupted: Mutex<BTreeMap<(PathBuf, PathBuf), rc_vfs::FileId>>,
    changed: Notify,
}

/// Dropping either a waiting or active ticket releases it on every exit, including cancellation.
pub(crate) struct Lease {
    owner: Arc<TargetWrites>,
    id: u64,
}
impl TargetWrites {
    fn register(self: &Arc<Self>, key: Key, control: Control, job: Option<crate::JobId>) -> Lease {
        let mut held = self.held.lock_or_recover("target_writes");
        held.next += 1;
        let id = held.next;
        held.waiting.insert(
            id,
            Reservation {
                key,
                control,
                job: job.unwrap_or(id),
            },
        );
        Lease {
            owner: Arc::clone(self),
            id,
        }
    }
}
impl Lease {
    fn try_enter(&self) -> bool {
        let mut held = self.owner.held.lock_or_recover("target_writes");
        let Some(request) = held.waiting.get(&self.id) else {
            return true;
        };
        if request.control.is_paused() || request.control.is_cancelled()
            || held.active.values().any(|active| active.job != request.job && request.key.overlaps(&active.key))
            || held.waiting.range(..self.id).any(|(_, earlier)| {
                earlier.job != request.job && !earlier.control.is_paused()
                    && !earlier.control.is_cancelled() && request.key.overlaps(&earlier.key)
                    // A job moving an existing target aside must finish its nested write before
                    // a waiting subtree can acquire the original file it already owns.
                    && !held.active.values().any(|own| own.job == request.job && own.key.overlaps(&earlier.key))
            }) { return false; }
        let reservation = held.waiting.remove(&self.id).expect("registered ticket");
        held.active.insert(self.id, reservation);
        true
    }
    async fn enter(&self) {
        loop {
            let changed = self.owner.changed.notified();
            tokio::pin!(changed);
            changed.as_mut().enable();
            if self.try_enter() {
                return;
            }
            // Pause/resume may change FIFO eligibility without releasing an active lease.
            tokio::select! { _ = changed => {}, _ = tokio::time::sleep(Duration::from_millis(50)) => {} }
        }
    }
}
impl Drop for Lease {
    fn drop(&mut self) {
        let mut held = self.owner.held.lock_or_recover("target_writes");
        held.active.remove(&self.id);
        held.waiting.remove(&self.id);
        drop(held);
        self.owner.changed.notify_waiters();
    }
}

fn normalized(path: &Path) -> PathBuf {
    let mut result = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir if result.file_name().is_some() => {
                result.pop();
            }
            _ => result.push(component.as_os_str()),
        }
    }
    result
}

impl Runner {
    /// An exact file lease, or a subtree lease while a whole directory is renamed/synced.
    /// The lease is acquired before resolve, and remains held through sync/source removal.
    pub(crate) async fn claim_target(
        &mut self,
        path: &VfsPath,
        subtree: bool,
    ) -> Result<Lease, Stop> {
        self.checkpoint().await?;
        let mut physical = path.path.clone();
        if path.backend == BackendId::Local {
            // Resolve existing parent aliases, without following a final target symlink.
            if let (Some(parent), Some(name)) = (physical.parent(), physical.file_name()) {
                let lookup = tokio::time::timeout(
                    rc_vfs::DEFAULT_REQUEST_TIMEOUT,
                    tokio::fs::canonicalize(parent),
                );
                if let Ok(Ok(parent)) = self.job.control.or_cancel(lookup).await? {
                    physical = parent.join(name);
                }
            }
        }
        let key = Key {
            backend: path.backend.clone(),
            parts: crate::queue::fold(
                &normalized(&physical),
                self.dst.capabilities().case_sensitive,
            ),
            subtree,
        };
        let lease = self
            .targets
            .register(key, self.job.control.clone(), Some(self.job.id));
        if !lease.try_enter() {
            self.progress.waiting_for_target = Some(path.clone());
            self.progress.bytes_per_second = 0;
            self.progress.eta_seconds = None;
            self.tick(true);
            let ready = self.job.control.or_cancel(lease.enter()).await;
            self.progress.waiting_for_target = None;
            self.meter.reset();
            self.tick(true);
            ready?;
        }
        self.checkpoint().await?;
        Ok(lease)
    }
}

#[cfg(test)]
#[path = "target_write_tests.rs"]
mod tests;
