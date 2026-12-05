use std::time::Instant;

use rc_engine::{FileDialog, PanelId};

use super::*;
use crate::app::harness::{Harness, tree};

#[tokio::test]
async fn a_native_drop_back_uses_the_target_panel_and_keeps_all_sources() {
    let left = tree(&[("file.txt", "test"), ("folder/", "")]);
    let right = tree(&[]);
    for shift in [false, true] {
        let mut harness = Harness::open(left.path(), right.path()).await;
        harness.press("ArrowDown").await;
        let names = vec!["file.txt".to_owned(), "folder".to_owned()];
        assert!(harness.app.own_drag(PanelId::Left, &names).is_some());
        let paths = names
            .iter()
            .map(|name| left.path().join(name))
            .collect::<Vec<_>>();
        // AppKit may announce completion before winit delivers the drop's files.
        harness.app.own_ended(DragOutcome::Ended);
        let pointer = Some(Pointer {
            across: 0.8,
            down: 0.5,
            shift,
        });
        assert!(harness.app.own_dropped(&paths, pointer).is_some());
        let dialog = harness
            .app
            .file_ops
            .dialog
            .as_ref()
            .expect("transfer dialog");
        assert_eq!(dialog.panel, PanelId::Left);
        assert_eq!(dialog.count, 2);
        assert_eq!(
            dialog.kind,
            if shift {
                FileDialog::Move
            } else {
                FileDialog::Copy
            }
        );
        assert!(harness.app.drag.own.is_none());
    }
}

#[tokio::test]
async fn returning_to_the_source_panel_does_not_submit_a_transfer() {
    let root = tree(&[("file.txt", "test")]);
    let mut harness = Harness::headless(root.path()).await;
    harness
        .app
        .own_drag(PanelId::Left, &["file.txt".to_owned()]);
    let effects = harness
        .app
        .own_dropped(
            &[root.path().join("file.txt")],
            Some(Pointer {
                across: 0.2,
                down: 0.5,
                shift: false,
            }),
        )
        .expect("own drop");
    assert!(effects.is_empty());
    assert!(harness.app.file_ops.dialog.is_none());
}

#[test]
fn other_files_and_late_drops_are_not_mistaken_for_the_native_session() {
    let now = Instant::now();
    let path = PathBuf::from("/tmp/source.txt");
    let own = OwnDrag {
        from: PanelId::Left,
        names: vec!["source.txt".to_owned()],
        paths: vec![path.clone()],
        ended: Some(now),
    };
    assert!(own.takes(&[path.clone()], now));
    assert!(!own.takes(&[PathBuf::from("/tmp/other.txt")], now));
    assert!(!own.takes(&[], now));
    assert!(!own.takes(&[path], now + LATE + Duration::from_millis(1)));
}
