use super::*;
use std::{io::Write, sync::Arc, time::Duration};

fn source(dir: &Path, size: usize) -> PathBuf {
    let path = dir.join("source");
    let mut file = File::create(&path).expect("source");
    let block = vec![0x5a; 1024 * 1024];
    for _ in 0..size {
        file.write_all(&block).expect("source data");
    }
    path
}

#[test]
fn native_copy_preserves_data_but_starts_with_fresh_timestamps_and_permissions() {
    let dir = tempfile::tempdir().expect("dir");
    let source = source(dir.path(), 2);
    let old = SystemTime::UNIX_EPOCH + Duration::from_secs(1_500_000_000);
    fs::set_times(&source, FileTimes::new().set_created(old).set_modified(old)).expect("old times");
    fs::set_permissions(&source, Permissions::from_mode(0o444)).expect("readonly source");
    for round in 0..2 {
        let target = dir.path().join(format!("copy-{round}"));
        let started = SystemTime::now() - Duration::from_secs(1);
        let watch = CopyWatch::new();
        assert_eq!(
            copy(&source, &target, &watch).expect("native copy"),
            2 << 20
        );
        assert_eq!(watch.copied(), 2 << 20);
        assert_eq!(
            fs::read(&source).expect("source"),
            fs::read(&target).expect("target")
        );
        let meta = fs::metadata(&target).expect("target metadata");
        assert!(meta.created().expect("created") >= started);
        assert!(meta.modified().expect("modified") >= started);
        assert_eq!(meta.mode() & 0o777, 0o666 & !super::super::umask());
        fs::write(&target, b"independent changes").expect("write copied file");
        assert_eq!(fs::metadata(&source).expect("source").len(), 2 << 20);
        assert_eq!(
            fs::metadata(&source)
                .expect("source")
                .modified()
                .expect("mtime"),
            old
        );
    }
}

#[test]
fn existing_destinations_and_symlinks_are_never_modified_or_removed() {
    let dir = tempfile::tempdir().expect("dir");
    let source = source(dir.path(), 2);
    let victim = dir.path().join("existing");
    fs::write(&victim, b"keep this").expect("victim");
    let link = dir.path().join("link");
    std::os::unix::fs::symlink(&victim, &link).expect("link");
    for target in [&victim, &link] {
        let error = copy(&source, target, &CopyWatch::new()).expect_err("exclusive creation");
        assert_eq!(error.kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(fs::read(&victim).expect("victim"), b"keep this");
        assert!(fs::symlink_metadata(&link).expect("link").is_symlink());
    }
    let watch = CopyWatch::new();
    watch.cancel();
    let target = dir.path().join("cancelled");
    assert!(copy(&source, &target, &watch).is_err());
    assert!(!target.exists());
}

#[test]
fn clone_waits_for_resume_and_cancelled_wait_never_creates_output() {
    let dir = tempfile::tempdir().expect("dir");
    let source = source(dir.path(), 2);
    for cancel in [false, true] {
        let target = dir.path().join(format!("paused-{cancel}"));
        let watch = Arc::new(CopyWatch::new());
        watch.set_paused(true);
        std::thread::scope(|scope| {
            let _stop = crate::copy_watch::StopOnDrop::new(&watch);
            let worker = scope.spawn(|| copy(&source, &target, &watch));
            std::thread::sleep(Duration::from_millis(30));
            assert!(!target.exists());
            assert!(!worker.is_finished());
            if cancel {
                watch.cancel();
            } else {
                watch.set_paused(false);
            }
            let result = worker.join().expect("worker");
            if cancel {
                assert_eq!(
                    result.expect_err("cancel").raw_os_error(),
                    Some(nix::libc::ECANCELED)
                );
                assert!(!target.exists());
            } else {
                assert_eq!(result.expect("resumed clone"), 2 << 20);
                assert_eq!(watch.copied(), 2 << 20);
            }
        });
    }
}
