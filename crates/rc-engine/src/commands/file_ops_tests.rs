use super::*;
use rc_db::Db;

#[tokio::test]
async fn viewer_uses_system_default_unless_configured_and_alt_always_uses_default() {
    let dir = tempfile::tempdir().unwrap();
    let engine = Engine::headless(VfsPath::local(dir.path())).await.unwrap();
    let db = Db::open_in_memory().await.unwrap();
    assert!(engine.attach_db(db.clone()));

    assert_eq!(engine.external_program(ExternalProgram::Viewer).await, None);
    db.set(VIEWER_KEY, "/Applications/Preview.app")
        .await
        .unwrap();
    assert_eq!(
        engine
            .external_program(ExternalProgram::Viewer)
            .await
            .as_deref(),
        Some("/Applications/Preview.app")
    );
    assert_eq!(
        engine.external_program(ExternalProgram::AltViewer).await,
        None
    );
}

#[tokio::test]
async fn inline_rename_does_not_move_into_an_existing_directory() {
    let dir = tempfile::tempdir().unwrap();
    let old = dir.path().join("old");
    let new = dir.path().join("new");
    std::fs::create_dir(&old).unwrap();
    std::fs::create_dir(&new).unwrap();
    let engine = Engine::headless(VfsPath::local(dir.path())).await.unwrap();
    let options = JobOptions {
        rename_only: true,
        on_error: rc_ops::ErrorPolicy::Cancel,
        ..JobOptions::default()
    };
    let Outcome::Job(job) = engine
        .ops_transfer_to(None, &["old".into()], "new", (options, None), true)
        .await
        .unwrap()
    else {
        panic!("expected a single job");
    };
    assert!(matches!(job.kind, JobKind::MoveAs { .. }));
    let done = engine.inner.ops.wait(job.id).await.unwrap();
    assert_eq!(done.state, rc_ops::JobState::Failed);
    assert!(old.is_dir());
    assert!(!new.join("old").exists());
}

#[tokio::test]
async fn local_rename_mask_does_not_merge_folders_or_copy_entries() {
    use std::os::unix::fs::MetadataExt;
    let root = tempfile::tempdir().unwrap();
    let dir = root.path();
    std::fs::create_dir(dir.join("old.txt")).unwrap();
    std::fs::create_dir(dir.join("old.bak")).unwrap();
    std::fs::write(dir.join("old.txt/keep"), b"keep").unwrap();
    std::fs::write(dir.join("file.txt"), b"data").unwrap();
    let inode = std::fs::metadata(dir.join("file.txt")).unwrap().ino();
    let engine = Engine::headless(VfsPath::local(dir)).await.unwrap();
    let options = JobOptions {
        rename_only: true,
        on_error: rc_ops::ErrorPolicy::Skip,
        ..Default::default()
    };
    let Outcome::Jobs { jobs } = engine
        .ops_transfer_to(
            None,
            &["old.txt".into(), "file.txt".into()],
            "*.bak",
            (options, None),
            true,
        )
        .await
        .unwrap()
    else {
        panic!("expected two rename jobs");
    };
    assert_eq!(jobs.len(), 2);
    for job in jobs {
        assert!(job.options.rename_only);
        engine.inner.ops.wait(job.id).await.unwrap();
    }
    assert_eq!(
        std::fs::metadata(dir.join("file.bak")).unwrap().ino(),
        inode
    );
    assert!(!dir.join("file.txt").exists());
    assert!(dir.join("old.txt/keep").exists());
    assert!(!dir.join("old.bak/keep").exists());
}
