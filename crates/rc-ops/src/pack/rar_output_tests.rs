use crate::{
    Backend, DEFAULT_LIST, ErrorPolicy, JobKind, JobOptions, JobSpec, JobState, PackFormat,
    PackSettings, Queue, QueueConfig,
};
use rc_vfs::{ArchiveFs, ArchivePassword, ArchiveSettings, BackendId, LocalFs, Vfs, VfsPath};
use secrecy::SecretString;
use std::{
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    sync::Arc,
};
use tokio::io::AsyncReadExt;

const SECRET: &str = "RAR secret \u{130} ! $ ;";

fn queue() -> Queue {
    let queue = Queue::new(QueueConfig::default(), Arc::new(|_| {}));
    queue.register(BackendId::Local, Backend::new(Arc::new(LocalFs)));
    queue
}

fn pack(source: &Path, target: &Path, size: Option<u64>) -> JobSpec {
    JobSpec {
        kind: JobKind::Pack {
            sources: vec![VfsPath::local(source)],
            target: VfsPath::local(target),
            settings: PackSettings {
                format: PackFormat::Rar,
                volume_size: size,
                level: 0,
                overwrite: true,
                ..PackSettings::default()
            },
        },
        options: JobOptions {
            on_error: ErrorPolicy::Cancel,
            ..JobOptions::default()
        },
    }
}

fn native_rar() -> PathBuf {
    std::env::var_os("RC_TEST_RAR")
        .map(PathBuf::from)
        .unwrap_or_else(|| "/opt/homebrew/bin/rar".into())
}

#[test]
fn rar_password_limits_reject_line_protocol_injection_and_truncation() {
    for password in ["a\nb", "a\rb", "a\0b", &"x".repeat(128)] {
        assert!(!PackFormat::Rar.valid_password(password));
    }
    assert!(PackFormat::Rar.valid_password(SECRET));
    assert!(PackFormat::Rar.valid_password(&"\u{130}".repeat(127)));
}

#[test]
fn unconfigured_rar_is_rejected_instead_of_queueing_a_job_that_cannot_run() {
    let queue = queue();
    assert_eq!(
        queue
            .submit(pack(Path::new("/source"), Path::new("/out.rar"), None))
            .unwrap_err()
            .code(),
        "rar_command_missing"
    );
    assert!(queue.jobs().is_empty());
}

#[tokio::test]
async fn invalid_rar_passwords_are_rejected_before_a_job_starts() {
    let queue = queue();
    let result = queue.submit_with_pack_tools(
        pack(Path::new("/source"), Path::new("/out.rar"), None),
        None,
        DEFAULT_LIST,
        Some(SecretString::from("bad\npassword")),
        Some(PathBuf::from("/rar")),
    );
    assert_eq!(result.unwrap_err().code(), "rar_password_invalid");
    assert!(queue.jobs().is_empty());
}

#[tokio::test]
async fn password_is_not_in_argv_and_is_redacted_from_failure_messages() {
    let root = tempfile::tempdir().unwrap();
    let script = root.path().join("rar");
    let argv = root.path().join("argv");
    std::fs::write(&script, format!("#!/bin/sh\nprintf '%s\\n' \"$@\" > '{}'\nIFS= read -r password\nprintf '%s' \"$password\" >&2\nexit 2\n", argv.display())).unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o700)).unwrap();
    let source = root.path().join("source");
    std::fs::write(&source, b"kept").unwrap();
    let queue = queue();
    let job = queue
        .submit_with_pack_tools(
            pack(&source, &root.path().join("out.rar"), None),
            None,
            DEFAULT_LIST,
            Some(SecretString::from(SECRET)),
            Some(script),
        )
        .unwrap();
    let done = queue.wait(job.id).await.unwrap();
    assert_eq!(done.state, JobState::Failed);
    assert_eq!(done.failures[0].code, "rar_failed");
    assert!(done.failures[0].message.contains("[redacted]"));
    let args = std::fs::read_to_string(&argv).unwrap();
    assert!(!args.contains(SECRET));
    assert!(args.lines().any(|arg| arg == "-hp"));
    assert!(!format!("{job:?}{done:?}{}", serde_json::to_string(&done).unwrap()).contains(SECRET));
    assert!(source.exists());
}

