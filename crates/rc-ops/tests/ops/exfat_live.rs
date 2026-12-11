//! Explicitly selected external-volume regression: no access to existing user files.
use crate::support::Harness;
use rc_ops::{
    AT_ONCE, Backend, ConflictChoice, ErrorPolicy, JobKind, JobOptions, JobSpec, JobState,
};
use rc_vfs::{BackendId, LocalFs, TimeoutFs, Timeouts, Vfs, VfsPath};
use std::{
    fs::File,
    io::{Read, Seek, SeekFrom, Write},
    path::Path,
    sync::Arc,
    time::Duration,
};

fn create(path: &Path, mib: u64) {
    let mut file = File::create(path).unwrap();
    file.set_len(mib * 1024 * 1024).unwrap();
    file.write_all(b"eCommander copy regression start").unwrap();
    file.seek(SeekFrom::End(-32)).unwrap();
    file.write_all(b"eCommander copy regression end!!").unwrap();
    file.sync_all().unwrap();
}
fn identical(source: &Path, target: &Path) {
    assert_eq!(
        source.metadata().unwrap().len(),
        target.metadata().unwrap().len()
    );
    let (mut a, mut b) = (File::open(source).unwrap(), File::open(target).unwrap());
    let (mut left, mut right) = (vec![0; 1024 * 1024], vec![0; 1024 * 1024]);
    loop {
        let n = a.read(&mut left).unwrap();
        if n == 0 {
            break;
        }
        b.read_exact(&mut right[..n]).unwrap();
        assert_eq!(left[..n], right[..n]);
    }
}
fn copy(source: &Path, target: &Path) -> JobSpec {
    JobSpec {
        kind: JobKind::Copy {
            sources: vec![VfsPath::local(source)],
            target: VfsPath::local(target),
        },
        options: JobOptions {
            on_error: ErrorPolicy::Cancel,
            on_conflict: Some(ConflictChoice::Overwrite),
            ..Default::default()
        },
    }
}
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "writes 717 MiB and 16 MiB only in unique temporary directories; requires RC_TEST_EXFAT_DIR"]
async fn exfat_large_concurrent_copies() {
    run(false).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "copies 717 MiB and moves 16 MiB in unique temporary directories; requires RC_TEST_EXFAT_DIR"]
async fn exfat_copy_move_and_refresh() {
    run(true).await;
}

async fn run(moving: bool) {
    let volume = std::env::var_os("RC_TEST_EXFAT_DIR").expect("set RC_TEST_EXFAT_DIR");
    let target = tempfile::Builder::new()
        .prefix("ecommander-queue-test-")
        .tempdir_in(volume)
        .unwrap();
    assert!(
        !LocalFs
            .atomic_publish_supported(target.path())
            .await
            .unwrap(),
        "select a volume without exclusive rename"
    );
    let source = tempfile::tempdir().unwrap();
    let big = source.path().join("big.bin");
    let small = source.path().join("small.bin");
    create(&big, 717);
    create(&small, 16);
    let small_expected = std::fs::read(&small).unwrap();
    let h = Harness::start();
    // Match the engine: queue and panel each have a timed LocalFs, unlike the original probe.
    h.queue.register(
        BackendId::Local,
        Backend::new(Arc::new(TimeoutFs::new(
            Arc::new(LocalFs),
            Timeouts::default(),
        ))),
    );
    let panel = TimeoutFs::new(Arc::new(LocalFs), Timeouts::default());
    let large = h
        .queue
        .submit_into(copy(&big, target.path()), None, AT_ONCE)
        .unwrap()
        .id;
    tokio::time::timeout(Duration::from_secs(30), async {
        loop {
            let job = h.queue.job(large).unwrap();
            assert!(
                !job.state.is_finished(),
                "large copy ended before the second operation: {job:?}"
            );
            if job.progress.bytes_done > 0 {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();
    let mut small_job = copy(&small, target.path());
    if moving {
        small_job.kind = JobKind::Move {
            sources: vec![VfsPath::local(&small)],
            target: VfsPath::local(target.path()),
        };
    }
    let little = h.queue.submit_into(small_job, None, AT_ONCE).unwrap().id;
    let done = tokio::time::timeout(Duration::from_secs(600), h.queue.wait(little))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(done.state, JobState::Completed, "{done:?}");
    assert!(done.failures.is_empty(), "{done:?}");
    let before = h.queue.job(large).unwrap();
    let entries = panel
        .list(target.path())
        .await
        .expect("refresh while the large copy is active");
    assert!(
        entries.iter().any(|entry| entry.name == "small.bin"),
        "completed small file missing from refresh"
    );
    eprintln!(
        "Small operation complete; refresh sees small.bin; large copy state: {:?}",
        before.state
    );
    if moving {
        assert!(!small.exists(), "successful move removes its source");
        assert_eq!(
            std::fs::read(target.path().join("small.bin")).unwrap(),
            small_expected
        );
    } else {
        identical(&small, &target.path().join("small.bin"));
    }
    let done = tokio::time::timeout(Duration::from_secs(600), h.queue.wait(large))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(done.state, JobState::Completed, "{done:?}");
    assert!(done.failures.is_empty(), "{done:?}");
    identical(&big, &target.path().join("big.bin"));
    eprintln!("Concurrent operations completed with application timeouts; retrying overwrite");
    let retry = h
        .queue
        .submit_into(copy(&big, target.path()), None, AT_ONCE)
        .unwrap()
        .id;
    let done = tokio::time::timeout(Duration::from_secs(600), h.queue.wait(retry))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(done.state, JobState::Completed, "{done:?}");
    assert!(done.failures.is_empty(), "{done:?}");
    identical(&big, &target.path().join("big.bin"));
    assert!(std::fs::read_dir(target.path()).unwrap().all(|entry| {
        !entry
            .unwrap()
            .file_name()
            .to_string_lossy()
            .ends_with(".ecpart")
    }));
    eprintln!("Overwrite retry completed; full byte comparisons passed");
}
