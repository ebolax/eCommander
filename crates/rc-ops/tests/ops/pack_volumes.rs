//! Numbered ZIP/7z output sets round-trip through ordinary extraction, including encryption.

use crate::support::Harness;
use rc_ops::{
    DEFAULT_LIST, ErrorPolicy, ExtractSettings, JobKind, JobOptions, JobSpec, JobState, PackFormat,
    PackSettings,
};
use rc_vfs::{ArchivePassword, VfsPath};
use std::{fs, path::Path};

fn payload() -> Vec<u8> {
    (0..200_000usize)
        .map(|i| ((i * 73 + i / 251) % 256) as u8)
        .collect()
}

#[tokio::test]
async fn archive_updates_never_rewrite_only_one_physical_volume() {
    let fixtures =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../rc-vfs/tests/fixtures/archives/multipart");
    for (folder, selected) in [("zip", "data.zip"), ("7z", "data.7z.001")] {
        let root = tempfile::tempdir().expect("tempdir");
        let harness = Harness::start();
        harness.local();
        let mut originals = Vec::new();
        for entry in fs::read_dir(fixtures.join(folder)).expect("fixtures") {
            let entry = entry.expect("entry");
            let path = root.path().join(entry.file_name());
            let bytes = fs::read(entry.path()).expect("bytes");
            fs::write(&path, &bytes).expect("copy");
            originals.push((path, bytes));
        }
        let done = harness
            .run(JobSpec {
                kind: JobKind::ArchiveUpdate {
                    archive: VfsPath::local(root.path().join(selected)),
                    add: Vec::new(),
                    under: String::new(),
                    remove: vec![0],
                    settings: rc_ops::UpdateSettings::default(),
                },
                options: JobOptions {
                    on_error: ErrorPolicy::Skip,
                    ..JobOptions::default()
                },
            })
            .await;
        assert_eq!(done.failures.len(), 1);
        assert_eq!(done.failures[0].code, "archive_not_modifiable");
        for (path, bytes) in originals {
            assert_eq!(fs::read(path).expect("original volume"), bytes);
        }
    }
}

#[tokio::test]
async fn multipart_move_keeps_sources_on_failure_and_removes_them_only_after_publication() {
    let root = tempfile::tempdir().expect("tempdir");
    let harness = Harness::start();
    harness.local();
    let source = root.path().join("payload.bin");
    fs::write(&source, payload()).expect("source");
    let target = root.path().join("data.zip");
    let first = root.path().join("data.zip.001");
    fs::write(&first, b"old part").expect("old");
    for size in [1, 32 * 1024] {
        let mut job = pack(&source, &target, PackFormat::Zip, Some(size));
        let JobKind::Pack { settings, .. } = &mut job.kind else {
            panic!("pack");
        };
        settings.delete_sources = true;
        let done = harness.run(job).await;
        assert!(!done.failures.is_empty());
        assert_eq!(fs::read(&source).expect("source preserved"), payload());
        assert_eq!(fs::read(&first).expect("old preserved"), b"old part");
    }
    let mut job = pack(&source, &target, PackFormat::Zip, Some(32 * 1024));
    let JobKind::Pack { settings, .. } = &mut job.kind else {
        panic!("pack");
    };
    settings.delete_sources = true;
    settings.overwrite = true;
    let done = harness.run(job).await;
    assert!(done.failures.is_empty(), "{:?}", done.failures);
    assert!(!source.exists());
    assert!(first.is_file());
    assert!(root.path().join("data.zip.002").is_file());
}

