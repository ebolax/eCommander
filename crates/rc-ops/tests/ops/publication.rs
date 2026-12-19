//! A local-like volume that refuses exclusive rename, as FSKit exFAT does.
use crate::support::{Harness, mem, payload, read, write};
use async_trait::async_trait;
use rc_ops::{Backend, ConflictChoice, ErrorPolicy, JobKind, JobOptions, JobSpec, JobState};
use rc_vfs::{
    BackendId, Capabilities, CopyWatch, Entry, MemoryFs, ReadStream, SetAttributes, Vfs, VfsError,
    VfsPath, WriteMode, WriteStream,
};
use std::{
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    time::{Duration, SystemTime},
};
use tokio::io::AsyncWriteExt;

#[derive(Default)]
struct ExfatLike {
    fs: MemoryFs,
    direct: AtomicBool,
    copies: AtomicUsize,
    publications: AtomicUsize,
    verified: AtomicBool,
    hold: AtomicBool,
    race: AtomicBool,
}
#[async_trait]
impl Vfs for ExfatLike {
    fn capabilities(&self) -> Capabilities {
        self.fs.capabilities()
    }
    async fn list(&self, path: &Path) -> rc_vfs::Result<Vec<Entry>> {
        self.fs.list(path).await
    }
    async fn stat(&self, path: &Path) -> rc_vfs::Result<Entry> {
        self.fs.stat(path).await
    }
    async fn open_read(&self, path: &Path) -> rc_vfs::Result<ReadStream> {
        self.fs.open_read(path).await
    }
    async fn open_write(&self, path: &Path, mode: WriteMode) -> rc_vfs::Result<WriteStream> {
        self.fs.open_write(path, mode).await
    }
    async fn mkdir(&self, path: &Path, recursive: bool) -> rc_vfs::Result<()> {
        self.fs.mkdir(path, recursive).await
    }
    async fn rename(&self, from: &Path, to: &Path) -> rc_vfs::Result<()> {
        self.fs.rename(from, to).await
    }
    async fn rename_no_replace(&self, from: &Path, _to: &Path) -> rc_vfs::Result<()> {
        Err(VfsError::Unsupported {
            path: from.into(),
            operation: "exclusive rename",
        })
    }
    async fn remove_file(&self, path: &Path) -> rc_vfs::Result<()> {
        self.fs.remove_file(path).await
    }
    async fn remove_dir(&self, path: &Path, recursive: bool) -> rc_vfs::Result<()> {
        self.fs.remove_dir(path, recursive).await
    }
    async fn set_mtime(&self, path: &Path, time: SystemTime) -> rc_vfs::Result<()> {
        self.fs.set_mtime(path, time).await
    }
    async fn set_attributes(&self, path: &Path, change: SetAttributes) -> rc_vfs::Result<()> {
        self.fs.set_attributes(path, change).await
    }
    async fn atomic_publish_supported(&self, _path: &Path) -> rc_vfs::Result<bool> {
        Ok(!self.direct.load(Ordering::SeqCst))
    }
    async fn copy_file_direct(
        &self,
        from: &Path,
        to: &Path,
        watch: Arc<CopyWatch>,
        verify: bool,
    ) -> rc_vfs::Result<u64> {
        self.copies.fetch_add(1, Ordering::SeqCst);
        self.verified.store(verify, Ordering::SeqCst);
        while self.hold.load(Ordering::SeqCst) {
            if watch.is_cancelled() {
                return Err(VfsError::Cancelled { path: to.into() });
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        if self.race.load(Ordering::SeqCst) {
            let mut rival = self.fs.open_write(to, WriteMode::CreateNew).await?;
            rival.write_all(b"raced target").await.unwrap();
            rival.shutdown().await.unwrap();
        }
        let mut source = self.fs.open_read(from).await?;
        let mut target = self.fs.open_write(to, WriteMode::CreateNew).await?;
        let copied = tokio::io::copy(&mut source, &mut target).await.unwrap();
        target.shutdown().await.unwrap();
        watch.report(copied);
        Ok(copied)
    }
    async fn publish_no_replace(
        &self,
        from: &Path,
        to: &Path,
        watch: Arc<CopyWatch>,
        verify: bool,
    ) -> rc_vfs::Result<()> {
        self.publications.fetch_add(1, Ordering::SeqCst);
        self.verified.store(verify, Ordering::SeqCst);
        while self.hold.load(Ordering::SeqCst) {
            if watch.is_cancelled() {
                return Err(VfsError::Cancelled { path: to.into() });
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        if self.race.load(Ordering::SeqCst) {
            let mut rival = self.fs.open_write(to, WriteMode::CreateNew).await?;
            rival.write_all(b"raced target").await.unwrap();
            rival.shutdown().await.unwrap();
        }
        let mut source = self.fs.open_read(from).await?;
        let mut target = self.fs.open_write(to, WriteMode::CreateNew).await?;
        tokio::io::copy(&mut source, &mut target).await.unwrap();
        target.shutdown().await.unwrap();
        self.fs.remove_file(from).await
    }
}
fn spec(verify: bool) -> JobSpec {
    JobSpec {
        kind: JobKind::Copy {
            sources: vec![mem(1, "/source.json")],
            target: VfsPath::local("/target"),
        },
        options: JobOptions {
            verify,
            on_error: ErrorPolicy::Cancel,
            on_conflict: Some(ConflictChoice::Skip),
            ..Default::default()
        },
    }
}
async fn setup() -> (Harness, Arc<ExfatLike>) {
    let h = Harness::start();
    write(&h.memory(1), "/source.json", &payload(32 * 1024, 3)).await;
    let target = Arc::new(ExfatLike::default());
    h.queue
        .register(BackendId::Local, Backend::new(target.clone()));
    (h, target)
}
#[tokio::test]
async fn unsupported_exclusive_rename_can_finish_and_keeps_the_verification_option() {
    for verify in [false, true] {
        let (h, target) = setup().await;
        let done = h.run(spec(verify)).await;
        assert_eq!(done.state, JobState::Completed, "{done:?}");
        assert!(done.failures.is_empty());
        assert_eq!(target.publications.load(Ordering::SeqCst), 1);
        assert_eq!(target.verified.load(Ordering::SeqCst), verify);
        assert_eq!(
            read(&target.fs, "/target/source.json").await,
            payload(32 * 1024, 3)
        );
        assert!(
            target
                .fs
                .stat(Path::new("/target/.source.json.ecpart"))
                .await
                .is_err()
        );
    }
}
#[tokio::test]
async fn a_target_that_appears_during_fallback_is_not_overwritten() {
    let (h, target) = setup().await;
    target.race.store(true, Ordering::SeqCst);
    let done = h.run(spec(false)).await;
    assert_ne!(done.state, JobState::Completed);
    assert_eq!(
        read(&target.fs, "/target/source.json").await,
        b"raced target"
    );
}
#[tokio::test]
async fn publication_cancellation_remains_responsive() {
    let (h, target) = setup().await;
    target.hold.store(true, Ordering::SeqCst);
    let job = h.queue.submit(spec(false)).unwrap().id;
    tokio::time::timeout(Duration::from_secs(3), async {
        while target.publications.load(Ordering::SeqCst) == 0 {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    h.queue.cancel(job).unwrap();
    let done = tokio::time::timeout(Duration::from_secs(3), h.finish(job))
        .await
        .unwrap();
    assert_eq!(done.state, JobState::Cancelled);
    assert!(
        target
            .fs
            .stat(Path::new("/target/source.json"))
            .await
            .is_err()
    );
}

#[tokio::test]
async fn known_volume_limit_copies_once_without_staging_or_publication() {
    for verify in [false, true] {
        let (h, target) = setup().await;
        target.direct.store(true, Ordering::SeqCst);
        write(&target.fs, "/source.json", &payload(32 * 1024, 3)).await;
        let mut job = spec(verify);
        if let JobKind::Copy { sources, .. } = &mut job.kind {
            *sources = vec![VfsPath::local("/source.json")];
        }
        let done = h.run(job).await;
        assert_eq!(done.state, JobState::Completed, "{done:?}");
        assert_eq!(done.progress.bytes_done, 32 * 1024);
        assert_eq!(target.copies.load(Ordering::SeqCst), 1);
        assert_eq!(target.publications.load(Ordering::SeqCst), 0);
        assert_eq!(target.verified.load(Ordering::SeqCst), verify);
        assert_eq!(
            read(&target.fs, "/source.json").await,
            payload(32 * 1024, 3)
        );
        assert_eq!(
            read(&target.fs, "/target/source.json").await,
            payload(32 * 1024, 3)
        );
        assert!(
            target
                .fs
                .stat(Path::new("/target/.source.json.ecpart"))
                .await
                .is_err()
        );
    }
}

#[tokio::test]
async fn direct_jobs_run_together_and_cancelling_one_keeps_the_other() {
    let (h, target) = setup().await;
    target.direct.store(true, Ordering::SeqCst);
    target.hold.store(true, Ordering::SeqCst);
    let mut jobs = Vec::new();
    for (path, bytes) in [
        ("/big", payload(128 * 1024, 7)),
        ("/small", payload(1024, 9)),
    ] {
        write(&target.fs, path, &bytes).await;
        let mut spec = spec(false);
        if let JobKind::Copy { sources, .. } = &mut spec.kind {
            *sources = vec![VfsPath::local(path)];
        }
        jobs.push(h.queue.submit_into(spec, None, rc_ops::AT_ONCE).unwrap().id);
    }
    tokio::time::timeout(Duration::from_secs(3), async {
        while target.copies.load(Ordering::SeqCst) < 2 {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    h.queue.cancel(jobs[0]).unwrap();
    assert_eq!(h.finish(jobs[0]).await.state, JobState::Cancelled);
    target.hold.store(false, Ordering::SeqCst);
    assert_eq!(h.finish(jobs[1]).await.state, JobState::Completed);
    assert!(target.fs.stat(Path::new("/target/big")).await.is_err());
    assert_eq!(read(&target.fs, "/target/small").await, payload(1024, 9));
    assert_eq!(read(&target.fs, "/big").await, payload(128 * 1024, 7));
}

#[tokio::test]
async fn direct_creation_race_keeps_the_foreign_file() {
    let (h, target) = setup().await;
    target.direct.store(true, Ordering::SeqCst);
    target.race.store(true, Ordering::SeqCst);
    write(&target.fs, "/source.json", b"ours").await;
    let mut spec = spec(false);
    if let JobKind::Copy { sources, .. } = &mut spec.kind {
        *sources = vec![VfsPath::local("/source.json")];
    }
    let done = h.run(spec).await;
    assert_eq!(done.state, JobState::Completed, "{done:?}");
    assert_eq!(
        read(&target.fs, "/target/source.json").await,
        b"raced target"
    );
    assert_eq!(read(&target.fs, "/source.json").await, b"ours");
}

#[tokio::test]
async fn known_volume_overwrite_still_stages_and_retains_verification() {
    for verify in [false, true] {
        let (h, target) = setup().await;
        target.direct.store(true, Ordering::SeqCst);
        write(&target.fs, "/source.json", b"new data").await;
        write(&target.fs, "/target/source.json", b"old data").await;
        let mut job = spec(verify);
        job.options.on_conflict = Some(ConflictChoice::Overwrite);
        if let JobKind::Copy { sources, .. } = &mut job.kind {
            *sources = vec![VfsPath::local("/source.json")];
        }
        let done = h.run(job).await;
        assert_eq!(done.state, JobState::Completed, "{done:?}");
        assert_eq!(target.copies.load(Ordering::SeqCst), 1);
        assert_eq!(target.publications.load(Ordering::SeqCst), 0);
        assert_eq!(target.verified.load(Ordering::SeqCst), verify);
        assert_eq!(read(&target.fs, "/target/source.json").await, b"new data");
        assert_eq!(read(&target.fs, "/source.json").await, b"new data");
        assert_eq!(target.fs.list(Path::new("/target")).await.unwrap().len(), 1);
    }
}

#[tokio::test]
async fn local_move_on_a_direct_copy_volume_never_silently_streams_on_unsupported() {
    for directory in [true, false] {
        let (h, volume) = setup().await;
        volume.direct.store(true, Ordering::SeqCst);
        let file = if directory { "/folder/item" } else { "/item" };
        write(&volume.fs, file, b"keep").await;
        let mut job = spec(false);
        job.kind = JobKind::Move {
            sources: vec![VfsPath::local(if directory { "/folder" } else { "/item" })],
            target: VfsPath::local("/target"),
        };
        let done = h.run(job).await;
        assert_eq!(done.state, JobState::Failed, "{done:?}");
        assert_eq!(volume.copies.load(Ordering::SeqCst), 0);
        assert_eq!(read(&volume.fs, file).await, b"keep");
        assert!(
            volume
                .fs
                .stat(Path::new(&format!("/target{file}")))
                .await
                .is_err()
        );
    }
}

#[tokio::test]
async fn same_volume_overwrite_moves_before_considering_direct_copy() {
    let (h, volume) = setup().await;
    volume.direct.store(true, Ordering::SeqCst);
    write(&volume.fs, "/item", b"new").await;
    write(&volume.fs, "/target/item", b"old").await;
    let mut job = spec(false);
    job.kind = JobKind::Move {
        sources: vec![VfsPath::local("/item")],
        target: VfsPath::local("/target"),
    };
    job.options.on_conflict = Some(ConflictChoice::Overwrite);
    let done = h.run(job).await;
    assert_eq!(done.state, JobState::Completed, "{done:?}");
    assert_eq!(volume.copies.load(Ordering::SeqCst), 0);
    assert_eq!(read(&volume.fs, "/target/item").await, b"new");
    assert!(volume.fs.stat(Path::new("/item")).await.is_err());
}
