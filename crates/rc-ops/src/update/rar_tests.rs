use super::*;
use crate::{
    Backend, DEFAULT_LIST, ErrorPolicy, JobKind, JobOptions, JobSpec, Queue, QueueConfig,
    UpdateSettings,
};
use rc_vfs::{BackendId, LocalFs, VfsPath};
use std::{path::PathBuf, sync::Arc};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../rc-vfs/tests/fixtures/archives")
        .join(name)
}

#[test]
fn rejects_encryption_volumes_and_unsafe_entries() {
    for (name, reason) in [
        ("encrypted-rar5.rar", Refused::Encrypted),
        ("encrypted-header-rar5.rar", Refused::Encrypted),
        ("multipart/rar5/data.part1.rar", Refused::NotModifiable),
        ("multipart/rar4/data.rar", Refused::NotModifiable),
        ("unsafe-rar4.rar", Refused::NotModifiable),
    ] {
        let error = scan(&fixture(name), &ArchiveLimits::default()).unwrap_err();
        assert_eq!(
            super::super::refusal(&error),
            Some(reason),
            "{name}: {error}"
        );
    }
}

fn queue() -> Queue {
    let q = Queue::new(QueueConfig::default(), Arc::new(|_| {}));
    q.register(BackendId::Local, Backend::new(Arc::new(LocalFs)));
    q
}

fn request(path: &Path, add: &[&Path], under: &str, remove: &[u64]) -> JobSpec {
    JobSpec {
        kind: JobKind::ArchiveUpdate {
            archive: VfsPath::local(path),
            add: add.iter().map(|p| VfsPath::local(*p)).collect(),
            under: under.into(),
            remove: remove.to_vec(),
            settings: UpdateSettings::default(),
        },
        options: JobOptions {
            on_error: ErrorPolicy::Cancel,
            on_conflict: Some(crate::ConflictChoice::Overwrite),
            ..Default::default()
        },
    }
}

async fn submit(spec: JobSpec, tool: &Path) -> crate::JobSnapshot {
    let q = queue();
    let job = q
        .submit_with_pack_tools(spec, None, DEFAULT_LIST, None, Some(tool.into()))
        .unwrap();
    q.wait(job.id).await.unwrap()
}

#[tokio::test]
async fn failed_or_noop_editor_never_replaces_the_archive_or_deletes_sources() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("backup.rar");
    let src = dir.path().join("new");
    fs::write(&src, b"important").unwrap();
    let original = fs::read(fixture("solid-rar5.rar")).unwrap();
    fs::write(&path, &original).unwrap();
    for tool in ["/usr/bin/false", "/usr/bin/true"] {
        let mut spec = request(&path, &[&src], "", &[]);
        if let JobKind::ArchiveUpdate { settings, .. } = &mut spec.kind {
            settings.delete_sources = true;
        }
        let done = submit(spec, Path::new(tool)).await;
        assert!(!done.failures.is_empty(), "{done:?}");
        assert_eq!(fs::read(&path).unwrap(), original);
        assert_eq!(fs::read(&src).unwrap(), b"important");
    }
}

#[tokio::test]
#[ignore = "requires RAR; set RC_TEST_RAR for a custom path"]
async fn installed_rar_updates_nested_entries_and_preserves_an_empty_archive() {
    let tool = std::env::var_os("RC_TEST_RAR")
        .map(PathBuf::from)
        .unwrap_or_else(|| "/opt/homebrew/bin/rar".into());
    let dir = tempfile::tempdir().unwrap();
    let archive = dir.path().join("my archive.rar");
    let source = dir.path().join("new file.txt");
    fs::write(&archive, EMPTY).unwrap();
    fs::write(&source, b"first").unwrap();
    for folder in ["", "sub", "sub"] {
        let done = submit(request(&archive, &[&source], folder, &[]), &tool).await;
        assert!(done.failures.is_empty(), "{done:?}");
        fs::write(
            &source,
            if folder.is_empty() {
                "second"
            } else {
                "replacement"
            },
        )
        .unwrap();
    }
    let entries = scan(&archive, &ArchiveLimits::default()).unwrap();
    assert_eq!(entries.len(), 3);
    let inner = entries
        .iter()
        .find(|old| old.name == "sub/new file.txt")
        .unwrap();
    assert_eq!(inner.size, 11);
    for remove in [vec![inner.index], vec![0, 1]] {
        let done = submit(request(&archive, &[], "", &remove), &tool).await;
        assert!(done.failures.is_empty(), "{done:?}");
        if remove.len() == 1 {
            assert_eq!(
                super::super::test_support::files(&archive).await,
                vec![("new file.txt".into(), b"first".to_vec())]
            );
        }
    }
    assert!(
        scan(&archive, &ArchiveLimits::default())
            .unwrap()
            .is_empty()
    );
    assert!(super::super::test_support::files(&archive).await.is_empty());
}

