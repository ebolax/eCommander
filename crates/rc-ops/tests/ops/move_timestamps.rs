//! Local move overwrites retain the old target's birth time through staged publication.

use std::{
    fs,
    os::{darwin::fs::FileTimesExt, unix::fs::MetadataExt},
    path::Path,
    sync::Arc,
    time::{Duration, SystemTime},
};

use async_trait::async_trait;
use rc_ops::{
    Backend, ConflictChoice, ErrorPolicy, JobChange, JobKind, JobOptions, JobSpec, JobState,
};
use rc_vfs::{BackendId, LocalFs, Vfs, VfsError, VfsPath};

use crate::support::{Harness, payload};

fn old_time(seconds: u64) -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_secs(seconds)
}

fn dated_file(path: &Path, bytes: &[u8], birth: SystemTime) {
    fs::write(path, bytes).expect("write");
    fs::set_times(
        path,
        fs::FileTimes::new().set_created(birth).set_modified(birth),
    )
    .expect("dates");
}

fn moving(source: &Path, target: &Path, keep: bool, verify: bool) -> JobSpec {
    JobSpec {
        kind: JobKind::Move {
            sources: vec![VfsPath::local(source)],
            target: VfsPath::local(target),
        },
        options: JobOptions {
            keep_attributes: keep,
            verify,
            on_conflict: Some(ConflictChoice::Overwrite),
            on_error: ErrorPolicy::Skip,
            ..JobOptions::default()
        },
    }
}

#[tokio::test]
async fn overwriting_moves_keep_target_birth_time_for_files_and_merged_folders() {
    let root = tempfile::tempdir().expect("root");
    let harness = Harness::start();
    harness.local();
    let source_birth = old_time(1_500_000_000);
    let target_birth = old_time(1_600_000_000);
    for size in [32, 2 << 20] {
        for keep in [false, true] {
            for verify in [false, true] {
                for folder in [false, true] {
                    let case = root.path().join(format!("{size}-{keep}-{verify}-{folder}"));
                    let src = case.join("src");
                    let dst = case.join("dst");
                    fs::create_dir_all(&src).expect("src");
                    fs::create_dir(&dst).expect("dst");
                    let (source, target) = if folder {
                        fs::create_dir(src.join("nested")).expect("source folder");
                        fs::create_dir(dst.join("nested")).expect("target folder");
                        (src.join("nested/file"), dst.join("nested/file"))
                    } else {
                        (src.join("file"), dst.join("file"))
                    };
                    let bytes = payload(size, 7);
                    dated_file(&source, &bytes, source_birth);
                    dated_file(&target, b"old", target_birth);
                    let selected = if folder {
                        src.join("nested")
                    } else {
                        source.clone()
                    };
                    let done = harness.run(moving(&selected, &dst, keep, verify)).await;
                    assert_eq!(done.state, JobState::Completed, "{done:?}");
                    assert!(done.failures.is_empty(), "{done:?}");
                    assert!(!selected.exists(), "successful move removes its source");
                    let metadata = fs::metadata(&target).expect("target");
                    assert_eq!(metadata.created().expect("birth time"), target_birth);
                    if keep {
                        assert_eq!(metadata.modified().expect("mtime"), source_birth);
                    }
                    assert_eq!(fs::read(&target).expect("content"), bytes);
                    assert_eq!(
                        fs::read_dir(target.parent().expect("parent"))
                            .expect("list")
                            .count(),
                        1
                    );
                }
            }
        }
    }
}

struct RefuseBirthTime(LocalFs);

#[async_trait]
impl rc_vfs::testing::Forward for RefuseBirthTime {
    fn inner(&self) -> &dyn Vfs {
        &self.0
    }

    async fn preserve_created(&self, _original: &Path, replacement: &Path) -> rc_vfs::Result<()> {
        Err(VfsError::Io {
            path: replacement.into(),
            source: std::io::Error::other("creation time refused"),
        })
    }
}

#[tokio::test]
async fn refused_creation_time_keeps_source_and_old_target_unchanged() {
    let root = tempfile::tempdir().expect("root");
    let source = root.path().join("file");
    let dst = root.path().join("dst");
    fs::create_dir(&dst).expect("dir");
    let target = dst.join("file");
    let source_birth = old_time(1_500_000_000);
    let target_birth = old_time(1_600_000_000);
    let harness = Harness::start();
    harness.queue.register(
        BackendId::Local,
        Backend::new(Arc::new(RefuseBirthTime(LocalFs::new()))),
    );
    for size in [32, 2 << 20] {
        let bytes = payload(size, 9);
        dated_file(&source, &bytes, source_birth);
        dated_file(&target, b"old", target_birth);
        let source_inode = fs::metadata(&source).expect("source").ino();
        let target_inode = fs::metadata(&target).expect("target").ino();
        let done = harness.run(moving(&source, &dst, true, false)).await;
        assert_eq!(done.failures.len(), 1, "{done:?}");
        for (path, birth, inode, contents) in [
            (&source, source_birth, source_inode, bytes.as_slice()),
            (&target, target_birth, target_inode, b"old".as_slice()),
        ] {
            let metadata = fs::metadata(path).expect("unchanged file");
            assert_eq!(metadata.created().expect("birth"), birth);
            assert_eq!(metadata.modified().expect("modified"), birth);
            assert_eq!(metadata.ino(), inode);
            assert_eq!(fs::read(path).expect("contents"), contents);
        }
        assert_eq!(fs::read_dir(&dst).expect("list").count(), 1);
    }
}

#[tokio::test]
async fn cancelling_move_before_publication_keeps_both_original_files() {
    let root = tempfile::tempdir().expect("root");
    let source = root.path().join("file");
    let dst = root.path().join("dst");
    fs::create_dir(&dst).expect("dir");
    let target = dst.join("file");
    let source_birth = old_time(1_500_000_000);
    let target_birth = old_time(1_600_000_000);
    let bytes = payload(2 << 20, 3);
    dated_file(&source, &bytes, source_birth);
    dated_file(&target, b"old", target_birth);
    let harness = Harness::start();
    harness.local();
    let mut cancelled = false;
    harness.on_event(move |queue, event| {
        if !cancelled
            && let JobChange::Progress { progress } = &event.change
            && progress.bytes_done > 0
        {
            cancelled = true;
            queue.cancel(event.job).expect("cancel");
        }
    });
    let done = harness.run(moving(&source, &dst, true, false)).await;
    assert_eq!(done.state, JobState::Cancelled, "{done:?}");
    assert_eq!(fs::read(&source).expect("source"), bytes);
    assert_eq!(fs::read(&target).expect("target"), b"old");
    assert_eq!(
        fs::metadata(&source)
            .expect("source")
            .created()
            .expect("birth"),
        source_birth
    );
    assert_eq!(
        fs::metadata(&target)
            .expect("target")
            .created()
            .expect("birth"),
        target_birth
    );
    assert_eq!(fs::read_dir(&dst).expect("list").count(), 1);
}