#[tokio::test]
#[ignore = "requires an installed RAR executable"]
async fn installed_rar_encrypted_single_and_split_archives_round_trip_without_secret_metadata() {
    for (size, solid) in [
        (None, false),
        (None, true),
        (Some(65536), false),
        (Some(65536), true),
    ] {
        let root = tempfile::tempdir().unwrap();
        let source = root.path().join("source");
        std::fs::create_dir(&source).unwrap();
        let payload: Vec<u8> = (0..350_000).map(|n| ((n * 17) % 251) as u8).collect();
        std::fs::write(source.join("private.txt"), &payload).unwrap();
        std::fs::write(source.join("empty"), b"").unwrap();
        let target = root.path().join("encrypted.rar");
        let queue = queue();
        let mut spec = pack(&source, &target, size);
        if let JobKind::Pack { settings, .. } = &mut spec.kind {
            settings.solid = solid;
        }
        let job = queue
            .submit_with_pack_tools(
                spec,
                None,
                DEFAULT_LIST,
                Some(SecretString::from(SECRET)),
                Some(native_rar()),
            )
            .unwrap();
        let done = queue.wait(job.id).await.unwrap();
        assert_eq!(done.state, JobState::Completed, "{done:?}");
        assert!(done.failures.is_empty(), "{done:?}");
        assert!(
            !format!("{job:?}{done:?}{}", serde_json::to_string(&done).unwrap()).contains(SECRET)
        );
        let mut parts: Vec<_> = std::fs::read_dir(root.path())
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|path| PackFormat::Rar.is_volume(path, &target))
            .collect();
        parts.sort();
        let selected = if size.is_some() {
            assert!(parts.len() > 1);
            assert!(!target.exists());
            assert!(
                parts
                    .iter()
                    .all(|path| std::fs::metadata(path).unwrap().len() <= size.unwrap())
            );
            parts.last().unwrap().clone()
        } else {
            assert!(parts.is_empty());
            target.clone()
        };
        let fs = ArchiveFs::open(
            Arc::new(LocalFs) as Arc<dyn Vfs>,
            &selected,
            ArchiveSettings::default(),
        )
        .await
        .unwrap()
        .unwrap();
        assert_eq!(
            fs.list(Path::new("/")).await.unwrap_err().code(),
            "password_required"
        );
        let wrong = fs.with_password(ArchivePassword::new(SecretString::from("wrong")));
        assert_eq!(
            wrong.list(Path::new("/")).await.unwrap_err().code(),
            "password_wrong"
        );
        let fs = wrong.with_password(ArchivePassword::new(SecretString::from(SECRET)));
        let mut reader = fs
            .open_read(Path::new("/source/private.txt"))
            .await
            .unwrap();
        let mut bytes = Vec::new();
        reader.read_to_end(&mut bytes).await.unwrap();
        assert_eq!(bytes, payload);
        assert_eq!(fs.stat(Path::new("/source/empty")).await.unwrap().size, 0);
        assert!(source.join("private.txt").exists());
    }
}

#[tokio::test]
#[ignore = "requires an installed RAR executable"]
async fn installed_rar_replaces_whole_volume_sets_and_switches_back_to_a_single_archive() {
    let root = tempfile::tempdir().unwrap();
    let source = root.path().join("source");
    std::fs::write(&source, vec![8; 350_000]).unwrap();
    let target = root.path().join("archive.rar");
    let queue = queue();
    let mut previous_parts = 0;
    for size in [None, Some(65536), Some(131072), None] {
        let job = queue
            .submit_with_pack_tools(
                pack(&source, &target, size),
                None,
                DEFAULT_LIST,
                None,
                Some(native_rar()),
            )
            .unwrap();
        let done = queue.wait(job.id).await.unwrap();
        assert_eq!(done.state, JobState::Completed, "{done:?}");
        assert!(done.failures.is_empty(), "{done:?}");
        let parts: Vec<_> = std::fs::read_dir(root.path())
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|path| PackFormat::Rar.is_volume(path, &target))
            .collect();
        if let Some(size) = size {
            assert!(!target.exists());
            assert!(parts.len() > 1);
            if previous_parts > 0 {
                assert!(parts.len() < previous_parts);
            }
            previous_parts = parts.len();
            assert!(
                parts
                    .iter()
                    .all(|path| std::fs::metadata(path).unwrap().len() <= size)
            );
        } else {
            assert!(target.is_file());
            assert!(parts.is_empty());
        }
        assert_eq!(
            std::fs::read_dir(root.path()).unwrap().count(),
            1 + if size.is_some() { parts.len() } else { 1 }
        );
    }
}
