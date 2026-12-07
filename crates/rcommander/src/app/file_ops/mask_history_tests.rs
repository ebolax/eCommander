use super::*;
use crate::app::harness::{Harness, tree};

#[tokio::test]
async fn saved_mask_history_reopens_with_fifteen_trimmed_unique_entries() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("ecommander.db");
    let db = Db::open(&path).await.unwrap();
    let mut history = Vec::new();
    for index in 0..20 {
        mru::TRANSFER_MASKS.remember(&mut history, &format!("*.kind{index}"));
    }
    mru::TRANSFER_MASKS.remember(&mut history, "*.kind10");
    mru::TRANSFER_MASKS.save(&db, &history).await.unwrap();
    let reopened = Db::open(&path).await.unwrap();
    let restored = load(&reopened).await;
    assert_eq!(restored.len(), 15);
    assert_eq!(restored[0], "*.kind10");
    assert_eq!(restored[1], "*.kind19");
    assert!(!restored.iter().any(|mask| mask == "*.kind4"));
    assert_eq!(
        restored.iter().filter(|mask| *mask == "*.kind10").count(),
        1
    );
    let mut stored = vec!["  *.json  ".into(), "*.json".into(), "".into(), "  ".into()];
    stored.extend((0..20).map(|index| format!("*.kind{index}")));
    db.set(mru::TRANSFER_MASKS.key, &stored).await.unwrap();
    let cleaned = load(&db).await;
    assert_eq!(cleaned.len(), 15);
    assert_eq!(cleaned[0], "*.json");
    assert_eq!(cleaned[1], "*.kind0");
    assert_eq!(cleaned.last().unwrap(), "*.kind13");
}

#[tokio::test]
async fn copy_move_and_copy_here_share_recent_masks_on_ok_and_queue_but_not_cancel() {
    let left = tree(&[("file.json", "data")]);
    let right = tree(&[]);
    let mut harness = Harness::open(left.path(), right.path()).await;
    harness.app.db = Some(Db::open_in_memory().await.unwrap());
    harness.press("ArrowDown").await;
    harness.press("F5").await;
    harness
        .send(wrap(FileOpsMsg::FileMask("cancelled".into())))
        .await;
    harness.press("Escape").await;
    assert!(harness.app.file_ops.mask_history.is_empty());
    for (key, mask, queued) in [
        ("F5", "  *.json  ", false),
        ("F6", "*.* | node_modules/", true),
        ("Shift+F5", "*.json", false),
    ] {
        harness.press(key).await;
        assert!(harness.app.file_ops.dialog.is_some());
        harness.send(wrap(FileOpsMsg::FileMask(mask.into()))).await;
        let effects = harness
            .app
            .apply(wrap(FileOpsMsg::Start { background: queued }));
        assert!(
            effects
                .iter()
                .any(|effect| matches!(effect, Effect::Ops(_)))
        );
        assert!(
            effects
                .iter()
                .any(|effect| matches!(effect, Effect::Task(_)))
        );
        assert_eq!(harness.app.file_ops.mask_history[0], mask.trim());
    }
    assert_eq!(
        harness.app.file_ops.mask_history,
        vec!["*.json", "*.* | node_modules/"]
    );
}

#[tokio::test]
async fn history_selection_remains_editable_and_blank_values_do_not_create_records() {
    let left = tree(&[("file.json", "data")]);
    let right = tree(&[]);
    let mut harness = Harness::open(left.path(), right.path()).await;
    harness.app.file_ops.mask_history = vec!["*.json".into()];
    harness.press("ArrowDown").await;
    harness.press("F5").await;
    for mask in ["*.json", "*.json;*.txt", "   "] {
        harness.send(wrap(FileOpsMsg::FileMask(mask.into()))).await;
        assert_eq!(
            harness.app.file_ops.dialog.as_ref().unwrap().file_mask,
            mask
        );
    }
    let effects = harness
        .app
        .apply(wrap(FileOpsMsg::Start { background: false }));
    assert!(
        effects
            .iter()
            .any(|effect| matches!(effect, Effect::Ops(_)))
    );
    assert_eq!(harness.app.file_ops.mask_history, vec!["*.json"]);
}
