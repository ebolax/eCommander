use super::*;

#[tokio::test]
async fn volume_writer_backpatches_across_boundaries_and_preserves_sparse_gaps() {
    let root = tempfile::tempdir().expect("tempdir");
    let temp = root.path().join("archive.tmp");
    let (sent, _) = tokio::sync::watch::channel(0);
    let feed = Feed::new(
        std::sync::Arc::new(rc_vfs::MemoryFs::new()),
        crate::control::Control::default(),
        sent,
    )
    .expect("feed");
    tokio::task::spawn_blocking(move || {
        let mut writer = VolumeWriter::new(&temp, 7, 0, &feed).expect("writer");
        writer.seek(SeekFrom::Start(10)).expect("gap");
        writer.write_all(&[3; 50]).expect("body");
        writer.seek(SeekFrom::Start(3)).expect("backpatch");
        writer.write_all(b"header across volumes").expect("header");
        writer.seek(SeekFrom::End(2)).expect("end gap");
        writer.write_all(b"end").expect("tail");
        let ready = writer.finish().expect("finish");
        let mut actual = Vec::new();
        for index in 1..=ready.count {
            let part =
                std::fs::read(ready.stage.path().join(format!("new-{index}"))).expect("part");
            assert!(part.len() <= 7);
            actual.extend(part);
        }
        let mut expected = vec![0; 10];
        expected.extend([3; 50]);
        expected[3..3 + 21].copy_from_slice(b"header across volumes");
        expected.extend([0; 2]);
        expected.extend(b"end");
        assert_eq!(actual, expected);
        assert!(!temp.exists(), "no oversized single temporary archive");
    })
    .await
    .expect("worker");
}
