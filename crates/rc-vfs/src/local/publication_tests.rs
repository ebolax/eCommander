use super::*;
use std::sync::{Arc, mpsc};
use std::time::Duration;

#[test]
fn unsupported_rename_fallback_publishes_regular_bytes_without_overwriting() {
    let root = tempfile::tempdir().unwrap();
    let stage = root.path().join(".file.ecpart");
    let target = root.path().join("file");
    for data in [vec![], vec![7; 31], vec![3; 2 * 1024 * 1024]] {
        fs::write(&stage, &data).unwrap();
        let watch = CopyWatch::new();
        copy_stage(&stage, &target, &watch, false).unwrap();
        assert_eq!(fs::read(&target).unwrap(), data);
        assert_eq!(watch.copied(), data.len() as u64);
        assert!(!stage.exists());
        fs::write(&stage, b"second").unwrap();
        assert_eq!(
            copy_stage(&stage, &target, &CopyWatch::new(), true)
                .unwrap_err()
                .kind(),
            io::ErrorKind::AlreadyExists
        );
        assert_eq!(fs::read(&target).unwrap(), data);
        assert_eq!(fs::read(&stage).unwrap(), b"second");
        fs::remove_file(&stage).unwrap();
        fs::remove_file(&target).unwrap();
    }
}

#[test]
fn cancellation_and_nonregular_sources_never_remove_existing_entries() {
    let root = tempfile::tempdir().unwrap();
    let stage = root.path().join(".file.ecpart");
    let target = root.path().join("file");
    fs::write(&stage, b"source").unwrap();
    let watch = CopyWatch::new();
    watch.cancel();
    assert_eq!(
        copy_stage(&stage, &target, &watch, false)
            .unwrap_err()
            .raw_os_error(),
        Some(nix::libc::ECANCELED)
    );
    assert!(!target.exists());
    assert_eq!(fs::read(&stage).unwrap(), b"source");
    let link = root.path().join("link");
    std::os::unix::fs::symlink(&stage, &link).unwrap();
    assert!(copy_stage(&stage, &link, &CopyWatch::new(), true).is_err());
    assert!(fs::symlink_metadata(&link).unwrap().is_symlink());
    assert!(copy_stage(&link, &target, &CopyWatch::new(), true).is_err());
    assert!(copy_stage(root.path(), &target, &CopyWatch::new(), true).is_err());
    assert!(!target.exists());
}

#[test]
fn paused_publication_resumes_or_cancels_without_starting_output() {
    for cancel in [false, true] {
        let root = tempfile::tempdir().unwrap();
        let stage = root.path().join(".file.ecpart");
        let target = root.path().join("file");
        fs::write(&stage, b"source").unwrap();
        let watch = Arc::new(CopyWatch::new());
        watch.set_paused(true);
        let (finished, result) = mpsc::channel();
        let worker = {
            let (stage, target, watch) = (stage.clone(), target.clone(), Arc::clone(&watch));
            std::thread::spawn(move || {
                finished
                    .send(copy_stage(&stage, &target, &watch, false))
                    .unwrap();
            })
        };
        assert!(result.recv_timeout(Duration::from_millis(100)).is_err());
        assert!(!target.exists());
        if cancel {
            watch.cancel();
        } else {
            watch.set_paused(false);
        }
        let ended = result.recv_timeout(Duration::from_secs(2)).unwrap();
        worker.join().unwrap();
        if cancel {
            assert!(ended.is_err());
            assert!(stage.exists());
            assert!(!target.exists());
        } else {
            ended.unwrap();
            assert!(!stage.exists());
            assert_eq!(fs::read(&target).unwrap(), b"source");
        }
    }
}

#[test]
fn failed_output_cleanup_leaves_replacements_untouched() {
    let root = tempfile::tempdir().unwrap();
    let target = root.path().join("file");
    fs::write(&target, b"partial").unwrap();
    let output = Output {
        path: target.clone(),
        file: File::open(&target).unwrap(),
        keep: false,
    };
    fs::rename(&target, root.path().join("old-partial")).unwrap();
    fs::write(&target, b"foreign").unwrap();
    drop(output);
    assert_eq!(fs::read(&target).unwrap(), b"foreign");
}

#[test]
fn requested_verification_reads_back_the_published_file() {
    let root = tempfile::tempdir().unwrap();
    let stage = root.path().join(".file.ecpart");
    let target = root.path().join("file");
    let bytes = vec![19; 512 * 1024 + 7];
    fs::write(&stage, &bytes).unwrap();
    let watch = CopyWatch::new();
    copy_stage(&stage, &target, &watch, true).unwrap();
    assert_eq!(fs::read(&target).unwrap(), bytes);
    assert!(!stage.exists());
    assert_eq!(watch.copied(), 2 * bytes.len() as u64);
}