#[tokio::test]
#[ignore = "requires the independent 7zz command on PATH"]
async fn multipart_output_is_readable_by_independent_7zip() {
    for format in [PackFormat::Zip, PackFormat::SevenZ] {
        for encrypted in [false, true] {
            let root = tempfile::tempdir().expect("tempdir");
            let harness = Harness::start();
            harness.local();
            let source = root.path().join("payload.bin");
            fs::write(&source, payload()).expect("source");
            let target = root.path().join(format!("data.{}", format.extension()));
            let queued = harness
                .queue
                .submit_with_pack_password(
                    pack(&source, &target, format, Some(32 * 1024)),
                    None,
                    DEFAULT_LIST,
                    encrypted.then(|| secrecy::SecretString::from("secret")),
                )
                .expect("submit");
            assert!(harness.finish(queued.id).await.failures.is_empty());
            let first = root.path().join(format!("data.{}.001", format.extension()));
            let output = std::process::Command::new("7zz")
                .args(["t", "-psecret", "--"])
                .arg(first)
                .output()
                .expect("7zz");
            assert!(
                output.status.success(),
                "{format:?}/{encrypted}: {}{}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            );
        }
    }
}

fn pack(source: &Path, target: &Path, format: PackFormat, size: Option<u64>) -> JobSpec {
    JobSpec {
        kind: JobKind::Pack {
            sources: vec![VfsPath::local(source)],
            target: VfsPath::local(target),
            settings: PackSettings {
                format,
                level: 0,
                volume_size: size,
                ..PackSettings::default()
            },
        },
        options: JobOptions {
            on_error: ErrorPolicy::Skip,
            ..JobOptions::default()
        },
    }
}

#[tokio::test]
async fn numbered_pack_volumes_round_trip_with_passwords_and_selected_all_parts() {
    for format in [PackFormat::Zip, PackFormat::SevenZ] {
        for encrypted in [false, true] {
            let root = tempfile::tempdir().expect("tempdir");
            let source = root.path().join("payload.bin");
            fs::write(&source, payload()).expect("source");
            let target = root.path().join(format!("data.{}", format.extension()));
            let harness = Harness::start();
            harness.local();
            let password = encrypted.then(|| secrecy::SecretString::from("secret"));
            let queued = harness
                .queue
                .submit_with_pack_password(
                    pack(&source, &target, format, Some(32 * 1024)),
                    None,
                    DEFAULT_LIST,
                    password,
                )
                .expect("submit");
            let done = harness.finish(queued.id).await;
            assert_eq!(done.state, JobState::Completed, "{:?}", done.failures);
            assert!(done.failures.is_empty(), "{:?}", done.failures);
            assert!(!target.exists(), "split output has numbered filenames");
            let mut parts: Vec<_> = fs::read_dir(root.path())
                .expect("parts")
                .map(|entry| entry.expect("part").path())
                .filter(|path| path != &source)
                .collect();
            parts.sort();
            assert!(parts.len() > 2);
            assert!(
                parts
                    .iter()
                    .all(|path| fs::metadata(path).expect("size").len() <= 32 * 1024)
            );
            if encrypted {
                harness.on_event(|queue, event| {
                    if matches!(
                        &event.change,
                        rc_ops::JobChange::Question {
                            question: rc_ops::Question::Password { .. }
                        }
                    ) {
                        queue
                            .answer_password(
                                event.job,
                                Some(ArchivePassword::new(secrecy::SecretString::from("secret"))),
                            )
                            .expect("password");
                    }
                });
            }
            let out = root.path().join("out");
            // Passing every part must unpack one logical archive, never duplicate its entries.
            let done = harness
                .run(JobSpec {
                    kind: JobKind::Extract {
                        archives: parts.iter().map(VfsPath::local).collect(),
                        target: VfsPath::local(&out),
                        settings: ExtractSettings::default(),
                    },
                    options: if encrypted {
                        JobOptions::default()
                    } else {
                        JobOptions {
                            on_error: ErrorPolicy::Skip,
                            ..JobOptions::default()
                        }
                    },
                })
                .await;
            assert!(done.failures.is_empty(), "{:?}", done.failures);
            assert_eq!(done.progress.files_done, 1);
            assert_eq!(
                fs::read(out.join("payload.bin")).expect("extracted"),
                payload()
            );
        }
    }
}

#[tokio::test]
async fn overwriting_a_volume_set_removes_stale_parts_and_preserves_a_separate_single_archive() {
    let root = tempfile::tempdir().expect("tempdir");
    let harness = Harness::start();
    harness.local();
    let source = root.path().join("payload.bin");
    fs::write(&source, payload()).expect("source");
    let target = root.path().join("data.zip");
    fs::write(&target, b"separate archive").expect("single");
    let done = harness
        .run(pack(&source, &target, PackFormat::Zip, Some(32 * 1024)))
        .await;
    assert!(done.failures.is_empty(), "{:?}", done.failures);
    let first = root.path().join("data.zip.001");
    let old = fs::read(&first).expect("old first");
    let done = harness
        .run(pack(&source, &target, PackFormat::Zip, Some(64 * 1024)))
        .await;
    assert!(
        !done.failures.is_empty(),
        "existing parts require overwrite"
    );
    assert_eq!(fs::read(&first).expect("first retained"), old);
    fs::write(&source, b"small replacement").expect("small source");
    let mut job = pack(&source, &target, PackFormat::Zip, Some(64 * 1024));
    let JobKind::Pack { settings, .. } = &mut job.kind else {
        panic!("pack");
    };
    settings.overwrite = true;
    let done = harness.run(job).await;
    assert!(done.failures.is_empty(), "{:?}", done.failures);
    assert!(!root.path().join("data.zip.002").exists());
    assert_eq!(
        fs::read(&target).expect("single retained"),
        b"separate archive"
    );
}

#[tokio::test]
async fn native_zip_and_rar_volume_sets_extract_with_paths_and_own_folder_names() {
    let fixtures =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../rc-vfs/tests/fixtures/archives/multipart");
    for (folder, selected) in [
        ("zip", "data.z02"),
        ("rar4", "data.r00"),
        ("rar5", "data.part2.rar"),
    ] {
        let root = tempfile::tempdir().expect("tempdir");
        let harness = Harness::start();
        harness.local();
        let done = harness
            .run(JobSpec {
                kind: JobKind::Extract {
                    archives: vec![VfsPath::local(fixtures.join(folder).join(selected))],
                    target: VfsPath::local(root.path()),
                    settings: ExtractSettings {
                        own_folder: true,
                        ..ExtractSettings::default()
                    },
                },
                options: JobOptions {
                    on_error: ErrorPolicy::Skip,
                    ..JobOptions::default()
                },
            })
            .await;
        assert!(done.failures.is_empty(), "{folder}: {:?}", done.failures);
        assert_eq!(
            fs::read(root.path().join("data/payload.bin")).expect("payload"),
            (0..180_000usize)
                .map(|i| ((i * 73 + i / 251) % 256) as u8)
                .collect::<Vec<_>>()
        );
    }
}

#[tokio::test]
async fn invalid_volume_sizes_formats_and_source_overlap_are_rejected() {
    let harness = Harness::start();
    harness.local();
    for (source, format, size) in [
        ("/source", PackFormat::Tar, 1024),
        ("/source", PackFormat::Zip, 0),
        ("/data.zip.001", PackFormat::Zip, 1024),
    ] {
        assert!(
            harness
                .queue
                .submit(pack(
                    Path::new(source),
                    Path::new("/data.zip"),
                    format,
                    Some(size)
                ))
                .is_err()
        );
    }
}
