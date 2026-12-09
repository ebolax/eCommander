use std::{
    fs,
    os::{darwin::fs::FileTimesExt, unix::fs::PermissionsExt},
    path::Path,
    sync::Arc,
    time::{Duration, SystemTime},
};

use crate::{
    Backend, ConflictChoice, ErrorPolicy, JobKind, JobOptions, JobSpec, JobState, Queue,
    QueueConfig,
};
use async_trait::async_trait;
use rc_vfs::{BackendId, LocalFs, Vfs, VfsError, VfsPath};

fn at(seconds: u64) -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_secs(seconds)
}

fn file(path: &Path, bytes: &[u8], created: SystemTime, modified: SystemTime) {
    fs::write(path, bytes).unwrap();
    fs::set_times(
        path,
        fs::FileTimes::new()
            .set_created(created)
            .set_modified(modified),
    )
    .unwrap();
}

async fn overwrite(
    queue: &Queue,
    source: &Path,
    destination: &Path,
    keep_attributes: bool,
) -> crate::JobState {
    let job = queue
        .submit(JobSpec {
            kind: JobKind::Copy {
                sources: vec![VfsPath::local(source)],
                target: VfsPath::local(destination),
            },
            options: JobOptions {
                keep_attributes,
                on_conflict: Some(ConflictChoice::Overwrite),
                on_error: ErrorPolicy::Cancel,
                ..JobOptions::default()
            },
        })
        .unwrap();
    tokio::time::timeout(Duration::from_secs(10), queue.wait(job.id))
        .await
        .unwrap()
        .unwrap()
        .state
}

#[tokio::test]
async fn overwrite_keeps_target_created_with_and_without_source_metadata() {
    let root = tempfile::tempdir().unwrap();
    let source = root.path().join("file.txt");
    let source_created = at(1_300_000_000);
    let source_modified = at(1_600_000_000);
    file(&source, b"replacement", source_created, source_modified);
    fs::set_permissions(&source, fs::Permissions::from_mode(0o700)).unwrap();
    let queue = Queue::new(QueueConfig::default(), Arc::new(|_| {}));
    queue.register(BackendId::Local, Backend::new(Arc::new(LocalFs)));
    // Include a target born after the source mtime: applying mtime must not lower its birth time.
    for created in [at(1_400_000_000), at(1_650_000_000)] {
        for keep in [false, true] {
            let destination = root.path().join(format!("target-{created:?}-{keep}"));
            fs::create_dir(&destination).unwrap();
            let target = destination.join("file.txt");
            file(&target, b"old contents", created, at(1_700_000_000));
            assert_eq!(fs::metadata(&target).unwrap().created().unwrap(), created);
            let started = SystemTime::now();
            assert_eq!(
                overwrite(&queue, &source, &destination, keep).await,
                JobState::Completed
            );
            let metadata = fs::metadata(&target).unwrap();
            assert_eq!(metadata.created().unwrap(), created);
            if keep {
                assert_eq!(metadata.modified().unwrap(), source_modified);
                assert_eq!(metadata.permissions().mode() & 0o777, 0o700);
            } else {
                assert!(metadata.modified().unwrap() >= started);
                assert_eq!(metadata.permissions().mode() & 0o111, 0);
            }
            assert_eq!(fs::read(&target).unwrap(), b"replacement");
        }
    }
    assert_eq!(
        fs::metadata(&source).unwrap().created().unwrap(),
        source_created
    );
    assert_eq!(
        fs::metadata(&source).unwrap().modified().unwrap(),
        source_modified
    );
}

#[tokio::test]
async fn fresh_copy_keeps_new_creation_time_even_when_source_mtime_is_preserved() {
    let root = tempfile::tempdir().unwrap();
    let source = root.path().join("file.txt");
    file(&source, b"copy", at(1_300_000_000), at(1_600_000_000));
    let queue = Queue::new(QueueConfig::default(), Arc::new(|_| {}));
    queue.register(BackendId::Local, Backend::new(Arc::new(LocalFs)));
    for keep in [false, true] {
        let destination = root.path().join(format!("fresh-{keep}"));
        let started = SystemTime::now();
        assert_eq!(
            overwrite(&queue, &source, &destination, keep).await,
            JobState::Completed
        );
        let metadata = fs::metadata(destination.join("file.txt")).unwrap();
        assert!(metadata.created().unwrap() >= started);
        if keep {
            assert_eq!(metadata.modified().unwrap(), at(1_600_000_000));
        } else {
            assert!(metadata.modified().unwrap() >= started);
        }
    }
}

struct RefuseCreated;
#[async_trait]
impl rc_vfs::testing::Forward for RefuseCreated {
    fn inner(&self) -> &dyn Vfs {
        &LocalFs
    }
    async fn preserve_created(&self, original: &Path, _: &Path) -> rc_vfs::Result<()> {
        Err(VfsError::from_io(
            std::io::Error::from(std::io::ErrorKind::PermissionDenied),
            original,
        ))
    }
}

#[tokio::test]
async fn creation_time_failure_keeps_original_file_intact() {
    let root = tempfile::tempdir().unwrap();
    let source = root.path().join("file.txt");
    file(
        &source,
        b"replacement",
        at(1_300_000_000),
        at(1_600_000_000),
    );
    let destination = root.path().join("target");
    fs::create_dir(&destination).unwrap();
    let target = destination.join("file.txt");
    file(&target, b"original", at(1_400_000_000), at(1_700_000_000));
    let queue = Queue::new(QueueConfig::default(), Arc::new(|_| {}));
    queue.register(BackendId::Local, Backend::new(Arc::new(RefuseCreated)));
    assert_eq!(
        overwrite(&queue, &source, &destination, true).await,
        JobState::Failed
    );
    assert_eq!(fs::read(&target).unwrap(), b"original");
    let metadata = fs::metadata(&target).unwrap();
    assert_eq!(metadata.created().unwrap(), at(1_400_000_000));
    assert_eq!(metadata.modified().unwrap(), at(1_700_000_000));
}
