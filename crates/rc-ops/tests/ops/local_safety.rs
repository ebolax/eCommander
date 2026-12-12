//! Local copies must never delete a replacement or an unrelated temporary file.
use crate::support::Harness;
use async_trait::async_trait;
use rc_ops::{Backend, ErrorPolicy, JobKind, JobOptions, JobSpec, JobState};
use rc_vfs::{BackendId, Capabilities, LocalFs, Vfs, VfsPath, testing::Forward};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::Arc,
};

struct Disk {
    fs: LocalFs,
    replace: Option<PathBuf>,
}

#[async_trait]
impl Forward for Disk {
    fn inner(&self) -> &dyn Vfs {
        &self.fs
    }

    fn capabilities(&self) -> Capabilities {
        Capabilities {
            rename_across_dirs: false,
            ..self.fs.capabilities()
        }
    }

    async fn sync(&self, target: &Path) -> rc_vfs::Result<()> {
        self.fs.sync(target).await?;
        if let Some(path) = &self.replace {
            let modified = fs::metadata(path).unwrap().modified().unwrap();
            let other = path.with_extension("new");
            fs::write(&other, b"next").unwrap();
            fs::File::open(&other)
                .unwrap()
                .set_modified(modified)
                .unwrap();
            fs::rename(other, path).unwrap();
        }
        Ok(())
    }

    async fn remove_file(&self, path: &Path) -> rc_vfs::Result<()> {
        self.fs.remove_file(path).await?;
        if path.ends_with("!owner") {
            self.fs
                .remove_file(&path.with_file_name("._!owner"))
                .await?;
        }
        Ok(())
    }
}

fn moved(source: &Path, target: &Path) -> JobSpec {
    JobSpec {
        kind: JobKind::Move {
            sources: vec![VfsPath::local(source)],
            target: VfsPath::local(target),
        },
        options: JobOptions {
            on_error: ErrorPolicy::Skip,
            ..Default::default()
        },
    }
}

#[tokio::test]
async fn replacement_after_sync_survives_even_with_same_size_and_timestamp() {
    let root = tempfile::tempdir().unwrap();
    let source = root.path().join("file");
    let target = root.path().join("out");
    fs::write(&source, b"data").unwrap();
    let h = Harness::start();
    h.queue.register(
        BackendId::Local,
        Backend::new(Arc::new(Disk {
            fs: LocalFs::new(),
            replace: Some(source.clone()),
        })),
    );
    let result = h.run(moved(&source, &target)).await;
    assert_eq!(result.failures[0].code, "source_changed");
    assert_eq!(fs::read(source).unwrap(), b"next");
    assert_eq!(fs::read(target.join("file")).unwrap(), b"data");
}

#[tokio::test]
async fn move_accepts_a_companion_removed_by_the_volume_after_its_owner() {
    let root = tempfile::tempdir().unwrap();
    let source = root.path().join("folder");
    let target = root.path().join("out");
    fs::create_dir(&source).unwrap();
    for name in ["!owner", "._!owner", "._standalone"] {
        fs::write(source.join(name), b"data").unwrap();
    }
    let h = Harness::start();
    h.queue.register(
        BackendId::Local,
        Backend::new(Arc::new(Disk {
            fs: LocalFs::new(),
            replace: None,
        })),
    );
    let result = h.run(moved(&source, &target)).await;
    assert!(result.failures.is_empty(), "{result:?}");
    assert!(!source.exists());
    for name in ["!owner", "._standalone"] {
        assert_eq!(fs::read(target.join("folder").join(name)).unwrap(), b"data");
    }
}

#[tokio::test]
async fn foreign_part_survives_streaming_and_native_copies() {
    for verify in [true, false] {
        let root = tempfile::tempdir().unwrap();
        let source = root.path().join("file");
        let target = root.path().join("out");
        fs::create_dir(&target).unwrap();
        let data = vec![3; 2 * 1024 * 1024];
        fs::write(&source, &data).unwrap();
        let part = target.join(".file.local.ecpart");
        fs::write(&part, b"foreign").unwrap();
        let h = Harness::start();
        h.local();
        let result = h
            .run(JobSpec {
                kind: JobKind::Copy {
                    sources: vec![VfsPath::local(source)],
                    target: VfsPath::local(&target),
                },
                options: JobOptions {
                    verify,
                    on_error: ErrorPolicy::Skip,
                    ..Default::default()
                },
            })
            .await;
        assert_eq!(result.state, JobState::Completed);
        assert!(result.failures.is_empty(), "{result:?}");
        assert_eq!(fs::read(part).unwrap(), b"foreign");
        assert_eq!(fs::read(target.join("file")).unwrap(), data);
    }
}

#[tokio::test]
async fn cancellation_keeps_a_replacement_of_the_open_stage() {
    use std::{num::NonZeroU32, time::Duration};
    let root = tempfile::tempdir().unwrap();
    let target = root.path().join("out");
    let source = root.path().join("file");
    fs::write(&source, vec![1; 65536]).unwrap();
    let h = Harness::start();
    h.local();
    let job = h
        .queue
        .submit(JobSpec {
            kind: JobKind::Copy {
                sources: vec![VfsPath::local(source)],
                target: VfsPath::local(&target),
            },
            options: JobOptions {
                speed_limit_kbps: NonZeroU32::new(1),
                on_error: ErrorPolicy::Skip,
                ..Default::default()
            },
        })
        .unwrap();
    let part = target.join(".file.local.ecpart");
    tokio::time::timeout(Duration::from_secs(5), async {
        while !fs::metadata(&part).is_ok_and(|m| m.len() > 0) {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();
    fs::rename(&part, target.join("original")).unwrap();
    fs::write(&part, b"other").unwrap();
    h.queue.cancel(job.id).unwrap();
    let done = h.finish(job.id).await;
    assert_eq!(done.state, JobState::Cancelled);
    assert_eq!(fs::read(part).unwrap(), b"other");
    assert!(!target.join("file").exists());
}
