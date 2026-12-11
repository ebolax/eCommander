//! Deterministic simultaneous writers: hold one read while other jobs reach its destination.
use crate::support::{Harness, flaky::wait_until, mem, read, write};
use async_trait::async_trait;
use rc_ops::{AT_ONCE, Answer, Backend, ConflictChoice, JobKind, JobOptions, JobSpec, JobState};
use rc_vfs::{BackendId, MemoryFs, ReadStream, Vfs, VfsPath};
use std::{
    future::Future,
    io,
    path::Path,
    pin::Pin,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    task::{Context, Poll},
};
use tokio::{
    io::{AsyncRead, ReadBuf},
    sync::Notify,
};

#[derive(Default)]
struct Gate {
    closed: AtomicBool,
    entered: AtomicBool,
    changed: Arc<Notify>,
}
impl Gate {
    fn release(&self) {
        self.closed.store(false, Ordering::SeqCst);
        self.changed.notify_waiters();
    }
}
struct Reader {
    inner: ReadStream,
    gate: Arc<Gate>,
    ready: Option<Pin<Box<dyn Future<Output = ()> + Send>>>,
}
impl AsyncRead for Reader {
    fn poll_read(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        bytes: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        let this = self.get_mut();
        if this.gate.closed.load(Ordering::SeqCst) {
            let ready = this
                .ready
                .get_or_insert_with(|| Box::pin(Arc::clone(&this.gate.changed).notified_owned()));
            if ready.as_mut().poll(cx).is_pending() {
                // Publish readiness only after Notify has registered the waiter.
                this.gate.entered.store(true, Ordering::SeqCst);
                return Poll::Pending;
            }
            this.ready = None;
        }
        Pin::new(&mut this.inner).poll_read(cx, bytes)
    }
}
struct Source {
    fs: MemoryFs,
    gate: Arc<Gate>,
}
#[async_trait]
impl rc_vfs::testing::Forward for Source {
    fn inner(&self) -> &dyn Vfs {
        &self.fs
    }
    async fn open_read(&self, path: &Path) -> rc_vfs::Result<ReadStream> {
        let inner = self.fs.open_read(path).await?;
        if path == Path::new("/a/shared") {
            Ok(Box::new(Reader {
                inner,
                gate: Arc::clone(&self.gate),
                ready: None,
            }))
        } else {
            Ok(inner)
        }
    }
}
fn copy(names: &[&str], conflict: Option<ConflictChoice>) -> JobSpec {
    JobSpec {
        kind: JobKind::Copy {
            sources: names.iter().map(|name| mem(1, name)).collect(),
            target: mem(2, "/out"),
        },
        options: JobOptions {
            on_conflict: conflict,
            ..Default::default()
        },
    }
}
async fn setup() -> (Harness, Arc<Gate>, MemoryFs, u64) {
    let h = Harness::start();
    let source = h.memory(1);
    let target = h.memory(2);
    for (path, bytes) in [
        ("/a/shared", "first"),
        ("/b/shared", "second"),
        ("/b/one", "one"),
        ("/b/two", "two"),
        ("/b/four", "four"),
    ] {
        write(&source, path, bytes.as_bytes()).await;
    }
    let gate = Arc::new(Gate::default());
    gate.closed.store(true, Ordering::SeqCst);
    h.queue.register(
        BackendId::Memory(1),
        Backend::new(Arc::new(Source {
            fs: source,
            gate: Arc::clone(&gate),
        })),
    );
    let first = h
        .queue
        .submit_into(copy(&["/a/shared"], None), None, AT_ONCE)
        .unwrap()
        .id;
    wait_until("first owns its destination", || {
        gate.entered.load(Ordering::SeqCst)
    })
    .await;
    (h, gate, target, first)
}
async fn waiting(h: &Harness, id: u64) {
    wait_until("job waits for its target", || {
        h.queue
            .job(id)
            .unwrap()
            .progress
            .waiting_for_target
            .is_some()
    })
    .await;
    assert!(
        h.queue.job(id).unwrap().question.is_none(),
        "no conflict question about an active writer"
    );
}
#[tokio::test]
async fn active_writer_is_waited_for_before_asking_about_its_completed_file() {
    let (h, gate, target, first) = setup().await;
    let second = h
        .queue
        .submit_into(copy(&["/b/shared"], None), None, AT_ONCE)
        .unwrap()
        .id;
    waiting(&h, second).await;
    gate.release();
    assert_eq!(h.finish(first).await.state, JobState::Completed);
    wait_until("second asks after release", || {
        h.queue.job(second).unwrap().question.is_some()
    })
    .await;
    assert_eq!(read(&target, "/out/shared").await, b"first");
    h.queue
        .answer(
            second,
            Answer::Conflict {
                choice: ConflictChoice::Overwrite,
                for_all: false,
            },
        )
        .unwrap();
    let done = h.finish(second).await;
    assert_eq!(done.state, JobState::Completed);
    assert!(done.failures.is_empty());
    assert_eq!(read(&target, "/out/shared").await, b"second");
}
#[tokio::test]
async fn queued_batch_waits_at_its_third_file_and_continues_after_release() {
    let (h, gate, target, first) = setup().await;
    let second = h
        .queue
        .submit(copy(
            &["/b/one", "/b/two", "/b/shared", "/b/four"],
            Some(ConflictChoice::Overwrite),
        ))
        .unwrap()
        .id;
    waiting(&h, second).await;
    assert_eq!(h.queue.job(second).unwrap().progress.files_done, 2);
    assert_eq!(read(&target, "/out/one").await, b"one");
    assert_eq!(read(&target, "/out/two").await, b"two");
    assert!(target.stat(Path::new("/out/four")).await.is_err());
    gate.release();
    assert_eq!(h.finish(first).await.state, JobState::Completed);
    assert_eq!(h.finish(second).await.state, JobState::Completed);
    assert_eq!(read(&target, "/out/shared").await, b"second");
    assert_eq!(read(&target, "/out/four").await, b"four");
}
#[tokio::test]
async fn cancelling_a_waiter_leaves_the_owner_and_other_files_running() {
    let (h, gate, target, first) = setup().await;
    let second = h
        .queue
        .submit_into(copy(&["/b/shared"], None), None, AT_ONCE)
        .unwrap()
        .id;
    waiting(&h, second).await;
    h.queue.cancel(second).unwrap();
    assert_eq!(h.finish(second).await.state, JobState::Cancelled);
    assert_eq!(h.queue.job(first).unwrap().state, JobState::Running);
    let other = h
        .queue
        .submit_into(copy(&["/b/one"], None), None, AT_ONCE)
        .unwrap()
        .id;
    assert_eq!(h.finish(other).await.state, JobState::Completed);
    assert_eq!(read(&target, "/out/one").await, b"one");
    gate.release();
    assert_eq!(h.finish(first).await.state, JobState::Completed);
    assert_eq!(read(&target, "/out/shared").await, b"first");
}
#[tokio::test]
async fn cancelled_owner_releases_its_destination_for_a_waiting_move() {
    let (h, _gate, target, first) = setup().await;
    let mut spec = copy(&["/b/shared"], None);
    spec.kind = JobKind::Move {
        sources: vec![mem(1, "/b/shared")],
        target: mem(2, "/out"),
    };
    let second = h.queue.submit_into(spec, None, AT_ONCE).unwrap().id;
    waiting(&h, second).await;
    h.queue.cancel(first).unwrap();
    assert_eq!(h.finish(first).await.state, JobState::Cancelled);
    let done = h.finish(second).await;
    assert_eq!(done.state, JobState::Completed, "{done:?}");
    assert_eq!(read(&target, "/out/shared").await, b"second");
}
#[tokio::test]
async fn local_parent_aliases_share_a_destination_lease() {
    let (h, gate, _target, first_memory) = setup().await;
    // Release the memory-only probe before starting the local destination case.
    gate.release();
    h.finish(first_memory).await;
    h.local();
    let root = tempfile::tempdir().unwrap();
    let real = root.path().join("real");
    std::fs::create_dir(&real).unwrap();
    let alias = root.path().join("alias");
    std::os::unix::fs::symlink(&real, &alias).unwrap();
    gate.closed.store(true, Ordering::SeqCst);
    gate.entered.store(false, Ordering::SeqCst);
    let mut a = copy(&["/a/shared"], None);
    if let JobKind::Copy { target, .. } = &mut a.kind {
        *target = VfsPath::local(&real);
    }
    let first = h.queue.submit_into(a, None, AT_ONCE).unwrap().id;
    wait_until("local write started", || {
        gate.entered.load(Ordering::SeqCst)
    })
    .await;
    let mut b = copy(&["/b/shared"], Some(ConflictChoice::Overwrite));
    if let JobKind::Copy { target, .. } = &mut b.kind {
        *target = VfsPath::local(&alias);
    }
    let second = h.queue.submit_into(b, None, AT_ONCE).unwrap().id;
    waiting(&h, second).await;
    gate.release();
    assert_eq!(h.finish(first).await.state, JobState::Completed);
    assert_eq!(h.finish(second).await.state, JobState::Completed);
    assert_eq!(std::fs::read(real.join("shared")).unwrap(), b"second");
}

