//! Ordinary I/O deadlines do not include time spent answering a system dialog.
use std::{
    future::Future,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};
use tokio::{
    sync::watch,
    time::{Instant, sleep},
};
tokio::task_local! { static WAITING: watch::Sender<bool>; }
tokio::task_local! { pub(super) static CANCELLED: watch::Receiver<bool>; }
pub(super) async fn cancelled() {
    if let Ok(mut stop) = CANCELLED.try_with(Clone::clone) {
        let _ = stop.wait_for(|cancelled| *cancelled).await;
    } else {
        std::future::pending::<()>().await;
    }
}

pub(super) struct Waiting;
impl Waiting {
    pub(super) fn new() -> Self {
        let _ = WAITING.try_with(|tx| tx.send_replace(true));
        Self
    }
}
impl Drop for Waiting {
    fn drop(&mut self) {
        let _ = WAITING.try_with(|tx| tx.send_replace(false));
    }
}
/// Tells a blocking helper request that its caller was cancelled before it could start.
pub(super) struct Live(pub(super) Arc<AtomicBool>);
impl Live {
    pub(super) fn new() -> Self {
        Self(Arc::new(AtomicBool::new(true)))
    }
}
impl Drop for Live {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

pub(crate) async fn timed<T>(limit: Duration, work: impl Future<Output = T>) -> Option<T> {
    let (tx, mut changes) = watch::channel(false);
    let work = WAITING.scope(tx, work);
    tokio::pin!(work);
    let timer = sleep(limit);
    tokio::pin!(timer);
    loop {
        tokio::select! {
            biased;
            result = &mut work => return Some(result),
            _ = changes.changed() => {
                if *changes.borrow_and_update() {
                    let started = Instant::now();
                    loop {
                        tokio::select! {
                            biased;
                            result = &mut work => return Some(result),
                            _ = changes.changed() => if !*changes.borrow_and_update() { break; },
                        }
                    }
                    let deadline = timer.deadline() + started.elapsed();
                    timer.as_mut().reset(deadline);
                }
            },
            () = &mut timer => return None,
        }
    }
}

#[cfg(test)]
#[path = "wait_tests.rs"]
mod tests;
