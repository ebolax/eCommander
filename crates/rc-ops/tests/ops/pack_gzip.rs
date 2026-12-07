//! Direct gzip output is a single stream, readable by the system gzip and the archive VFS.

use crate::support::Harness;
use rc_ops::{ErrorPolicy, JobKind, JobOptions, JobSpec, JobState, PackFormat, PackSettings};
use rc_vfs::{ArchiveFormat, ArchiveFs, ArchiveSettings, Compression, LocalFs, Vfs, VfsPath};
use std::{fs, io::Read, path::Path, process::Command, sync::Arc};
use tokio::io::AsyncReadExt;

fn spec(sources: &[&Path], target: &Path, each: bool) -> JobSpec {
    JobSpec {
        kind: JobKind::Pack {
            sources: sources.iter().map(VfsPath::local).collect(),
            target: VfsPath::local(target),
            settings: PackSettings {
                format: PackFormat::Gzip,
                each_own_archive: each,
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
async fn gzip_unpack_restores_the_header_filename_or_uses_the_outer_stem() {
    use std::io::Write as _;
    for (name, expected) in [(Some("sample-1.webp"), "sample-1.webp"), (None, "sample-1")] {
        let root = tempfile::tempdir().expect("tempdir");
        let archive = root.path().join("sample-1.gz");
        let target = root.path().join("out");
        let mut builder = flate2::GzBuilder::new();
        if let Some(name) = name {
            builder = builder.filename(name);
        }
        let mut encoder = builder.write(
            fs::File::create(&archive).expect("create"),
            flate2::Compression::default(),
        );
        encoder
            .write_all(b"original image bytes")
            .expect("compress");
        encoder.finish().expect("gzip");
        let harness = Harness::start();
        harness.local();
        let done = harness
            .run(JobSpec {
                kind: JobKind::Extract {
                    archives: vec![VfsPath::local(&archive)],
                    target: VfsPath::local(&target),
                    settings: rc_ops::ExtractSettings::default(),
                },
                options: JobOptions {
                    on_error: ErrorPolicy::Skip,
                    ..JobOptions::default()
                },
            })
            .await;
        assert_eq!(done.state, JobState::Completed, "{:?}", done.failures);
        assert!(done.failures.is_empty(), "{:?}", done.failures);
        assert_eq!(
            fs::read(target.join(expected)).expect("extracted filename"),
            b"original image bytes"
        );
        assert_eq!(fs::read_dir(&target).expect("output").count(), 1);
    }
}

#[tokio::test]
async fn gzip_single_file_and_empty_file_round_trip_without_a_tar_container() {
    for (name, payload) in [
        (
            "data.txt",
            "direct gzip payload\n".repeat(8192).into_bytes(),
        ),
        ("empty.txt", Vec::new()),
    ] {
        for level in [0, 9] {
            let root = tempfile::tempdir().expect("tempdir");
            let source = root.path().join(&name);
            let target = root.path().join(format!("{name}.gz"));
            fs::write(&source, &payload).expect("source");
            let harness = Harness::start();
            harness.local();
            let mut job = spec(&[&source], &target, false);
            let JobKind::Pack { settings, .. } = &mut job.kind else {
                panic!("pack");
            };
            settings.level = level;
            let done = harness.run(job).await;
            assert_eq!(done.state, JobState::Completed, "{:?}", done.failures);
            assert!(done.failures.is_empty(), "{:?}", done.failures);
            let output = Command::new("/usr/bin/gzip")
                .args(["-dc", "--"])
                .arg(&target)
                .output()
                .expect("system gzip");
            assert!(output.status.success(), "{:?}", output.stderr);
            assert_eq!(output.stdout, payload);
            let mut decoder = flate2::read::GzDecoder::new(fs::File::open(&target).expect("gzip"));
            assert_eq!(
                decoder.header().expect("header").filename(),
                Some(name.as_bytes())
            );
            let mut decoded = Vec::new();
            decoder.read_to_end(&mut decoded).expect("decode");
            assert_eq!(decoded, payload);
            let archive = ArchiveFs::open(
                Arc::new(LocalFs::new()) as Arc<dyn Vfs>,
                &target,
                ArchiveSettings::default(),
            )
            .await
            .expect("detect")
            .expect("archive");
            assert_eq!(
                archive.format(),
                ArchiveFormat::Single {
                    compression: Compression::Gzip
                }
            );
            let mut stream = archive
                .open_read(&Path::new("/").join(name))
                .await
                .expect("VFS stream");
            let mut decoded = Vec::new();
            stream.read_to_end(&mut decoded).await.expect("VFS content");
            assert_eq!(decoded, payload);
            assert_eq!(fs::read(&source).expect("source retained"), payload);
        }
    }
}

#[tokio::test]
async fn gzip_multiple_files_require_separate_streams() {
    let root = tempfile::tempdir().expect("tempdir");
    let a = root.path().join("a.txt");
    let b = root.path().join("b.txt");
    fs::write(&a, b"alpha").expect("a");
    fs::write(&b, b"beta").expect("b");
    let harness = Harness::start();
    harness.local();
    let target = root.path().join("out");
    let error = harness
        .queue
        .submit(spec(&[&a, &b], &target, false))
        .expect_err("one file per stream");
    assert_eq!(error.code(), "unsupported");
    let done = harness.run(spec(&[&a, &b], &target, true)).await;
    assert!(done.failures.is_empty(), "{:?}", done.failures);
    for (name, expected) in [
        ("a.txt.gz", b"alpha".as_slice()),
        ("b.txt.gz", b"beta".as_slice()),
    ] {
        let output = Command::new("/usr/bin/gzip")
            .arg("-dc")
            .arg(target.join(name))
            .output()
            .expect("gzip");
        assert!(output.status.success());
        assert_eq!(output.stdout, expected);
    }
}

#[tokio::test]
async fn gzip_refuses_folders_without_deleting_sources_or_replacing_output() {
    let root = tempfile::tempdir().expect("tempdir");
    let source = root.path().join("folder");
    fs::create_dir(&source).expect("folder");
    fs::write(source.join("keep.txt"), b"keep").expect("child");
    let target = root.path().join("folder.gz");
    fs::write(&target, b"existing output").expect("existing");
    let harness = Harness::start();
    harness.local();
    let mut job = spec(&[&source], &target, false);
    let JobKind::Pack { settings, .. } = &mut job.kind else {
        panic!("pack");
    };
    settings.overwrite = true;
    settings.delete_sources = true;
    let done = harness.run(job).await;
    assert!(!done.failures.is_empty(), "folders need tar.gz");
    assert_eq!(
        fs::read(source.join("keep.txt")).expect("child retained"),
        b"keep"
    );
    assert_eq!(
        fs::read(&target).expect("old output retained"),
        b"existing output"
    );
    assert_eq!(
        fs::read_dir(root.path()).expect("root").count(),
        2,
        "no temporary files remain"
    );
}
