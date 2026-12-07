use crate::{
    Backend, DEFAULT_LIST, ErrorPolicy, JobKind, JobOptions, JobSpec, JobState, PackFormat,
    PackSettings, Queue, QueueConfig,
};
use rc_vfs::{BackendId, LocalFs, Vfs, VfsPath};
use std::{os::unix::fs::PermissionsExt, path::Path, sync::Arc};

fn queue() -> Queue {
    let queue = Queue::new(QueueConfig::default(), Arc::new(|_| {}));
    queue.register(BackendId::Local, Backend::new(Arc::new(LocalFs)));
    queue
}

fn spec(source: &Path, target: &Path, delete: bool) -> JobSpec {
    JobSpec {
        kind: JobKind::Pack {
            sources: vec![VfsPath::local(source)],
            target: VfsPath::local(target),
            settings: PackSettings {
                format: PackFormat::Rar,
                overwrite: true,
                delete_sources: delete,
                ..PackSettings::default()
            },
        },
        options: JobOptions {
            on_error: ErrorPolicy::Cancel,
            ..JobOptions::default()
        },
    }
}

fn script(dir: &Path, body: &str) -> std::path::PathBuf {
    let path = dir.join("rar tool with spaces");
    std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o700)).unwrap();
    path
}

#[tokio::test]
async fn failed_rar_retains_old_archive_and_sources_even_for_move_to_archive() {
    let root = tempfile::tempdir().unwrap();
    let source = root.path().join("source file");
    let target = root.path().join("result.rar");
    std::fs::write(&source, b"keep source").unwrap();
    std::fs::write(&target, b"old archive").unwrap();
    let tool = script(root.path(), "echo test-failure >&2; exit 2");
    let queue = queue();
    let job = queue
        .submit_with_pack_tools(
            spec(&source, &target, true),
            None,
            DEFAULT_LIST,
            None,
            Some(tool),
        )
        .unwrap();
    let done = queue.wait(job.id).await.unwrap();
    assert_eq!(done.state, JobState::Failed, "{done:?}");
    assert_eq!(done.failures[0].code, "rar_failed");
    assert!(done.failures[0].message.contains("test-failure"));
    assert_eq!(std::fs::read(&target).unwrap(), b"old archive");
    assert_eq!(std::fs::read(&source).unwrap(), b"keep source");
}

#[tokio::test]
async fn successful_exit_without_an_archive_cannot_delete_sources() {
    let root = tempfile::tempdir().unwrap();
    let source = root.path().join("source");
    let target = root.path().join("result.rar");
    std::fs::write(&source, b"keep").unwrap();
    let tool = script(root.path(), "exit 0");
    let queue = queue();
    let job = queue
        .submit_with_pack_tools(
            spec(&source, &target, true),
            None,
            DEFAULT_LIST,
            None,
            Some(tool),
        )
        .unwrap();
    let done = queue.wait(job.id).await.unwrap();
    assert_eq!(done.state, JobState::Failed);
    assert!(source.exists());
    assert!(!target.exists());
}

