use std::path::Path;

use super::inner_name;
use crate::{
    Vfs,
    archive::{
        ArchiveFormat, Compression,
        test_support::{fixture, list, names, open, read},
    },
};

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_compressed_file_is_an_archive_of_one_entry() {
    let payload = b"single file payload\n".repeat(100);
    let cases = [
        ("single.txt.gz", Compression::Gzip, "single.txt"),
        ("single.txt.xz", Compression::Xz, "single.txt"),
        ("single.txt.bz2", Compression::Bzip2, "single.txt"),
        ("single.txt.zst", Compression::Zstd, "single.txt"),
        ("frames.txt.zst", Compression::Zstd, "frames.txt"),
    ];
    for (name, compression, inner) in cases {
        let fs = open(name).await;
        assert_eq!(fs.format(), ArchiveFormat::Single { compression }, "{name}");
        let entries = list(&fs, "/").await;
        assert_eq!(names(&entries), [inner], "{name}");
        assert_eq!(entries[0].size, payload.len() as u64, "{name}");
        let outer = std::fs::metadata(fixture(name)).expect(name);
        assert_eq!(entries[0].modified, outer.modified().ok(), "{name}");
        let item = fs
            .stat_detailed(Path::new(&format!("/{inner}")))
            .await
            .expect(name);
        assert_eq!(item.info.packed_size, Some(outer.len()), "{name}");
        assert_eq!(read(&fs, &format!("/{inner}")).await, payload, "{name}");
        let other = fs.stat(Path::new("/other.txt")).await;
        assert!(other.is_err(), "{name}: there is one entry only");
    }
}

#[test]
fn the_entry_is_the_name_without_the_suffix() {
    let cases = [
        ("notes.txt.gz", Compression::Gzip, "notes.txt"),
        ("NOTES.TXT.GZ", Compression::Gzip, "NOTES.TXT"),
        ("backup.tgz", Compression::Gzip, "backup.tar"),
        ("log.xz", Compression::Xz, "log"),
        ("data.tbz2", Compression::Bzip2, "data.tar"),
        ("data.bz2", Compression::Bzip2, "data"),
        ("dump.zst", Compression::Zstd, "dump"),
        // No known suffix: the last extension goes, or nothing.
        ("odd.bin", Compression::Gzip, "odd"),
        ("plain", Compression::Xz, "plain"),
        (".gz", Compression::Gzip, ".gz"),
    ];
    for (outer, compression, inner) in cases {
        assert_eq!(inner_name(outer, compression), inner, "{outer}");
    }
}

fn gzip(name: Option<&[u8]>, payload: &[u8]) -> Vec<u8> {
    use std::io::Write as _;
    let mut builder = flate2::GzBuilder::new();
    if let Some(name) = name {
        builder = builder.filename(name);
    }
    let mut encoder = builder.write(Vec::new(), flate2::Compression::default());
    encoder.write_all(payload).expect("compress");
    encoder.finish().expect("gzip")
}

#[tokio::test]
async fn gzip_header_name_takes_priority_and_missing_or_empty_names_fall_back() {
    use crate::archive::{
        ArchiveSettings,
        test_support::{open_path, temp_file},
    };
    let cases: &[(Option<&[u8]>, &str)] = &[
        (Some(b"sample-1.webp"), "sample-1.webp"),
        (None, "sample-1"),
        (Some(b""), "sample-1"),
        (
            Some("Gr\u{fc}\u{df}e.webp".as_bytes()),
            "Gr\u{fc}\u{df}e.webp",
        ),
        (Some(b"caf\xe9.webp"), "caf\u{e9}.webp"),
    ];
    for &(name, expected) in cases {
        let bytes = gzip(name, b"image payload");
        let (_dir, path) = temp_file("sample-1.gz", &bytes);
        let fs = open_path(path, ArchiveSettings::default()).await;
        assert_eq!(names(&list(&fs, "/").await), [expected]);
        assert_eq!(read(&fs, &format!("/{expected}")).await, b"image payload");
    }
}

#[tokio::test]
async fn gzip_keeps_the_first_members_name_when_streams_are_concatenated() {
    use crate::archive::{
        ArchiveSettings,
        test_support::{open_path, temp_file},
    };
    for (first_name, expected) in [
        (Some(b"first.txt".as_slice()), "first.txt"),
        (None, "outer"),
    ] {
        let mut bytes = gzip(first_name, b"first");
        bytes.extend(gzip(Some(b"second.txt"), b"second"));
        let (_dir, path) = temp_file("outer.gz", &bytes);
        let fs = open_path(path, ArchiveSettings::default()).await;
        assert_eq!(names(&list(&fs, "/").await), [expected]);
        assert_eq!(read(&fs, &format!("/{expected}")).await, b"firstsecond");
    }
}

#[tokio::test]
async fn unsafe_gzip_header_names_keep_the_shared_archive_safety_flags() {
    use crate::archive::{
        ArchiveSettings,
        test_support::{open_path, temp_file},
    };
    for name in [
        b"../outside.webp".as_slice(),
        b"/outside.webp",
        b"C:\\outside.webp",
        b"\\\\server\\share\\outside.webp",
    ] {
        let (_dir, path) = temp_file("outer.gz", &gzip(Some(name), b"payload"));
        let fs = open_path(path, ArchiveSettings::default()).await;
        let mut stack = vec![std::path::PathBuf::from("/")];
        let mut files = Vec::new();
        while let Some(dir) = stack.pop() {
            for item in fs.list_detailed(&dir).await.expect("list") {
                if item.entry.is_dir_like() {
                    stack.push(dir.join(&item.entry.name));
                } else {
                    files.push(item);
                }
            }
        }
        assert_eq!(files.len(), 1);
        assert!(files[0].info.unsafe_name.is_some());
        assert_eq!(files[0].info.stored_name.as_bytes(), name);
    }
}
