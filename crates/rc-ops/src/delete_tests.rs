use std::{
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
};

use async_trait::async_trait;
use rc_vfs::{BackendId, Entry, MemoryFs, Vfs, VfsPath};

use crate::{
    Backend, DeleteMode, JobKind, JobOptions, JobSpec, JobState, OpsError, Queue, QueueConfig,
    Trash,
};

struct NoListing(MemoryFs);

#[async_trait]
impl rc_vfs::testing::Forward for NoListing {
    fn inner(&self) -> &dyn Vfs {
        &self.0
    }
    async fn list(&self, _: &Path) -> rc_vfs::Result<Vec<Entry>> {
        panic!("Trash must not enumerate descendants, even if a directory is unreadable")
    }
}

struct Bin {
    fs: MemoryFs,
    calls: Arc<AtomicUsize>,
}

#[async_trait]
impl Trash for Bin {
    async fn trash(&self, path: &Path) -> Result<(), OpsError> {
        self.calls.fetch_add(1, Ordering::Relaxed);
        self.fs
            .rename(path, &Path::new("/.bin").join(path.file_name().unwrap()))
            .await?;
        Ok(())
    }
}

#[tokio::test]
async fn trash_moves_an_unlistable_tree_whole_and_counts_selected_entries() {
    let fs = MemoryFs::new();
    fs.mkdir(Path::new("/tree/sub"), true).await.unwrap();
    fs.mkdir(Path::new("/.bin"), true).await.unwrap();
    let calls = Arc::new(AtomicUsize::new(0));
    let queue = Queue::new(QueueConfig::default(), Arc::new(|_| {}));
    queue.register(
        BackendId::Memory(1),
        Backend::new(Arc::new(NoListing(fs.clone()))).with_trash(Some(Arc::new(Bin {
            fs: fs.clone(),
            calls: calls.clone(),
        }))),
    );
    let job = queue
        .submit(JobSpec {
            kind: JobKind::Delete {
                sources: vec![VfsPath {
                    backend: BackendId::Memory(1),
                    path: "/tree".into(),
                }],
                mode: DeleteMode::Trash,
            },
            options: JobOptions::default(),
        })
        .unwrap();
    let done = queue.wait(job.id).await.unwrap();
    assert_eq!(done.state, JobState::Completed, "{done:?}");
    assert_eq!(calls.load(Ordering::Relaxed), 1);
    assert!(fs.stat(Path::new("/.bin/tree/sub")).await.is_ok());
    assert!(fs.stat(Path::new("/tree")).await.is_err());
    assert_eq!(done.progress.files_total, 1);
    assert_eq!(done.progress.files_done, 1);
}

struct CancelledAuthorization;
#[async_trait]
impl Trash for CancelledAuthorization {
    async fn trash(&self, path: &Path) -> Result<(), OpsError> {
        Err(rc_vfs::VfsError::Cancelled { path: path.into() }.into())
    }
}

#[tokio::test]
async fn cancelled_authorization_stops_without_an_error_question_or_deletion() {
    let fs = MemoryFs::new();
    fs.mkdir(Path::new("/protected"), false).await.unwrap();
    let queue = Queue::new(QueueConfig::default(), Arc::new(|_| {}));
    queue.register(
        BackendId::Memory(1),
        Backend::new(Arc::new(fs.clone())).with_trash(Some(Arc::new(CancelledAuthorization))),
    );
    let job = queue
        .submit(JobSpec {
            kind: JobKind::Delete {
                sources: vec![VfsPath {
                    backend: BackendId::Memory(1),
                    path: "/protected".into(),
                }],
                mode: DeleteMode::Trash,
            },
            options: JobOptions::default(),
        })
        .unwrap();
    let done = tokio::time::timeout(std::time::Duration::from_secs(2), queue.wait(job.id))
        .await
        .expect("cancel must not wait for an error question")
        .unwrap();
    assert_eq!(done.state, JobState::Cancelled);
    assert!(fs.stat(Path::new("/protected")).await.is_ok());
}

// Simulate the filesystem unlinking a sidecar after the recursive plan was listed.
struct PairedRemoval {
    fs: rc_vfs::LocalFs,
    deny: bool,
}

#[async_trait]
impl rc_vfs::testing::Forward for PairedRemoval {
    fn inner(&self) -> &dyn Vfs {
        &self.fs
    }

    async fn remove_file(&self, path: &Path) -> rc_vfs::Result<()> {
        if self.deny && path.ends_with("._tokenizer_config.bok") {
            return Err(rc_vfs::VfsError::PermissionDenied { path: path.into() });
        }
        self.fs.remove_file(path).await?;
        if !self.deny && path.ends_with("tokenizer_config.bok") {
            self.fs
                .remove_file(&path.with_file_name("._tokenizer_config.bok"))
                .await?;
        }
        Ok(())
    }

    async fn remove_dir(&self, path: &Path, recursive: bool) -> rc_vfs::Result<()> {
        self.fs.remove_dir(path, recursive).await?;
        if path.ends_with("nested") {
            self.fs
                .remove_file(&path.with_file_name("._nested"))
                .await?;
        }
        Ok(())
    }
}

#[tokio::test]
async fn apple_double_removal_in_a_folder_delete_is_local_and_only_accepts_missing_sidecars() {
    for (backend, deny) in [
        (BackendId::Local, false),
        (BackendId::Local, true),
        (BackendId::Memory(1), false),
    ] {
        let root = tempfile::tempdir().unwrap();
        let folder = root.path().join("tree");
        std::fs::create_dir_all(folder.join("nested")).unwrap();
        for file in [
            "nested/tokenizer_config.bok",
            "nested/._tokenizer_config.bok",
            "._nested",
            "._standalone",
        ] {
            std::fs::write(folder.join(file), b"test").unwrap();
        }
        let queue = Queue::new(QueueConfig::default(), Arc::new(|_| {}));
        queue.register(
            backend.clone(),
            Backend::new(Arc::new(PairedRemoval {
                fs: rc_vfs::LocalFs::new(),
                deny,
            })),
        );
        let job = queue
            .submit(JobSpec {
                kind: JobKind::Delete {
                    sources: vec![VfsPath {
                        backend: backend.clone(),
                        path: folder.clone(),
                    }],
                    mode: DeleteMode::Permanent,
                },
                options: JobOptions {
                    on_error: crate::ErrorPolicy::Skip,
                    ..Default::default()
                },
            })
            .unwrap();
        let done = queue.wait(job.id).await.unwrap();
        assert_eq!(done.state, JobState::Completed);
        assert_eq!(done.progress.files_done, 4);
        assert!(!folder.join("._standalone").exists());
        if backend == BackendId::Local && !deny {
            assert!(done.failures.is_empty(), "{:?}", done.failures);
            assert_eq!(done.skipped, 0);
            assert!(!folder.exists());
        } else {
            assert_eq!(done.failures.len(), 1);
            assert_eq!(
                done.failures[0].code,
                if deny {
                    "permission_denied"
                } else {
                    "not_found"
                }
            );
            assert!(folder.join("nested").is_dir());
        }
    }
}
