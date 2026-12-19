use std::{
    io::ErrorKind,
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
};

use async_trait::async_trait;
use rc_vfs::{BackendId, Entry, LocalFs, Vfs, VfsPath};

use crate::{Backend, JobKind, JobOptions, JobSpec, JobState, Queue, QueueConfig};

struct Observed {
    lists: Arc<AtomicUsize>,
    directory_error: Option<ErrorKind>,
}

#[async_trait]
impl rc_vfs::testing::Forward for Observed {
    fn inner(&self) -> &dyn Vfs {
        &LocalFs
    }

    async fn list(&self, dir: &Path) -> rc_vfs::Result<Vec<Entry>> {
        self.lists.fetch_add(1, Ordering::Relaxed);
        LocalFs.list(dir).await
    }

    async fn rename(&self, from: &Path, to: &Path) -> rc_vfs::Result<()> {
        if let Some(kind) = self.directory_error.filter(|_| from.is_dir()) {
            return Err(rc_vfs::VfsError::from_io(kind.into(), from));
        }
        LocalFs.rename_no_replace(from, to).await
    }
}

async fn move_tree(merge: bool, cross_volume: bool, renamed: bool) {
    let root = tempfile::tempdir().unwrap();
    let src = root.path().join("tree");
    let out = root.path().join("out");
    let dest = out.join(if renamed { "renamed" } else { "tree" });
    std::fs::create_dir_all(src.join("sub")).unwrap();
    std::fs::write(src.join("sub/file"), b"kept").unwrap();
    if merge {
        std::fs::create_dir_all(&dest).unwrap();
        std::fs::write(dest.join("existing"), b"old").unwrap();
    }
    let lists = Arc::new(AtomicUsize::new(0));
    let queue = Queue::new(QueueConfig::default(), Arc::new(|_| {}));
    queue.register(
        BackendId::Local,
        Backend::new(Arc::new(Observed {
            lists: lists.clone(),
            directory_error: cross_volume.then_some(ErrorKind::CrossesDevices),
        })),
    );
    let kind = if renamed {
        JobKind::MoveAs {
            source: VfsPath::local(&src),
            target: VfsPath::local(&dest),
        }
    } else {
        JobKind::Move {
            sources: vec![VfsPath::local(&src)],
            target: VfsPath::local(&out),
        }
    };
    let job = queue
        .submit(JobSpec {
            kind,
            options: JobOptions::default(),
        })
        .unwrap();
    let done = tokio::time::timeout(std::time::Duration::from_secs(10), queue.wait(job.id))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(done.state, JobState::Completed, "{done:?}");
    assert!(!src.exists());
    assert_eq!(std::fs::read(dest.join("sub/file")).unwrap(), b"kept");
    if merge || cross_volume {
        assert!(
            lists.load(Ordering::Relaxed) > 0,
            "fallback must plan the tree"
        );
    } else {
        assert_eq!(
            lists.load(Ordering::Relaxed),
            0,
            "whole-directory move must not list descendants"
        );
        assert_eq!(done.progress.files_total, 1);
        assert_eq!(done.progress.files_done, 1);
    }
    if merge {
        assert_eq!(std::fs::read(dest.join("existing")).unwrap(), b"old");
    }
}

#[tokio::test]
async fn free_directory_moves_without_listing_descendants() {
    move_tree(false, false, false).await;
}

#[tokio::test]
async fn renamed_directory_moves_without_listing_descendants() {
    move_tree(false, false, true).await;
}

#[tokio::test]
async fn existing_directory_still_merges_and_keeps_existing_files() {
    move_tree(true, false, false).await;
}

#[tokio::test]
async fn cross_volume_directory_still_copies_before_removing_source() {
    move_tree(false, true, false).await;
}

