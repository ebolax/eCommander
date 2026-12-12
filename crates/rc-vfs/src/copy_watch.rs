//! [`CopyWatch`]: what a copy through the operating system's own call ([`crate::Vfs::copy_file`],
//! RC-110-65) and its caller share while it runs. The copy runs on a blocking thread in one call
//! the caller cannot step through as it steps through a stream; the watch is how it still sees
//! the bytes go and still pauses and cancels the copy - the system's copy looks at it between two
//! of its pieces (`CopyFileExW`'s progress routine, one `copy_file_range` call).

use crate::recover::LockOrRecover as _;
use std::{
    num::NonZeroU32,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering},
    },
    time::Duration,
};

/// How often a paused copy looks whether it may go on.
const PAUSED_LOOK: Duration = Duration::from_millis(50);

/// The bytes a system copy has done, and whether it is to wait or to stop. Shared: the caller
/// holds one `Arc`, the copying thread another.
#[derive(Debug, Default)]
pub struct CopyWatch {
    copied: AtomicU64,
    pacer: Option<Arc<CopyPacer>>,
    flushing: AtomicBool,
    paused: AtomicBool,
    cancelled: AtomicBool,
}

impl CopyWatch {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The one-pass local writer must obey the same rate as streamed copies.
    #[must_use]
    pub fn with_pacer(pacer: Arc<CopyPacer>) -> Self {
        Self {
            pacer: Some(pacer),
            ..Self::default()
        }
    }

    pub(crate) fn pacer(&self) -> Option<&CopyPacer> {
        self.pacer.as_deref()
    }

    /// The bytes of the file's contents copied so far.
    #[must_use]
    pub fn copied(&self) -> u64 {
        self.copied.load(Ordering::Relaxed)
    }

    /// The copying thread is waiting for an actual filesystem sync, rather than new bytes.
    #[must_use]
    pub fn is_flushing(&self) -> bool {
        self.flushing.load(Ordering::Acquire)
    }

    /// Marks only the duration of a filesystem sync; this does not invent byte progress.
    pub fn set_flushing(&self, flushing: bool) {
        self.flushing.store(flushing, Ordering::Release);
    }

    /// Holds the copy at its next piece (`true`) or lets it go on.
    pub fn set_paused(&self, paused: bool) {
        self.paused.store(paused, Ordering::Relaxed);
    }

    #[must_use]
    pub fn is_paused(&self) -> bool {
        self.paused.load(Ordering::Relaxed)
    }

    /// Stops the copy at its next piece, a paused one too; what it wrote is removed.
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Relaxed);
    }

    #[must_use]
    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::Relaxed)
    }

    /// The copying side: `copied` bytes are done.
    pub fn report(&self, copied: u64) {
        self.copied.store(copied, Ordering::Relaxed);
    }

    /// The copying side, before each piece: waits while the copy is paused; whether it goes on
    /// (`false` once cancelled). Blocking.
    #[must_use]
    pub fn go_on(&self) -> bool {
        loop {
            if self.is_cancelled() {
                return false;
            }
            if !self.is_paused() {
                return true;
            }
            std::thread::sleep(PAUSED_LOOK);
        }
    }
}

/// Cancels its watch when dropped before [`StopOnDrop::done`]: a caller that lets go of the copy
/// - its future dropped, a time limit - stops the copying thread, which removes what it wrote.
pub(crate) struct StopOnDrop(Option<Arc<CopyWatch>>);

impl StopOnDrop {
    pub(crate) fn new(watch: &Arc<CopyWatch>) -> Self {
        Self(Some(Arc::clone(watch)))
    }

    /// The copy ended on its own: nothing to stop.
    pub(crate) fn done(mut self) {
        self.0 = None;
    }
}

impl Drop for StopOnDrop {
    fn drop(&mut self) {
        if let Some(watch) = self.0.take() {
            watch.cancel();
        }
    }
}

/// Payload clock shared by async streams and the blocking one-pass volume writer.
/// Carry short-read deadlines forward to absorb timer jitter without banking idle time.
#[derive(Debug)]
pub struct CopyPacer {
    limit: AtomicU32,
    deadline: std::sync::Mutex<tokio::time::Instant>,
}

impl CopyPacer {
    const SLICES_PER_SECOND: u64 = 40;

    #[must_use]
    pub fn new(limit: Option<NonZeroU32>) -> Self {
        Self {
            limit: AtomicU32::new(limit.map_or(0, NonZeroU32::get)),
            deadline: std::sync::Mutex::new(tokio::time::Instant::now()),
        }
    }

    pub fn limit(&self) -> Option<NonZeroU32> {
        NonZeroU32::new(self.limit.load(Ordering::Acquire))
    }

    pub fn set_limit(&self, limit: Option<NonZeroU32>) {
        let mut deadline = self.deadline.lock_or_recover("copy_pacer");
        if self.limit() != limit {
            *deadline = tokio::time::Instant::now();
            self.limit
                .store(limit.map_or(0, NonZeroU32::get), Ordering::Release);
        }
    }

    /// Bound read-ahead even for a 1 KB/s download.
    pub fn chunk_size(&self, size: usize) -> usize {
        self.limit().map_or(size, |n| {
            size.min((u64::from(n.get()) * 1024 / Self::SLICES_PER_SECOND) as usize)
        })
    }

    /// Re-slice buffered data when the limit drops. Reserve time under the shared
    /// clock, then let the caller wait without blocking changes or sibling jobs.
    pub fn schedule(&self, count: usize) -> (usize, Option<tokio::time::Instant>) {
        if self.limit().is_none() {
            return (count, None);
        }
        let mut deadline = self.deadline.lock_or_recover("copy_pacer");
        let Some(limit) = self.limit() else {
            return (count, None);
        };
        let count = self.chunk_size(count);
        let now = tokio::time::Instant::now();
        if now.duration_since(*deadline) > Duration::from_millis(1000 / Self::SLICES_PER_SECOND) {
            *deadline = now;
        }
        *deadline += Duration::from_secs_f64(count as f64 / (f64::from(limit.get()) * 1024.0));
        (count, Some(*deadline))
    }
}

#[cfg(test)]
#[path = "copy_watch_tests.rs"]
mod tests;
