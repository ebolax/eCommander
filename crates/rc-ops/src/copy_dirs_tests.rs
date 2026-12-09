use std::{
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

use async_trait::async_trait;
use rc_vfs::{BackendId, LocalFs, Vfs, VfsError, VfsPath};

use crate::{Backend, ConflictChoice, JobKind, JobOptions, JobSpec, JobState, Queue, QueueConfig};

async fn copy(queue: &Queue, sources: Vec<VfsPath>, target: &Path) {
    let job = queue
        .submit(JobSpec {
            kind: JobKind::Copy {
                sources,
                target: VfsPath::local(target),
            },
            options: JobOptions {
                on_conflict: Some(ConflictChoice::Rename),
                ..JobOptions::default()
            },
        })
        .unwrap();
    let done = tokio::time::timeout(std::time::Duration::from_secs(10), queue.wait(job.id))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(done.state, JobState::Completed, "{done:?}");
    assert!(done.failures.is_empty(), "{done:?}");
}

#[tokio::test]
async fn same_folder_copy_duplicates_whole_trees_and_empty_directories_repeatedly() {
    let root = tempfile::tempdir().unwrap();
    let source = root.path().join("project.v1");
    std::fs::create_dir_all(source.join("sub/empty")).unwrap();
    std::fs::create_dir(root.path().join("empty")).unwrap();
    std::fs::write(source.join("sub/file.txt"), b"nested").unwrap();
    std::fs::write(source.join("top.txt"), b"top").unwrap();
    std::fs::write(root.path().join("single.txt"), b"single").unwrap();
    // Both files and directories can occupy the next numbered name.
    std::fs::write(root.path().join("project.v1 (2)"), b"occupied").unwrap();
    let queue = Queue::new(QueueConfig::default(), Arc::new(|_| {}));
    queue.register(BackendId::Local, Backend::new(Arc::new(LocalFs)));
    for n in [3, 4] {
        copy(
            &queue,
            vec![
                VfsPath::local(&source),
                VfsPath::local(root.path().join("empty")),
                VfsPath::local(root.path().join("single.txt")),
            ],
            root.path(),
        )
        .await;
        let duplicate = root.path().join(format!("project.v1 ({n})"));
        assert_eq!(
            std::fs::read(duplicate.join("sub/file.txt")).unwrap(),
            b"nested"
        );
        assert_eq!(std::fs::read(duplicate.join("top.txt")).unwrap(), b"top");
        assert!(duplicate.join("sub/empty").is_dir());
        assert!(root.path().join(format!("empty ({})", n - 1)).is_dir());
        assert_eq!(
            std::fs::read(root.path().join(format!("single ({}).txt", n - 1))).unwrap(),
            b"single"
        );
    }
    assert_eq!(
        std::fs::read(root.path().join("project.v1 (2)")).unwrap(),
        b"occupied"
    );
    assert_eq!(
        std::fs::read(source.join("sub/file.txt")).unwrap(),
        b"nested"
    );
    assert_eq!(
        std::fs::read_dir(source.join("sub")).unwrap().count(),
        2,
        "no duplicates inside the original"
    );
}

struct Contended {
    taken: AtomicBool,
}

#[async_trait]
impl rc_vfs::testing::Forward for Contended {
    fn inner(&self) -> &dyn Vfs {
        &LocalFs
    }
    async fn mkdir(&self, path: &Path, recursive: bool) -> rc_vfs::Result<()> {
        if path.file_name().is_some_and(|name| name == "folder (2)")
            && !self.taken.swap(true, Ordering::Relaxed)
        {
            LocalFs.mkdir(path, false).await?;
            std::fs::write(path.join("kept"), b"other process").unwrap();
            return Err(VfsError::AlreadyExists {
                path: path.to_path_buf(),
            });
        }
        LocalFs.mkdir(path, recursive).await
    }
}

#[tokio::test]
async fn a_directory_name_taken_concurrently_is_not_merged_into() {
    let root = tempfile::tempdir().unwrap();
    let source = root.path().join("folder");
    std::fs::create_dir(&source).unwrap();
    std::fs::write(source.join("file"), b"source").unwrap();
    let queue = Queue::new(QueueConfig::default(), Arc::new(|_| {}));
    queue.register(
        BackendId::Local,
        Backend::new(Arc::new(Contended {
            taken: AtomicBool::new(false),
        })),
    );
    copy(&queue, vec![VfsPath::local(&source)], root.path()).await;
    assert_eq!(
        std::fs::read(root.path().join("folder (2)/kept")).unwrap(),
        b"other process"
    );
    assert!(!root.path().join("folder (2)/file").exists());
    assert_eq!(
        std::fs::read(root.path().join("folder (3)/file")).unwrap(),
        b"source"
    );
}

#[tokio::test]
async fn local_copy_respects_keep_timestamps_and_permissions_switch() {
    use std::{
        fs,
        os::unix::fs::PermissionsExt,
        time::{Duration, SystemTime},
    };
    let root = tempfile::tempdir().unwrap();
    let source = root.path().join("old.txt");
    fs::write(&source, b"copy test").unwrap();
    let modified = SystemTime::UNIX_EPOCH + Duration::from_secs(1_500_000_000);
    fs::set_times(&source, fs::FileTimes::new().set_modified(modified)).unwrap();
    fs::set_permissions(&source, fs::Permissions::from_mode(0o700)).unwrap();
    let original = fs::metadata(&source).unwrap();
    let queue = Queue::new(QueueConfig::default(), Arc::new(|_| {}));
    queue.register(BackendId::Local, Backend::new(Arc::new(LocalFs)));
    for keep_attributes in [false, true] {
        let destination = root
            .path()
            .join(if keep_attributes { "keep" } else { "fresh" });
        let job = queue
            .submit(JobSpec {
                kind: JobKind::Copy {
                    sources: vec![VfsPath::local(&source)],
                    target: VfsPath::local(&destination),
                },
                options: JobOptions {
                    keep_attributes,
                    ..JobOptions::default()
                },
            })
            .unwrap();
        let done = tokio::time::timeout(Duration::from_secs(10), queue.wait(job.id))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(done.state, JobState::Completed, "{done:?}");
        let copied = fs::metadata(destination.join("old.txt")).unwrap();
        eprintln!(
            "keep={keep_attributes}: source created={:?}, modified={:?}; target created={:?}, modified={:?}",
            original.created(),
            original.modified(),
            copied.created(),
            copied.modified()
        );
        if keep_attributes {
            assert_eq!(copied.modified().unwrap(), modified);
            assert_eq!(copied.permissions().mode() & 0o777, 0o700);
        } else {
            assert_ne!(copied.modified().unwrap(), modified);
            assert_eq!(copied.permissions().mode() & 0o111, 0);
        }
        assert_eq!(fs::read(destination.join("old.txt")).unwrap(), b"copy test");
    }
}
