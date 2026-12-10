use super::*;

#[test]
fn structured_stats_keep_discovered_bytes_separate_from_selected_entries() {
    let mut progress = crate::Progress {
        files_total: 3,
        files_done: 1,
        rclone: Some(super::super::Status {
            index: 2,
            count: 3,
            entry_name: "selected directory".into(),
            ..Default::default()
        }),
        ..Default::default()
    };
    apply_stats(
        &mut progress,
        &serde_json::json!({"stats": {
            "bytes": 120, "totalBytes": 240, "checks": 4, "deletes": 2, "errors": 1,
            "transfers": 7, "totalTransfers": 12,
            "transferring": [{"name": "file with spaces.txt", "bytes": 20, "size": 100}]
        }}),
        500,
    );
    assert_eq!((progress.bytes_done, progress.bytes_total), (620, 740));
    assert_eq!((progress.files_done, progress.files_total), (1, 3));
    assert_eq!(
        (progress.file_bytes_done, progress.file_bytes_total),
        (20, 100)
    );
    let status = progress.rclone.as_ref().unwrap();
    assert_eq!(status.entry_name, "selected directory");
    assert_eq!((status.transfers, status.total_transfers), (7, 12));
    assert_eq!(
        progress.current.as_ref().unwrap().path.to_str(),
        Some("file with spaces.txt")
    );
    assert_eq!(
        (
            status.index,
            status.count,
            status.checks,
            status.deletes,
            status.errors
        ),
        (2, 3, 4, 2, 1)
    );
    apply_stats(&mut progress, &serde_json::json!({"msg": "not stats"}), 0);
    assert_eq!(progress.bytes_done, 620);
    apply_stats(
        &mut progress,
        &serde_json::json!({"stats": {
            "transfers": 12, "totalTransfers": 12, "transferring": []
        }}),
        500,
    );
    let status = progress.rclone.as_ref().unwrap();
    assert_eq!(status.entry_name, "selected directory");
    assert_eq!((status.index, status.count), (2, 3));
    assert_eq!((status.transfers, status.total_transfers), (12, 12));
}