#[tokio::test]
async fn cancel_kills_and_reaps_the_rar_process_and_preserves_the_archive() {
    let root = tempfile::tempdir().unwrap();
    let source = root.path().join("source");
    let target = root.path().join("result.rar");
    let started = root.path().join("started");
    std::fs::write(&source, b"keep").unwrap();
    std::fs::write(&target, b"old").unwrap();
    let tool = script(
        root.path(),
        &format!("echo $$ > '{}'; exec /bin/sleep 60", started.display()),
    );
    let queue = queue();
    let job = queue
        .submit_with_pack_tools(
            spec(&source, &target, true),
            None,
            DEFAULT_LIST,
            None,
            Some(tool),
        )
        .unwrap();
    tokio::time::timeout(std::time::Duration::from_secs(5), async {
        while !started.exists() {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    queue.cancel(job.id).unwrap();
    let done = tokio::time::timeout(std::time::Duration::from_secs(5), queue.wait(job.id))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(done.state, JobState::Cancelled);
    let pid: i32 = std::fs::read_to_string(&started)
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    assert_eq!(
        nix::sys::signal::kill(nix::unistd::Pid::from_raw(pid), None),
        Err(nix::errno::Errno::ESRCH)
    );
    assert!(source.exists());
    assert_eq!(std::fs::read(&target).unwrap(), b"old");
}

#[tokio::test]
#[ignore = "requires an installed RAR executable; set RC_TEST_RAR if it is not in /opt/homebrew/bin"]
async fn installed_rar_creates_a_readable_archive_with_nested_empty_and_literal_names() {
    let command = std::env::var_os("RC_TEST_RAR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| "/opt/homebrew/bin/rar".into());
    let root = tempfile::tempdir().unwrap();
    let source = root.path().join("source's $HOME");
    std::fs::create_dir_all(source.join("sub/empty")).unwrap();
    for name in [
        "sub/file.txt",
        ".hidden",
        "@list",
        "-switch",
        "space ; literal",
    ] {
        std::fs::write(source.join(name), name.as_bytes()).unwrap();
    }
    std::os::unix::fs::symlink("sub/file.txt", source.join("link")).unwrap();
    let target = root.path().join("result.rar");
    let queue = queue();
    let mut pack = spec(&source, &target, false);
    if let JobKind::Pack { settings, .. } = &mut pack.kind {
        settings.store_links = true;
    }
    let job = queue
        .submit_with_pack_tools(pack, None, DEFAULT_LIST, None, Some(command.clone()))
        .unwrap();
    let done = queue.wait(job.id).await.unwrap();
    assert_eq!(done.state, JobState::Completed, "{done:?}");
    assert!(done.failures.is_empty(), "{done:?}");
    assert!(
        std::process::Command::new(&command)
            .args(["t", "-inul", "-p-"])
            .arg(&target)
            .status()
            .unwrap()
            .success()
    );
    let out = root.path().join("unpacked");
    let job = queue
        .submit(JobSpec {
            kind: JobKind::Extract {
                archives: vec![VfsPath::local(&target)],
                target: VfsPath::local(&out),
                settings: crate::ExtractSettings::default(),
            },
            options: JobOptions {
                on_error: ErrorPolicy::Cancel,
                ..JobOptions::default()
            },
        })
        .unwrap();
    let done = queue.wait(job.id).await.unwrap();
    assert_eq!(done.state, JobState::Completed, "{done:?}");
    let restored = out.join(source.file_name().unwrap());
    for name in [
        "sub/file.txt",
        ".hidden",
        "@list",
        "-switch",
        "space ; literal",
    ] {
        assert_eq!(
            std::fs::read(restored.join(name))
                .unwrap_or_else(|error| panic!("{name:?}: {error}; {done:?}")),
            name.as_bytes()
        );
    }
    assert!(restored.join("sub/empty").is_dir());
    // Extraction deliberately refuses archive symlinks. Inspect the stored link through VFS
    // instead of weakening that policy to test the external writer.
    assert_eq!(done.failures.len(), 1, "{done:?}");
    assert_eq!(done.failures[0].code, "link_not_extracted");
    let archive = rc_vfs::ArchiveFs::open(
        Arc::new(LocalFs) as Arc<dyn rc_vfs::Vfs>,
        target,
        rc_vfs::ArchiveSettings::default(),
    )
    .await
    .unwrap()
    .unwrap();
    let link = archive
        .stat(
            &Path::new("/")
                .join(source.file_name().unwrap())
                .join("link"),
        )
        .await
        .unwrap();
    assert!(
        matches!(link.kind, rc_vfs::EntryKind::Symlink { target, .. } if target == Path::new("sub/file.txt"))
    );
}

#[tokio::test]
#[ignore = "requires an installed RAR executable"]
async fn installed_rar_honors_flat_nonrecursive_each_own_and_delete_sources_options() {
    let command = std::env::var_os("RC_TEST_RAR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| "/opt/homebrew/bin/rar".into());
    for (keep_paths, recurse, each_own) in [
        (true, false, false),
        (false, true, false),
        (true, true, true),
    ] {
        let root = tempfile::tempdir().unwrap();
        let source = root.path().join("source");
        std::fs::create_dir_all(source.join("sub/empty")).unwrap();
        std::fs::write(source.join("sub/file.txt"), b"packed").unwrap();
        let target = if each_own {
            root.path().join("archives")
        } else {
            root.path().join("result.rar")
        };
        let queue = queue();
        let mut pack = spec(&source, &target, false);
        if let JobKind::Pack { settings, .. } = &mut pack.kind {
            settings.keep_paths = keep_paths;
            settings.recurse = recurse;
            settings.each_own_archive = each_own;
            settings.solid = false;
        }
        let job = queue
            .submit_with_pack_tools(pack, None, DEFAULT_LIST, None, Some(command.clone()))
            .unwrap();
        let done = queue.wait(job.id).await.unwrap();
        assert_eq!(done.state, JobState::Completed, "{done:?}");
        assert!(done.failures.is_empty(), "{done:?}");
        let path = if each_own {
            target.join("source.rar")
        } else {
            target
        };
        let archive = rc_vfs::ArchiveFs::open(
            Arc::new(LocalFs) as Arc<dyn Vfs>,
            path,
            rc_vfs::ArchiveSettings::default(),
        )
        .await
        .unwrap()
        .unwrap();
        if !recurse {
            assert!(archive.list(Path::new("/source")).await.unwrap().is_empty());
        } else {
            let path = if keep_paths {
                "/source/sub/file.txt"
            } else {
                "/file.txt"
            };
            let mut stream = archive.open_read(Path::new(path)).await.unwrap();
            let mut bytes = Vec::new();
            tokio::io::AsyncReadExt::read_to_end(&mut stream, &mut bytes)
                .await
                .unwrap();
            assert_eq!(bytes, b"packed");
        }
    }
    let root = tempfile::tempdir().unwrap();
    let source = root.path().join("move-me.txt");
    let target = root.path().join("moved.rar");
    std::fs::write(&source, b"durable").unwrap();
    let queue = queue();
    let job = queue
        .submit_with_pack_tools(
            spec(&source, &target, true),
            None,
            DEFAULT_LIST,
            None,
            Some(command),
        )
        .unwrap();
    let done = queue.wait(job.id).await.unwrap();
    assert_eq!(done.state, JobState::Completed, "{done:?}");
    assert!(!source.exists());
    let archive = rc_vfs::ArchiveFs::open(
        Arc::new(LocalFs) as Arc<dyn Vfs>,
        target,
        rc_vfs::ArchiveSettings::default(),
    )
    .await
    .unwrap()
    .unwrap();
    let mut stream = archive.open_read(Path::new("/move-me.txt")).await.unwrap();
    let mut bytes = Vec::new();
    tokio::io::AsyncReadExt::read_to_end(&mut stream, &mut bytes)
        .await
        .unwrap();
    assert_eq!(bytes, b"durable");
}

struct CancelOnDrop(Queue, crate::JobId);
impl Drop for CancelOnDrop {
    fn drop(&mut self) {
        let _ = self.0.cancel(self.1);
    }
}

#[tokio::test]
async fn pause_and_resume_stop_and_continue_the_external_process() {
    let root = tempfile::tempdir().unwrap();
    let source = root.path().join("source");
    let target = root.path().join("result.rar");
    let heartbeat = root.path().join("heartbeat");
    let resumed = root.path().join("resumed");
    std::fs::write(&source, b"keep").unwrap();
    let tool = script(
        root.path(),
        &format!(
            "trap 'echo resumed > \"{}\"' CONT\nwhile :; do echo x >> '{}' ; /bin/sleep 0.02; done",
            resumed.display(),
            heartbeat.display()
        ),
    );
    let queue = queue();
    let job = queue
        .submit_with_pack_tools(
            spec(&source, &target, false),
            None,
            DEFAULT_LIST,
            None,
            Some(tool),
        )
        .unwrap();
    let _cancel = CancelOnDrop(queue.clone(), job.id);
    tokio::time::timeout(std::time::Duration::from_secs(5), async {
        while std::fs::metadata(&heartbeat).map_or(0, |meta| meta.len()) < 6 {
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();
    queue.pause(job.id).unwrap();
    tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    let stopped_at = std::fs::metadata(&heartbeat).unwrap().len();
    tokio::time::sleep(std::time::Duration::from_millis(150)).await;
    assert_eq!(
        std::fs::metadata(&heartbeat).unwrap().len(),
        stopped_at,
        "a paused native process must stop writing"
    );
    queue.resume(job.id).unwrap();
    tokio::time::timeout(std::time::Duration::from_secs(5), async {
        while !resumed.exists() || std::fs::metadata(&heartbeat).unwrap().len() <= stopped_at {
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();
    queue.cancel(job.id).unwrap();
    assert_eq!(queue.wait(job.id).await.unwrap().state, JobState::Cancelled);
    assert!(!target.exists());
    assert!(source.exists());
}
