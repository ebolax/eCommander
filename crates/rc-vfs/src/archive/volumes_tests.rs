use super::*;
use crate::{
    ArchivePassword, ArchiveSettings, Vfs,
    archive::test_support::{fixture, local, open_path, read},
};
use std::{
    io::{Read, Seek, SeekFrom},
    path::Path,
};

fn payload() -> Vec<u8> {
    (0..180_000usize)
        .map(|i| ((i * 73 + i / 251) % 256) as u8)
        .collect()
}

#[tokio::test]
async fn independent_multivolume_archives_open_from_first_middle_and_last_parts() {
    for (folder, names, encrypted) in [
        ("7z", ["data.7z.001", "data.7z.002", "data.7z.003"], false),
        (
            "7z-encrypted",
            ["data.7z.001", "data.7z.002", "data.7z.003"],
            true,
        ),
        ("zip", ["data.z01", "data.z02", "data.zip"], false),
        ("zip64", ["data.z01", "data.z02", "data.zip"], false),
        ("zip-encrypted", ["data.z01", "data.z02", "data.zip"], true),
        ("rar4", ["data.rar", "data.r00", "data.r01"], false),
        (
            "rar5",
            ["data.part1.rar", "data.part2.rar", "data.part3.rar"],
            false,
        ),
        (
            "rar5-encrypted",
            ["data.part1.rar", "data.part2.rar", "data.part3.rar"],
            true,
        ),
    ] {
        for name in names {
            let path = fixture(&format!("multipart/{folder}/{name}"));
            let mut fs = open_path(path, ArchiveSettings::default()).await;
            if encrypted {
                fs = fs.with_password(ArchivePassword::new(secrecy::SecretString::from("secret")));
            }
            assert_eq!(
                read(&fs, "/payload.bin").await,
                payload(),
                "{folder}/{name}"
            );
            if folder != "rar4" {
                assert_eq!(
                    read(&fs, "/docs/readme.txt").await,
                    b"multipart fixture\n",
                    "{folder}/{name}"
                );
            }
        }
    }
}

#[tokio::test]
async fn missing_middle_or_last_volumes_fail_instead_of_using_a_cached_listing() {
    for (folder, names) in [
        ("7z", ["data.7z.001", "data.7z.002", "data.7z.003"]),
        ("zip", ["data.z01", "data.z02", "data.zip"]),
        ("rar4", ["data.rar", "data.r00", "data.r01"]),
        (
            "rar5",
            ["data.part1.rar", "data.part2.rar", "data.part3.rar"],
        ),
    ] {
        for missing in [1, 2] {
            let root = tempfile::tempdir().expect("tempdir");
            for name in names {
                std::fs::copy(
                    fixture(&format!("multipart/{folder}/{name}")),
                    root.path().join(name),
                )
                .expect("copy");
            }
            let fs = open_path(root.path().join(names[0]), ArchiveSettings::default()).await;
            fs.list(Path::new("/")).await.expect("initial listing");
            std::fs::remove_file(root.path().join(names[missing])).expect("remove part");
            let failed = match fs.open_read(Path::new("/payload.bin")).await {
                Err(_) => true,
                Ok(mut stream) => {
                    use tokio::io::AsyncReadExt;
                    stream.read_to_end(&mut Vec::new()).await.is_err()
                }
            };
            assert!(
                failed,
                "missing volume was accepted: {folder}/{}",
                names[missing]
            );
        }
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn volume_reader_seeks_across_part_boundaries_without_buffering_the_archive() {
    let root = tempfile::tempdir().expect("tempdir");
    let data: Vec<_> = (0..100_000).map(|i| (i % 251) as u8).collect();
    for (index, chunk) in data.chunks(7777).enumerate() {
        std::fs::write(root.path().join(format!("data.7z.{:03}", index + 1)), chunk).expect("part");
    }
    let source = Source::new(local(), &root.path().join("data.7z.002")).expect("source");
    tokio::task::spawn_blocking(move || {
        let mut reader = source.seekable().expect("open");
        for (offset, len) in [(7770, 40), (0, 20), (90_000, 10_000), (7000, 20_000)] {
            reader.seek(SeekFrom::Start(offset)).expect("seek");
            let mut bytes = vec![0; len];
            reader.read_exact(&mut bytes).expect("read");
            assert_eq!(bytes, data[offset as usize..offset as usize + len]);
        }
    })
    .await
    .expect("reader");
}

#[test]
fn first_and_logical_archive_paths_follow_the_volume_conventions() {
    for (path, first, logical) in [
        ("/a/x.7z.023", "/a/x.7z.001", "/a/x.7z"),
        ("/a/x.zip.001", "/a/x.zip.001", "/a/x.zip"),
        ("/a/x.part03.rar", "/a/x.part01.rar", "/a/x.rar"),
        ("/a/x.r01", "/a/x.rar", "/a/x.rar"),
        ("/a/x.z02", "/a/x.zip", "/a/x.zip"),
        ("/a/photo.2026", "/a/photo.2026", "/a/photo.2026"),
    ] {
        assert_eq!(first_volume(Path::new(path)), Path::new(first));
        assert_eq!(logical_path(Path::new(path)), Path::new(logical));
    }
}

#[tokio::test]
async fn a_final_zip_volume_without_its_preceding_disks_is_not_a_complete_archive() {
    for folder in ["zip", "zip64"] {
        let root = tempfile::tempdir().expect("tempdir");
        let path = root.path().join("data.zip");
        std::fs::copy(fixture(&format!("multipart/{folder}/data.zip")), &path)
            .expect("last volume");
        let result = crate::ArchiveFs::open(local(), path, ArchiveSettings::default()).await;
        assert!(
            result.is_err(),
            "an isolated final {folder} volume must fail before extraction"
        );
    }
}

#[tokio::test]
async fn volume_discovery_and_reads_stay_on_the_original_vfs_backend() {
    use std::sync::Arc;
    use tokio::io::AsyncWriteExt;
    for (folder, first) in [
        ("7z", "data.7z.001"),
        ("zip", "data.zip"),
        ("rar5", "data.part1.rar"),
    ] {
        let memory = Arc::new(crate::MemoryFs::new());
        memory
            .mkdir(Path::new("/virtual-volumes"), false)
            .await
            .expect("mkdir");
        for entry in std::fs::read_dir(fixture(&format!("multipart/{folder}"))).expect("fixtures") {
            let entry = entry.expect("entry");
            let path = Path::new("/virtual-volumes").join(entry.file_name());
            let mut stream = memory
                .open_write(&path, crate::WriteMode::CreateNew)
                .await
                .expect("write");
            stream
                .write_all(&std::fs::read(entry.path()).expect("fixture bytes"))
                .await
                .expect("bytes");
            stream.shutdown().await.expect("close");
        }
        let fs = crate::ArchiveFs::open(
            memory,
            Path::new("/virtual-volumes").join(first),
            ArchiveSettings::default(),
        )
        .await
        .expect("detect")
        .expect("archive");
        assert_eq!(read(&fs, "/payload.bin").await, payload(), "{folder}");
    }
}