#[tokio::test]
async fn local_overwrite_moves_rename_the_source_file_instead_of_copying_it() {
    use std::os::unix::fs::MetadataExt;
    for keep in [false, true] {
        for verify in [false, true] {
            let root = tempfile::tempdir().unwrap();
            let source = root.path().join("file");
            let out = root.path().join("out");
            std::fs::create_dir(&out).unwrap();
            std::fs::write(&source, b"replacement").unwrap();
            std::fs::write(out.join("file"), b"old target").unwrap();
            let source_inode = std::fs::metadata(&source).unwrap().ino();
            let queue = Queue::new(QueueConfig::default(), Arc::new(|_| {}));
            queue.register(BackendId::Local, Backend::new(Arc::new(LocalFs)));
            let job = queue
                .submit(JobSpec {
                    kind: JobKind::Move {
                        sources: vec![VfsPath::local(&source)],
                        target: VfsPath::local(&out),
                    },
                    options: JobOptions {
                        keep_attributes: keep,
                        verify,
                        on_conflict: Some(crate::ConflictChoice::Overwrite),
                        on_error: crate::ErrorPolicy::Cancel,
                        ..Default::default()
                    },
                })
                .unwrap();
            let done = queue.wait(job.id).await.unwrap();
            assert_eq!(done.state, JobState::Completed, "{done:?}");
            assert!(done.failures.is_empty());
            assert!(!source.exists());
            assert_eq!(
                std::fs::metadata(out.join("file")).unwrap().ino(),
                source_inode
            );
            assert_eq!(std::fs::read(out.join("file")).unwrap(), b"replacement");
        }
    }
}

#[tokio::test]
async fn inline_rename_never_walks_or_merges_even_when_rename_fails() {
    for (directory_error, taken) in [
        (None, false),
        (Some(ErrorKind::Unsupported), false),
        (Some(ErrorKind::CrossesDevices), false),
        (None, true),
    ] {
        let root = tempfile::tempdir().unwrap();
        let source = root.path().join("old");
        let target = root.path().join("new");
        std::fs::create_dir_all(source.join("nested")).unwrap();
        std::fs::write(source.join("nested/data"), b"keep").unwrap();
        if taken {
            std::fs::create_dir(&target).unwrap();
        }
        let lists = Arc::new(AtomicUsize::new(0));
        let queue = Queue::new(QueueConfig::default(), Arc::new(|_| {}));
        queue.register(
            BackendId::Local,
            Backend::new(Arc::new(Observed {
                lists: lists.clone(),
                directory_error,
            })),
        );
        let job = queue
            .submit(JobSpec {
                kind: JobKind::MoveAs {
                    source: VfsPath::local(&source),
                    target: VfsPath::local(&target),
                },
                options: JobOptions {
                    rename_only: true,
                    on_error: crate::ErrorPolicy::Cancel,
                    ..JobOptions::default()
                },
            })
            .unwrap();
        let done = tokio::time::timeout(std::time::Duration::from_secs(5), queue.wait(job.id))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(lists.load(Ordering::Relaxed), 0);
        if directory_error.is_some() || taken {
            assert_eq!(done.state, JobState::Failed);
            assert_eq!(std::fs::read(source.join("nested/data")).unwrap(), b"keep");
            assert_eq!(target.exists(), taken);
            assert!(!target.join("nested").exists());
        } else {
            assert_eq!(done.state, JobState::Completed);
            assert!(!source.exists());
            assert_eq!(std::fs::read(target.join("nested/data")).unwrap(), b"keep");
        }
    }
}

#[tokio::test]
async fn unsupported_local_move_does_not_walk_or_copy_a_tree() {
    let root = tempfile::tempdir().unwrap();
    let source = root.path().join("source");
    let out = root.path().join("out");
    std::fs::create_dir_all(&source).unwrap();
    std::fs::write(source.join("data"), b"kept").unwrap();
    let lists = Arc::new(AtomicUsize::new(0));
    let queue = Queue::new(QueueConfig::default(), Arc::new(|_| {}));
    queue.register(
        BackendId::Local,
        Backend::new(Arc::new(Observed {
            lists: lists.clone(),
            directory_error: Some(ErrorKind::Unsupported),
        })),
    );
    let job = queue
        .submit(JobSpec {
            kind: JobKind::Move {
                sources: vec![VfsPath::local(&source)],
                target: VfsPath::local(&out),
            },
            options: JobOptions {
                on_error: crate::ErrorPolicy::Cancel,
                ..Default::default()
            },
        })
        .unwrap();
    let done = queue.wait(job.id).await.unwrap();
    assert_eq!(done.state, JobState::Failed);
    assert_eq!(lists.load(Ordering::Relaxed), 0);
    assert_eq!(std::fs::read(source.join("data")).unwrap(), b"kept");
    assert!(!out.join("source").exists());
}
