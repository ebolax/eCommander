use super::*;
use crate::app::dialog_windows::DialogWindows;

#[tokio::test]
async fn delete_geometry_stays_compact_after_storage_and_window_reuse() {
    let root = tempfile::tempdir().unwrap();
    let db = Db::open(&root.path().join("ecommander.db")).await.unwrap();
    let kind = DialogWindow::Delete;
    for height in [240.0, 400.0, 180.0] {
        let old = Geometry {
            width: 720.0,
            height,
            position: Some((80.0, 60.0)),
            maximized: false,
        };
        db.set(kind.key(), &old).await.unwrap();
        let mut windows = DialogWindows::new(window::Id::unique(), load(&db).await);
        let geometry = windows.geometry(kind, Geometry::default());
        assert_eq!(geometry.height, 180.0);
        assert_eq!(geometry.position, old.position);
        assert_eq!(dialog_settings(kind, geometry).size.height, 180.0);

        let id = window::Id::unique();
        windows.opened(kind, id, geometry);
        let (_, closed) = windows.closed(id).unwrap();
        assert_eq!(closed, geometry);
        windows.park(kind, id);
        let next = windows.geometry(kind, Geometry::default());
        assert_eq!(windows.reopen(kind, next), Some(id));
        assert_eq!(windows.open_geometries()[0].1, geometry);

        db.set(kind.key(), &closed).await.unwrap();
        let loaded = load(&db).await;
        assert_eq!(
            loaded.iter().find(|(key, _)| *key == kind).unwrap().1,
            geometry
        );
    }
}

#[test]
fn dialog_minimum_does_not_change_the_main_window_minimum() {
    let small = Geometry {
        width: 300.0,
        height: 100.0,
        position: None,
        maximized: false,
    };
    let dialog = small
        .sanitized_for(DialogWindow::Delete.min_size())
        .unwrap();
    assert_eq!((dialog.width, dialog.height), (480.0, 160.0));
    let main = small.sanitized().unwrap();
    assert_eq!((main.width, main.height), (640.0, 400.0));
    assert!(
        Geometry {
            height: f32::NAN,
            ..small
        }
        .sanitized_for(DialogWindow::Delete.min_size())
        .is_none()
    );
}

#[tokio::test]
async fn old_progress_heights_are_replaced_with_compact_geometry() {
    let root = tempfile::tempdir().unwrap();
    let db = Db::open(&root.path().join("ecommander.db")).await.unwrap();
    let kind = DialogWindow::Progress(0);
    for height in [280.0, 400.0, 240.0] {
        db.set(
            kind.key(),
            &Geometry {
                width: 720.0,
                height,
                position: None,
                maximized: false,
            },
        )
        .await
        .unwrap();
        let windows = DialogWindows::new(window::Id::unique(), load(&db).await);
        let geometry = windows.geometry(kind, Geometry::default());
        assert_eq!(geometry.height, 240.0);
        assert_eq!(dialog_settings(kind, geometry).size.height, 240.0);
    }
}