#[tokio::test]
async fn cancel_during_rar_update_preserves_the_original_and_move_source() {
    use std::{os::unix::fs::PermissionsExt, time::Duration};
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("target.rar");
    let source = dir.path().join("source");
    let tool = dir.path().join("tool");
    let marker = dir.path().join("started");
    let original = fs::read(fixture("solid-rar5.rar")).unwrap();
    fs::write(&target, &original).unwrap();
    fs::write(&source, b"keep").unwrap();
    fs::write(
        &tool,
        format!(
            "#!/bin/sh\necho ready > '{}'\nexec /bin/sleep 30\n",
            marker.display()
        ),
    )
    .unwrap();
    fs::set_permissions(&tool, fs::Permissions::from_mode(0o700)).unwrap();
    let q = queue();
    let mut spec = request(&target, &[&source], "", &[]);
    if let JobKind::ArchiveUpdate { settings, .. } = &mut spec.kind {
        settings.delete_sources = true;
    }
    let job = q
        .submit_with_pack_tools(spec, None, DEFAULT_LIST, None, Some(tool))
        .unwrap();
    tokio::time::timeout(Duration::from_secs(5), async {
        while !marker.exists() {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();
    q.cancel(job.id).unwrap();
    let done = tokio::time::timeout(Duration::from_secs(5), q.wait(job.id))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(done.state, crate::JobState::Cancelled);
    assert_eq!(fs::read(&target).unwrap(), original);
    assert_eq!(fs::read(&source).unwrap(), b"keep");
}

#[tokio::test]
#[ignore = "requires RAR; set RC_TEST_RAR for a custom path"]
async fn installed_rar_adds_and_removes_a_tree_and_refuses_a_locked_archive() {
    let tool = std::env::var_os("RC_TEST_RAR")
        .map(PathBuf::from)
        .unwrap_or_else(|| "/opt/homebrew/bin/rar".into());
    let dir = tempfile::tempdir().unwrap();
    let archive = dir.path().join("tree.rar");
    let source = dir.path().join("folder");
    fs::create_dir_all(source.join("empty")).unwrap();
    for name in ["@list", "-switch", "a b", "t\u{fc}rk\u{e7}e"] {
        fs::write(source.join(name), name).unwrap();
    }
    fs::copy(fixture("solid-rar5.rar"), &archive).unwrap();
    let before = scan(&archive, &ArchiveLimits::default()).unwrap();
    let done = submit(request(&archive, &[&source], "", &[]), &tool).await;
    assert!(done.failures.is_empty(), "{:?}", done.failures);
    let indices: Vec<_> = scan(&archive, &ArchiveLimits::default())
        .unwrap()
        .into_iter()
        .filter(|e| e.name.starts_with("folder"))
        .map(|e| e.index)
        .collect();
    assert_eq!(indices.len(), 6);
    let done = submit(request(&archive, &[], "", &indices), &tool).await;
    assert!(done.failures.is_empty(), "{:?}", done.failures);
    assert_eq!(
        scan(&archive, &ArchiveLimits::default()).unwrap().len(),
        before.len()
    );
    assert!(
        Command::new(&tool)
            .env_remove("RAR")
            .args(["k", "-cfg-", "-idq", "-y"])
            .arg(&archive)
            .status()
            .unwrap()
            .success()
    );
    let locked = fs::read(&archive).unwrap();
    let done = submit(request(&archive, &[], "", &[0]), &tool).await;
    assert_eq!(done.failures[0].code, "archive_not_modifiable");
    assert_eq!(fs::read(&archive).unwrap(), locked);
}
