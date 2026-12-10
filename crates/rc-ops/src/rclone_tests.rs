use super::*;
use crate::{Backend, JobKind, JobOptions, JobSpec, JobState, Queue, QueueConfig};
use std::{fs, path::Path, sync::Arc};

fn script(root: &Path, body: &str) -> PathBuf {
    let path = root.join("fake-rclone");
    fs::write(
        &path,
        format!(
            "#!/bin/sh\nif [ \"$1\" = version ]; then echo 'rclone vtest'; exit 0; fi\n{body}\n"
        ),
    )
    .unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    path
}

fn queue() -> Queue {
    let queue = Queue::new(QueueConfig::default(), Arc::new(|_| {}));
    queue.register(
        BackendId::Local,
        Backend::new(Arc::new(rc_vfs::LocalFs::new())),
    );
    queue
}

#[tokio::test]
async fn each_selected_entry_starts_with_its_own_name_and_zero_transfer_counts() {
    use std::sync::Mutex;
    let root = tempfile::tempdir().unwrap();
    let binary = script(
        root.path(),
        "if [ \"$1\" = lsjson ]; then echo '[{\"Path\":\"file\",\"IsDir\":false},{\"Path\":\"next\",\"IsDir\":false}]'; exit 0; fi\necho '{\"stats\":{\"transfers\":7,\"totalTransfers\":7}}' >&2",
    );
    let mut spec = spec(root.path(), &binary).await;
    fs::write(spec.root.path.join("next"), b"source").unwrap();
    spec.sources
        .push(VfsPath::local(spec.root.path.join("next")));
    let statuses = Arc::new(Mutex::new(Vec::new()));
    let record = statuses.clone();
    let queue = Queue::new(
        QueueConfig::default(),
        Arc::new(move |event| {
            if let crate::JobChange::Progress { progress } = event.change {
                if let Some(status) = progress.rclone {
                    record.lock().unwrap().push(status);
                }
            }
        }),
    );
    queue.register(
        BackendId::Local,
        Backend::new(Arc::new(rc_vfs::LocalFs::new())),
    );
    let job = queue
        .submit(JobSpec {
            kind: JobKind::RcloneSync {
                spec: Box::new(spec),
            },
            options: JobOptions::default(),
        })
        .unwrap();
    let done = tokio::time::timeout(Duration::from_secs(10), queue.wait(job.id))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(done.state, JobState::Completed, "{done:?}");
    let statuses = statuses.lock().unwrap();
    for (index, name) in ["file", "next"].into_iter().enumerate() {
        let first = statuses
            .iter()
            .find(|status| status.entry_name == name)
            .unwrap();
        assert_eq!((first.index, first.count), (index as u64 + 1, 2));
        assert_eq!((first.transfers, first.total_transfers), (0, 0));
        assert!(statuses.iter().any(|status| status.entry_name == name
            && status.transfers == 7
            && status.total_transfers == 7));
    }
}

async fn spec(root: &Path, binary: &Path) -> Spec {
    fs::create_dir_all(root.join("source")).unwrap();
    fs::create_dir_all(root.join("target")).unwrap();
    fs::write(root.join("source/file"), b"kept").unwrap();
    prepare(
        VfsPath::local(root.join("source")),
        vec![VfsPath::local(root.join("source/file"))],
        VfsPath::local(root.join("target")),
        binary.to_str().unwrap(),
        "",
    )
    .await
    .unwrap()
}

#[tokio::test]
async fn rclone_failure_stops_the_job_and_retains_diagnostics() {
    let root = tempfile::tempdir().unwrap();
    let binary = script(
        root.path(),
        "if [ \"$1\" = lsjson ]; then echo '[{\"Path\":\"file\",\"IsDir\":false}]'; exit 0; fi\necho '{\"level\":\"error\",\"msg\":\"test failure\"}' >&2\nexit 42",
    );
    let spec = spec(root.path(), &binary).await;
    let queue = queue();
    let job = queue
        .submit(JobSpec {
            kind: JobKind::RcloneSync {
                spec: Box::new(spec),
            },
            options: JobOptions::default(),
        })
        .unwrap();
    let done = tokio::time::timeout(Duration::from_secs(10), queue.wait(job.id))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(done.state, JobState::Failed, "{done:?}");
    assert_eq!(done.failures[0].code, "rclone_failed");
    assert!(done.failures[0].message.contains("test failure"));
    assert_eq!(fs::read(root.path().join("source/file")).unwrap(), b"kept");
}

