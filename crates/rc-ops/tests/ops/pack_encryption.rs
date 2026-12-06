//! Encryption is applied to the completed archive without putting secrets in job metadata.

use crate::support::Harness;
use rc_ops::{DEFAULT_LIST, JobKind, JobOptions, JobSpec, JobState, PackFormat, PackSettings};
use rc_vfs::{ArchiveFs, ArchivePassword, ArchiveSettings, LocalFs, Vfs, VfsPath};
use secrecy::SecretString;
use std::{path::Path, sync::Arc};
use tokio::io::AsyncReadExt;

const PASSWORD: &str = "pack-secret-canary";

#[tokio::test]
async fn pack_encryption_round_trips_zip_and_solid_and_non_solid_7z() {
    for (format, solid, level) in [
        (PackFormat::Zip, false, 0),
        (PackFormat::Zip, false, 6),
        (PackFormat::SevenZ, false, 6),
        (PackFormat::SevenZ, true, 6),
        (PackFormat::SevenZ, true, 0),
    ] {
        let root = tempfile::tempdir().expect("tempdir");
        let src = root.path().join("source");
        std::fs::create_dir(&src).expect("mkdir");
        std::fs::write(src.join("payload.txt"), "private content\n".repeat(16384))
            .expect("payload");
        std::fs::write(src.join("empty.txt"), b"").expect("empty");
        let target = root
            .path()
            .join(format!("encrypted.{}", format.extension()));
        let harness = Harness::start();
        harness.local();
        let spec = JobSpec {
            kind: JobKind::Pack {
                sources: vec![VfsPath::local(&src)],
                target: VfsPath::local(&target),
                settings: PackSettings {
                    format,
                    solid,
                    level,
                    ..PackSettings::default()
                },
            },
            options: JobOptions::default(),
        };
        let queued = harness
            .queue
            .submit_with_pack_password(spec, None, DEFAULT_LIST, Some(SecretString::from(PASSWORD)))
            .expect("submit");
        let done = harness.finish(queued.id).await;
        assert_eq!(
            done.state,
            JobState::Completed,
            "{format:?}/{solid}/{level}: {:?}",
            done.failures
        );
        assert!(done.failures.is_empty(), "{:?}", done.failures);
        let metadata = format!(
            "{queued:?}{done:?}{:?}{}",
            harness.events(),
            serde_json::to_string(&done).expect("json")
        );
        assert!(!metadata.contains(PASSWORD));
        let fs = ArchiveFs::open(
            Arc::new(LocalFs::new()) as Arc<dyn Vfs>,
            &target,
            ArchiveSettings::default(),
        )
        .await
        .expect("open")
        .expect("archive");
        let listing = fs.list(Path::new("/")).await;
        if format == PackFormat::SevenZ {
            assert_eq!(
                listing.as_ref().expect_err("encrypted filenames").code(),
                "password_required"
            );
        } else {
            assert!(listing.is_ok(), "ZIP filenames remain visible");
        }
        let result = match listing {
            Err(error) => Err(error),
            Ok(_) => fs
                .open_read(Path::new("/source/payload.txt"))
                .await
                .map(|_| ()),
        };
        assert_eq!(
            result.expect_err("needs password").code(),
            "password_required"
        );
        let wrong = fs.with_password(ArchivePassword::new(SecretString::from("wrong")));
        let result = match wrong.list(Path::new("/")).await {
            Err(error) => Err(error),
            Ok(_) => wrong
                .open_read(Path::new("/source/payload.txt"))
                .await
                .map(|_| ()),
        };
        assert_eq!(result.expect_err("wrong password").code(), "password_wrong");
        let fs = wrong.with_password(ArchivePassword::new(SecretString::from(PASSWORD)));
        for (name, expected) in [
            ("payload.txt", "private content\n".repeat(16384)),
            ("empty.txt", String::new()),
        ] {
            let mut reader = fs
                .open_read(&Path::new("/source").join(name))
                .await
                .expect("read");
            let mut bytes = Vec::new();
            reader.read_to_end(&mut bytes).await.expect("content");
            assert_eq!(bytes, expected.as_bytes());
        }
    }
}

#[tokio::test]
async fn pack_encryption_rejects_tar_instead_of_writing_plaintext() {
    let harness = Harness::start();
    let spec = JobSpec {
        kind: JobKind::Pack {
            sources: vec![VfsPath::local("/source")],
            target: VfsPath::local("/output.tar"),
            settings: PackSettings {
                format: PackFormat::Tar,
                ..PackSettings::default()
            },
        },
        options: JobOptions::default(),
    };
    let result = harness.queue.submit_with_pack_password(
        spec,
        None,
        DEFAULT_LIST,
        Some(SecretString::from(PASSWORD)),
    );
    assert_eq!(
        result.expect_err("unsupported encryption").code(),
        "unsupported"
    );
    assert!(harness.queue.jobs().is_empty());
}
