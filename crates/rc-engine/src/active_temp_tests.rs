use crate::{
    SortOrder,
    state::list_sorted,
    test_support::{headless, tree},
};
use async_trait::async_trait;
use rc_ops::{Backend, JobKind, JobOptions, JobSpec, JobState};
use rc_vfs::{BackendId, LocalFs, Vfs, VfsPath, WriteMode, WriteStream};
use std::{path::Path, sync::Arc, time::Duration};
use tokio::sync::Notify;

struct Gated {
    opened: Arc<Notify>,
    release: Arc<Notify>,
}

#[async_trait]
impl rc_vfs::testing::Forward for Gated {
    fn inner(&self) -> &dyn Vfs {
        &LocalFs
    }
    async fn open_write(&self, path: &Path, mode: WriteMode) -> rc_vfs::Result<WriteStream> {
        let stream = LocalFs.open_write(path, mode).await?;
        self.opened.notify_one();
        self.release.notified().await;
        Ok(stream)
    }
}

#[tokio::test]
async fn live_copy_parts_are_hidden_but_orphans_and_unrelated_files_remain_visible() {
    const LOCAL_PART: &str = ".file.txt.local.ecpart";
    let root = tree(&[
        ("source/file.txt", "data"),
        ("out/.orphan.ecpart", "partial"),
        ("out/old.rcpart", "legacy"),
        ("out/.ordinary", "hidden"),
        ("other/.file.txt.local.ecpart", "unrelated"),
    ]);
    let engine = headless(root.path()).await;
    let opened = Arc::new(Notify::new());
    let release = Arc::new(Notify::new());
    engine.ops().register(
        BackendId::Local,
        Backend::new(Arc::new(Gated {
            opened: opened.clone(),
            release: release.clone(),
        })),
    );
    let dir = VfsPath::local(root.path().join("out"));
    let part = dir.join(LOCAL_PART);
    let job = engine
        .ops()
        .submit(JobSpec {
            kind: JobKind::Copy {
                sources: vec![VfsPath::local(root.path().join("source/file.txt"))],
                target: dir.clone(),
            },
            options: JobOptions::default(),
        })
        .expect("copy");
    tokio::time::timeout(Duration::from_secs(5), opened.notified())
        .await
        .expect("writer opened");
    assert!(part.path.exists());
    assert!(rc_ops::temp_name::is_active(&part));
    let fs: Arc<dyn Vfs> = Arc::new(LocalFs);
    for hidden in [false, true] {
        let rows = list_sorted(&fs, &dir, SortOrder::default(), hidden)
            .await
            .expect("list");
        assert!(!rows.iter().any(|e| e.name == LOCAL_PART));
        assert!(rows.iter().any(|e| e.name == ".orphan.ecpart"));
        assert!(rows.iter().any(|e| e.name == "old.rcpart"));
        assert_eq!(rows.iter().any(|e| e.name == ".ordinary"), hidden);
        let (rows, _) = engine
            .first_entries(&fs, &dir, SortOrder::default(), hidden)
            .await
            .expect("batched list");
        assert!(!rows.iter().any(|e| e.name == LOCAL_PART));
        assert!(rows.iter().any(|e| e.name == ".orphan.ecpart"));
    }
    let other = VfsPath::local(root.path().join("other"));
    assert!(
        list_sorted(&fs, &other, SortOrder::default(), false)
            .await
            .expect("other list")
            .iter()
            .any(|e| e.name == LOCAL_PART)
    );
    engine.ops().cancel(job.id).expect("cancel");
    release.notify_one();
    let done = tokio::time::timeout(Duration::from_secs(5), engine.ops().wait(job.id))
        .await
        .expect("copy stopped")
        .expect("snapshot");
    assert_eq!(done.state, JobState::Cancelled);
    assert!(!rc_ops::temp_name::is_active(&part));
    assert!(!part.path.exists());
    std::fs::write(&part.path, b"left by an interrupted session").expect("orphan");
    assert!(
        list_sorted(&fs, &dir, SortOrder::default(), false)
            .await
            .expect("orphan list")
            .iter()
            .any(|e| e.name == LOCAL_PART)
    );
}