#[tokio::test]
async fn cancelling_a_paused_external_sync_reaps_its_child() {
    let root = tempfile::tempdir().unwrap();
    let binary = script(
        root.path(),
        "if [ \"$1\" = lsjson ]; then echo '[{\"Path\":\"file\",\"IsDir\":false}]'; exit 0; fi\necho $$ > \"$2.pid\"\nwhile :; do echo active >> \"$2.beats\"; /bin/sleep 0.05; done",
    );
    let spec = spec(root.path(), &binary).await;
    let queue = queue();
    let job = queue
        .submit(JobSpec {
            kind: JobKind::RcloneSync {
                spec: Box::new(spec),
            },
            options: JobOptions::default(),
        })
        .unwrap();
    let pid_file = root.path().join("source/file.pid");
    let beats = root.path().join("source/file.beats");
    tokio::time::timeout(Duration::from_secs(10), async {
        while !pid_file.exists() || !beats.exists() {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .unwrap();
    let pid = fs::read_to_string(&pid_file)
        .unwrap()
        .trim()
        .parse::<i32>()
        .unwrap();
    queue.pause(job.id).unwrap();
    tokio::time::sleep(Duration::from_millis(150)).await;
    let held = fs::metadata(&beats).unwrap().len();
    tokio::time::sleep(Duration::from_millis(150)).await;
    assert_eq!(
        fs::metadata(&beats).unwrap().len(),
        held,
        "paused child does no work"
    );
    queue.resume(job.id).unwrap();
    tokio::time::timeout(Duration::from_secs(5), async {
        while fs::metadata(&beats).unwrap().len() == held {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .unwrap();
    queue.pause(job.id).unwrap();
    tokio::time::sleep(Duration::from_millis(100)).await;
    queue.cancel(job.id).unwrap();
    let done = tokio::time::timeout(Duration::from_secs(10), queue.wait(job.id))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(done.state, JobState::Cancelled);
    assert!(
        nix::sys::signal::kill(nix::unistd::Pid::from_raw(pid), None).is_err(),
        "child was reaped"
    );
}

#[tokio::test]
async fn overlapping_roots_and_symlink_aliases_are_refused_before_execution() {
    let root = tempfile::tempdir().unwrap();
    let binary = script(root.path(), "exit 1");
    let initial = spec(root.path(), &binary).await;
    let alias = root.path().join("alias");
    std::os::unix::fs::symlink(&initial.root.path, &alias).unwrap();
    assert!(
        prepare(
            initial.root.clone(),
            initial.sources.clone(),
            VfsPath::local(alias),
            binary.to_str().unwrap(),
            ""
        )
        .await
        .is_err()
    );
    fs::create_dir(initial.root.path.join("nested")).unwrap();
    assert!(
        prepare(
            initial.root.clone(),
            vec![VfsPath::local(initial.root.path.join("nested"))],
            VfsPath::local(initial.root.path.join("nested")),
            binary.to_str().unwrap(),
            ""
        )
        .await
        .is_err()
    );
    assert!(
        prepare(
            initial.root.clone(),
            initial.sources,
            VfsPath::local(initial.root.path.join("nested")),
            binary.to_str().unwrap(),
            ""
        )
        .await
        .is_ok(),
        "a destination inside the panel root is safe when it is outside selected source trees"
    );
}

#[tokio::test]
#[ignore = "requires an installed rclone executable"]
async fn installed_rclone_syncs_only_selected_entries_and_honors_configured_exclusions() {
    let root = tempfile::tempdir().unwrap();
    let binary = Path::new("/opt/homebrew/bin/rclone");
    let initial = spec(root.path(), binary).await;
    let src = &initial.root.path;
    let dst = &initial.target.path;
    for dir in [
        "selected/empty",
        "selected/nested",
        "selected/node_modules",
        "selected/.git",
        "vendor",
        "unselected",
    ] {
        fs::create_dir_all(src.join(dir)).unwrap();
    }
    fs::create_dir_all(dst.join("selected/node_modules")).unwrap();
    fs::create_dir_all(dst.join("selected/nested")).unwrap();
    fs::create_dir_all(dst.join("unselected")).unwrap();
    for (name, data) in [
        ("selected/nested/a", "new"),
        ("selected/node_modules/a", "excluded"),
        ("selected/.git/config", "git"),
        ("selected/secret.tmp", "excluded"),
        ("vendor/file", "excluded"),
        ("file", "single"),
        ("literal; with 'quote'.txt", "literal arguments"),
        ("selected/tolerated", "new"),
        ("skip.tmp", "excluded"),
        ("unselected/source", "untouched"),
    ] {
        fs::write(src.join(name), data).unwrap();
    }
    for (name, data) in [
        ("file", "previous single"),
        ("selected/nested/a", "old replacement"),
        ("selected/tolerated", "old"),
        ("selected/stale", "remove"),
        ("selected/node_modules/retained", "keep"),
        ("unselected/target", "keep"),
        ("skip.tmp", "keep"),
    ] {
        fs::write(dst.join(name), data).unwrap();
    }
    for (path, seconds) in [
        (src.join("selected/tolerated"), 1_600_000_000),
        (dst.join("selected/tolerated"), 1_600_000_001),
    ] {
        fs::set_times(
            path,
            fs::FileTimes::new()
                .set_modified(std::time::SystemTime::UNIX_EPOCH + Duration::from_secs(seconds)),
        )
        .unwrap();
    }
    let sources = [
        "selected",
        "file",
        "vendor",
        "skip.tmp",
        "literal; with 'quote'.txt",
    ]
    .map(|name| VfsPath::local(src.join(name)))
    .to_vec();
    let mut config = prepare(
        initial.root.clone(),
        sources,
        initial.target.clone(),
        binary.to_str().unwrap(),
        "node_modules/**\nvendor/**\n.git/**\n*.tmp",
    )
    .await
    .unwrap();
    config.clean_metadata = true;
    let queue = queue();
    let job = queue
        .submit(JobSpec {
            kind: JobKind::RcloneSync {
                spec: Box::new(config),
            },
            options: JobOptions::default(),
        })
        .unwrap();
    let done = tokio::time::timeout(Duration::from_secs(30), queue.wait(job.id))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(done.state, JobState::Completed, "{done:?}");
    assert!(done.failures.is_empty(), "{done:?}");
    let status = done.progress.rclone.as_ref().unwrap();
    assert!(status.transfers > 0);
    assert_eq!(status.transfers, status.total_transfers);
    if Path::new("/usr/sbin/dot_clean").is_file() {
        assert_eq!(
            status.entry_name, "selected",
            "cleanup restores the selected folder's identity"
        );
        assert_eq!(status.index, 1);
    }
    assert_eq!(fs::read(dst.join("file")).unwrap(), b"single");
    assert_eq!(
        fs::read(dst.join("literal; with 'quote'.txt")).unwrap(),
        b"literal arguments"
    );
    assert_eq!(
        fs::read(dst.join("selected/tolerated")).unwrap(),
        b"old",
        "two-second tolerance skips equal-sized near-time files"
    );
    assert_eq!(fs::read(dst.join("selected/nested/a")).unwrap(), b"new");
    assert!(!dst.join("selected/stale").exists());
    assert!(dst.join("selected/empty").is_dir());
    assert!(!dst.join("selected/.git").exists());
    assert!(!dst.join("selected/node_modules/a").exists());
    assert!(!dst.join("selected/secret.tmp").exists());
    assert!(!dst.join("vendor").exists());
    assert_eq!(fs::read(dst.join("skip.tmp")).unwrap(), b"keep");
    assert_eq!(
        fs::read(dst.join("selected/node_modules/retained")).unwrap(),
        b"keep"
    );
    assert_eq!(fs::read(dst.join("unselected/target")).unwrap(), b"keep");
    assert!(!dst.join("unselected/source").exists());
    // Empty rules must admit names that were hard-coded exclusions in the shell script.
    let config = prepare(
        initial.root.clone(),
        vec![VfsPath::local(src.join("selected"))],
        initial.target.clone(),
        binary.to_str().unwrap(),
        "",
    )
    .await
    .unwrap();
    let job = queue
        .submit(JobSpec {
            kind: JobKind::RcloneSync {
                spec: Box::new(config),
            },
            options: JobOptions::default(),
        })
        .unwrap();
    let done = tokio::time::timeout(Duration::from_secs(30), queue.wait(job.id))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(done.state, JobState::Completed, "{done:?}");
    assert!(dst.join("selected/.git/config").is_file());
    assert!(dst.join("selected/node_modules/a").is_file());
    assert!(dst.join("selected/secret.tmp").is_file());
}

#[tokio::test]
async fn metadata_cleanup_requires_opt_in_and_does_not_run_a_post_scan_when_disabled() {
    for enabled in [false, true] {
        let root = tempfile::tempdir().unwrap();
        let binary = script(
            root.path(),
            r#"
printf '%s\n' "$*" >> "${0}.calls"
if [ "$1" = lsjson ]; then
    case " $* " in
        *" --recursive "*) echo '[]' ;;
        *) echo '[{"Path":"file","IsDir":true}]' ;;
    esac
elif [ "$1" = sync ]; then
    mkdir -p "$3"
    echo '{"stats":{"transfers":0,"totalTransfers":0}}' >&2
fi
"#,
        );
        let mut config = spec(root.path(), &binary).await;
        assert!(
            !config.clean_metadata,
            "new jobs default to no metadata cleanup"
        );
        let mut old = serde_json::to_value(&config).unwrap();
        old.as_object_mut().unwrap().remove("clean_metadata");
        assert!(!serde_json::from_value::<Spec>(old).unwrap().clean_metadata);
        fs::remove_file(&config.sources[0].path).unwrap();
        fs::create_dir(&config.sources[0].path).unwrap();
        config.clean_metadata = enabled;
        let queue = queue();
        let job = queue
            .submit(JobSpec {
                kind: JobKind::RcloneSync {
                    spec: Box::new(config),
                },
                options: JobOptions::default(),
            })
            .unwrap();
        let done = tokio::time::timeout(Duration::from_secs(10), queue.wait(job.id))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(done.state, JobState::Completed, "{done:?}");
        let cleaned = enabled && Path::new("/usr/sbin/dot_clean").is_file();
        assert_eq!(
            done.progress.rclone.as_ref().unwrap().phase == "finishing",
            cleaned
        );
        let calls = fs::read_to_string(binary.with_file_name("fake-rclone.calls")).unwrap();
        assert_eq!(calls.contains("--recursive"), cleaned);
        assert!(
            calls.contains("--create-empty-src-dirs"),
            "empty folder creation is independent of cleanup"
        );
    }
}