#[test]
fn live_descriptor_guard_tracks_written_output_and_refuses_renamed_or_replaced_paths() {
    let root = tempfile::tempdir().unwrap();
    let target = root.path().join("file");
    let mut file = OpenOptions::new()
        .read(true)
        .write(true)
        .create_new(true)
        .open(&target)
        .unwrap();
    let guard = Output {
        path: target.clone(),
        file: file.try_clone().unwrap(),
        keep: false,
    };
    file.write_all(&vec![11; 512 * 1024]).unwrap();
    file.sync_all().unwrap();
    assert!(same_file(&target, &file).unwrap());
    let moved = root.path().join("moved");
    fs::rename(&target, &moved).unwrap();
    assert!(same_file(&moved, &file).unwrap());
    fs::write(&target, b"replacement").unwrap();
    assert!(!same_file(&target, &file).unwrap());
    drop(guard);
    assert_eq!(fs::read(&target).unwrap(), b"replacement");
    let owned = Output {
        path: moved.clone(),
        file,
        keep: false,
    };
    drop(owned);
    assert!(!moved.exists());
}

#[tokio::test]
#[ignore = "writes only to a unique temporary directory on the volume selected by RC_TEST_EXFAT_DIR"]
async fn publication_on_explicitly_selected_volume() {
    use crate::{LocalFs, Vfs, VfsError};
    let volume = std::env::var_os("RC_TEST_EXFAT_DIR")
        .expect("set RC_TEST_EXFAT_DIR to the mounted test volume");
    let root = tempfile::Builder::new()
        .prefix("ecommander-exfat-test-")
        .tempdir_in(volume)
        .unwrap();
    for verify in [false, true] {
        for size in [0, 31, 2 * 1024 * 1024] {
            let stage = root.path().join("stage.bin");
            let target = root.path().join("target.bin");
            let data: Vec<_> = (0..size).map(|n| (n % 251) as u8).collect();
            fs::write(&stage, &data).unwrap();
            let result = LocalFs
                .publish_no_replace(&stage, &target, Arc::new(CopyWatch::new()), verify)
                .await;
            assert!(result.is_ok(), "verify={verify}, size={size}: {result:?}");
            assert_eq!(fs::read(&target).unwrap(), data);
            assert!(!stage.exists());
            fs::write(&stage, b"second copy").unwrap();
            assert!(matches!(
                LocalFs
                    .publish_no_replace(&stage, &target, Arc::new(CopyWatch::new()), verify)
                    .await,
                Err(VfsError::AlreadyExists { .. })
            ));
            assert_eq!(fs::read(&target).unwrap(), data);
            assert_eq!(fs::read(&stage).unwrap(), b"second copy");
            fs::remove_file(stage).unwrap();
            fs::remove_file(target).unwrap();
        }
    }
}

#[test]
fn direct_copy_preserves_source_and_existing_targets_with_or_without_verification() {
    let root = tempfile::tempdir().unwrap();
    let source = root.path().join("source");
    let target = root.path().join("target");
    let data = vec![37; 17 * 1024 * 1024 + 19];
    fs::write(&source, &data).unwrap();
    for verify in [false, true] {
        let watch = CopyWatch::new();
        assert_eq!(
            copy_file(&source, &target, &watch, verify).unwrap(),
            data.len() as u64
        );
        assert_eq!(
            watch.copied(),
            data.len() as u64 * if verify { 2 } else { 1 }
        );
        assert_eq!(fs::read(&target).unwrap(), data);
        assert!(!watch.is_flushing());
        assert_eq!(fs::read(&source).unwrap(), data);
        assert_eq!(
            copy_file(&source, &target, &watch, verify)
                .unwrap_err()
                .kind(),
            io::ErrorKind::AlreadyExists
        );
        fs::remove_file(&target).unwrap();
        let watch = CopyWatch::new();
        watch.cancel();
        assert!(copy_file(&source, &target, &watch, verify).is_err());
        assert!(!target.exists());
        assert!(source.exists());
    }
}

#[test]
fn speed_limit_paces_one_pass_volume_copy() {
    let root = tempfile::tempdir().unwrap();
    let from = root.path().join("source");
    let to = root.path().join("target");
    let data = vec![8; 32 * 1024];
    fs::write(&from, &data).unwrap();
    let watch = CopyWatch::with_pacer(Arc::new(crate::CopyPacer::new(std::num::NonZeroU32::new(
        128,
    ))));
    let started = std::time::Instant::now();
    copy_file(&from, &to, &watch, true).unwrap();
    assert!(started.elapsed() >= Duration::from_millis(245));
    assert_eq!(fs::read(to).unwrap(), data);
    assert!(from.exists());
}