#[tokio::test]
async fn paused_waiter_yields_to_a_later_writer_until_resumed() {
    let (h, gate, target, first) = setup().await;
    let second = h
        .queue
        .submit_into(
            copy(&["/b/shared"], Some(ConflictChoice::Overwrite)),
            None,
            AT_ONCE,
        )
        .unwrap()
        .id;
    waiting(&h, second).await;
    h.queue.pause(second).unwrap();
    let third = h
        .queue
        .submit_into(
            copy(&["/b/shared"], Some(ConflictChoice::Overwrite)),
            None,
            AT_ONCE,
        )
        .unwrap()
        .id;
    waiting(&h, third).await;
    gate.release();
    h.finish(first).await;
    assert_eq!(h.finish(third).await.state, JobState::Completed);
    assert_eq!(h.queue.job(second).unwrap().state, JobState::Paused);
    assert!(
        h.queue
            .job(second)
            .unwrap()
            .progress
            .waiting_for_target
            .is_some()
    );
    h.queue.resume(second).unwrap();
    assert_eq!(h.finish(second).await.state, JobState::Completed);
    assert_eq!(read(&target, "/out/shared").await, b"second");
}

#[tokio::test]
async fn rename_answer_acquires_and_rechecks_the_new_destination() {
    let (h, gate, target, first) = setup().await;
    let second = h
        .queue
        .submit_into(
            copy(&["/b/shared"], Some(ConflictChoice::Rename)),
            None,
            AT_ONCE,
        )
        .unwrap()
        .id;
    waiting(&h, second).await;
    gate.release();
    h.finish(first).await;
    let done = h.finish(second).await;
    assert_eq!(done.state, JobState::Completed, "{done:?}");
    assert_eq!(read(&target, "/out/shared").await, b"first");
    assert_eq!(read(&target, "/out/shared (2)").await, b"second");
}

#[tokio::test]
async fn typed_name_waits_before_asking_about_another_active_destination() {
    let (h, gate, target, first) = setup().await;
    write(&target, "/out/one", b"old one").await;
    let second = h
        .queue
        .submit_into(copy(&["/b/one"], None), None, AT_ONCE)
        .unwrap()
        .id;
    wait_until("initial conflict", || {
        h.queue.job(second).unwrap().question.is_some()
    })
    .await;
    h.queue
        .answer(
            second,
            Answer::RenameTo {
                name: "shared".into(),
            },
        )
        .unwrap();
    waiting(&h, second).await;
    gate.release();
    h.finish(first).await;
    wait_until("conflict after the original writer ends", || {
        h.queue.job(second).unwrap().question.is_some()
    })
    .await;
    h.queue
        .answer(
            second,
            Answer::Conflict {
                choice: ConflictChoice::Overwrite,
                for_all: false,
            },
        )
        .unwrap();
    assert_eq!(h.finish(second).await.state, JobState::Completed);
    assert_eq!(read(&target, "/out/one").await, b"old one");
    assert_eq!(read(&target, "/out/shared").await, b"one");
}
