use std::{fs::File, io::Write, path::Path, sync::Arc};

use crate::{Backend, JobKind, JobSpec, Queue, QueueConfig};
use rc_vfs::{ArchiveFs, ArchiveSettings, BackendId, LocalFs, Vfs, VfsPath};
use zip::{AesMode, ZipWriter, write::SimpleFileOptions};

fn write_archive(path: &Path, include_secret: bool) {
    let mut zip = ZipWriter::new(File::create(path).unwrap());
    zip.start_file("public.txt", SimpleFileOptions::default())
        .unwrap();
    zip.write_all(b"plain").unwrap();
    if include_secret {
        let encrypted =
            SimpleFileOptions::default().with_aes_encryption(AesMode::Aes256, "password");
        zip.start_file("nested/secret.txt", encrypted).unwrap();
        zip.write_all(b"private").unwrap();
    }
    zip.finish().unwrap();
}

#[tokio::test]
async fn queued_copy_rechecks_the_whole_archive_before_creating_the_destination() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sample.zip");
    let target = dir.path().join("out");
    write_archive(&path, false);
    let local: Arc<dyn Vfs> = Arc::new(LocalFs);
    let archive = ArchiveFs::open(local.clone(), &path, ArchiveSettings::default())
        .await
        .unwrap()
        .unwrap();
    assert!(archive.archive_copy_allowed().await.unwrap());
    let source = VfsPath::archive(VfsPath::local(&path), archive.format(), "/public.txt");
    let queue = Queue::new(QueueConfig::default(), Arc::new(|_| {}));
    queue.register(BackendId::Local, Backend::new(local));
    queue.register(source.backend.clone(), Backend::new(Arc::new(archive)));
    let list = queue.create_list("Later").unwrap();
    let job = queue
        .submit_into(
            JobSpec {
                kind: JobKind::Copy {
                    sources: vec![source],
                    target: VfsPath::local(&target),
                },
                options: Default::default(),
            },
            None,
            list.id,
        )
        .unwrap();
    write_archive(&path, true);
    queue.start_list(list.id).unwrap();
    let done = queue.wait(job.id).await.unwrap();
    assert_eq!(done.failures[0].code, "archive_copy_restricted");
    assert!(!target.exists());
}

#[tokio::test]
async fn copy_cannot_overwrite_or_move_aside_its_own_container() {
    use crate::{ConflictChoice, ErrorPolicy, JobOptions};
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sample.zip");
    write_archive(&path, false);
    let bytes = std::fs::read(&path).unwrap();
    let alias = dir.path().join("alias.zip");
    std::fs::hard_link(&path, &alias).unwrap();
    let local: Arc<dyn Vfs> = Arc::new(LocalFs);
    let archive = ArchiveFs::open(local.clone(), &path, ArchiveSettings::default())
        .await
        .unwrap()
        .unwrap();
    let source = VfsPath::archive(VfsPath::local(&path), archive.format(), "/public.txt");
    let queue = Queue::new(QueueConfig::default(), Arc::new(|_| {}));
    queue.register(BackendId::Local, Backend::new(local));
    queue.register(source.backend.clone(), Backend::new(Arc::new(archive)));
    for target in [&path, &alias] {
        for choice in [ConflictChoice::Overwrite, ConflictChoice::RenameExisting] {
            let job = queue
                .submit(JobSpec {
                    kind: JobKind::CopyAs {
                        source: source.clone(),
                        target: VfsPath::local(target),
                    },
                    options: JobOptions {
                        on_conflict: Some(choice),
                        on_error: ErrorPolicy::Cancel,
                        ..Default::default()
                    },
                })
                .unwrap();
            let done = queue.wait(job.id).await.unwrap();
            assert_eq!(done.failures[0].code, "same_location");
            assert_eq!(std::fs::read(target).unwrap(), bytes);
        }
    }
}
