use std::path::Path;

use secrecy::SecretString;
use tokio::io::AsyncReadExt;

use super::*;
use crate::{
    Vfs,
    archive::test_support::{code, fixture, local, open as open_fixture, read},
};

fn password(text: &str) -> ArchivePassword {
    ArchivePassword::new(SecretString::from(text))
}

#[tokio::test]
async fn rar4_stored_entries_and_empty_files_read() {
    let fs = open_fixture("stored-rar4.rar").await;
    assert_eq!(fs.format(), super::super::ArchiveFormat::Rar);
    assert_eq!(read(&fs, "/docs/hello.txt").await, b"hello rar4\n");
    assert_eq!(read(&fs, "/empty.txt").await, b"");
}

#[tokio::test]
async fn rar5_solid_entries_stream_and_can_be_read_backwards() {
    let fs = open_fixture("solid-rar5.rar").await;
    for (path, pattern) in [
        ("/second.bin", "second pattern\n"),
        ("/first.bin", "first pattern\n"),
        ("/second.bin", "second pattern\n"),
    ] {
        assert_eq!(read(&fs, path).await, pattern.repeat(65536).as_bytes());
    }
    assert_eq!(read(&fs, "/docs/hello.txt").await, b"hello rar5\n");
    assert_eq!(read(&fs, "/empty.txt").await, b"");
    assert!(matches!(
        fs.stat(Path::new("/link.txt")).await.expect("link").kind,
        crate::EntryKind::Symlink { .. }
    ));
    assert_eq!(
        code(fs.open_read(Path::new("/link.txt")).await),
        "unsupported"
    );
}

#[tokio::test]
async fn encrypted_rar5_headers_and_content_follow_the_password_flow() {
    for name in ["encrypted-rar5.rar", "encrypted-header-rar5.rar"] {
        let fs = open_fixture(name).await;
        let result = match fs.list(Path::new("/")).await {
            Err(error) => Err(error),
            Ok(_) => fs.open_read(Path::new("/docs/hello.txt")).await.map(|_| ()),
        };
        assert_eq!(code(result), "password_required", "{name}");
        let fs = fs.with_password(password("incorrect"));
        let result = match fs.list(Path::new("/")).await {
            Err(error) => Err(error),
            Ok(_) => fs.open_read(Path::new("/docs/hello.txt")).await.map(|_| ()),
        };
        assert_eq!(code(result), "password_wrong", "{name}");
        let fs = fs.with_password(password("test-password"));
        assert_eq!(read(&fs, "/docs/hello.txt").await, b"hello rar5\n");
    }
}

#[tokio::test]
async fn original_unsafe_names_remain_flagged() {
    let fs = open_fixture("unsafe-rar4.rar").await;
    let items = fs.list_detailed(Path::new("/")).await.expect("listing");
    assert_eq!(items.len(), 2);
    assert!(items.iter().all(|item| item.info.unsafe_name.is_some()));
}

#[tokio::test]
async fn rar_limits_reject_entries_and_decoder_memory() {
    for (limits, expected) in [
        (
            ArchiveLimits {
                max_entries: 1,
                ..ArchiveLimits::default()
            },
            "archive_limit",
        ),
        (
            ArchiveLimits {
                max_unpacked_size: 1,
                ..ArchiveLimits::default()
            },
            "archive_limit",
        ),
        (
            ArchiveLimits {
                max_decoder_memory: 1,
                ..ArchiveLimits::default()
            },
            "archive_decoder_memory",
        ),
    ] {
        let fs = super::super::ArchiveFs::open(
            local(),
            fixture("solid-rar5.rar"),
            ArchiveSettings {
                limits,
                ..ArchiveSettings::default()
            },
        )
        .await
        .expect("detect")
        .expect("RAR");
        assert_eq!(code(fs.list(Path::new("/")).await), expected);
    }
}

#[tokio::test]
async fn cancelling_a_rar_read_does_not_break_a_later_read() {
    let fs = open_fixture("solid-rar5.rar").await;
    let mut stream = fs.open_read(Path::new("/second.bin")).await.expect("open");
    let mut bytes = [0; 32];
    stream.read_exact(&mut bytes).await.expect("first bytes");
    drop(stream);
    assert_eq!(
        read(&fs, "/first.bin").await,
        "first pattern\n".repeat(65536).as_bytes()
    );
}

#[tokio::test]
async fn damaged_rar_is_reported() {
    let root = tempfile::tempdir().expect("tempdir");
    let mut bytes = std::fs::read(fixture("stored-rar4.rar")).expect("fixture");
    let pos = bytes
        .windows(11)
        .position(|part| part == b"hello rar4\n")
        .expect("content");
    bytes[pos] ^= 1;
    let path = root.path().join("damaged.rar");
    std::fs::write(&path, bytes).expect("write");
    let fs = super::super::ArchiveFs::open(local(), path, ArchiveSettings::default())
        .await
        .expect("detect")
        .expect("RAR");
    let result = match fs.open_read(Path::new("/docs/hello.txt")).await {
        Err(error) => Err(error),
        Ok(mut stream) => stream
            .read_to_end(&mut Vec::new())
            .await
            .map(|_| ())
            .map_err(|error| io_error(error, Path::new("/docs/hello.txt"))),
    };
    assert_eq!(code(result), "archive_damaged");
}
