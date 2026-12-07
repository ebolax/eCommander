//! A sparse first disk exercises global offsets beyond ZIP32 without allocating gigabytes.

use crate::archive::{
    ArchiveSettings,
    test_support::{open_path, read},
};
use std::{
    io::{Cursor, Write},
    path::Path,
};

#[tokio::test]
async fn split_zip_local_offsets_above_four_gib_are_preserved_as_zip64() {
    let root = tempfile::tempdir().expect("tempdir");
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    writer
        .start_file("hello.txt", zip::write::SimpleFileOptions::default())
        .expect("header");
    writer.write_all(b"large offset payload").expect("data");
    let mut bytes = writer.finish().expect("zip").into_inner();
    let end = bytes
        .windows(4)
        .rposition(|part| part == b"PK\x05\x06")
        .expect("end");
    let central =
        u32::from_le_bytes(bytes[end + 16..end + 20].try_into().expect("offset")) as usize;
    bytes[end + 4..end + 6].copy_from_slice(&1u16.to_le_bytes());
    bytes[end + 6..end + 8].copy_from_slice(&1u16.to_le_bytes());
    bytes[central + 34..central + 36].copy_from_slice(&1u16.to_le_bytes());
    let mut first = std::fs::File::create(root.path().join("data.z01")).expect("first disk");
    first.write_all(b"PK\x07\x08").expect("split marker");
    first.set_len((1u64 << 32) + 4096).expect("sparse size");
    let last = root.path().join("data.zip");
    std::fs::write(&last, bytes).expect("last disk");
    let archive = open_path(last, ArchiveSettings::default()).await;
    assert_eq!(read(&archive, "/hello.txt").await, b"large offset payload");
    assert!(Path::new(&root.path().join("data.z01")).exists());
}
