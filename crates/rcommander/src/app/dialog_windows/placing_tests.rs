use super::*;
use crate::app::dialog_windows::DialogWindows;

#[tokio::test]
async fn delete_geometry_stays_compact_after_storage_and_reopening() {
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
        let next = windows.geometry(kind, Geometry::default());
        windows.opening(kind, window::Id::unique(), next);
        assert_eq!(windows.kind_of(id), None);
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

#[tokio::test]
async fn job_error_uses_compact_height_and_preserves_custom_geometry() {
    let root = tempfile::tempdir().unwrap();
    let db = Db::open(&root.path().join("ecommander.db")).await.unwrap();
    let kind = DialogWindow::JobError;
    assert_eq!(kind.default_size(), Size::new(720.0, 140.0));
    assert_eq!(kind.min_size(), Size::new(520.0, 128.0));
    for (height, expected) in [
        (220.0, 140.0),
        (260.0, 140.0),
        (400.0, 140.0),
        (140.0, 140.0),
        (325.0, 325.0),
    ] {
        let saved = Geometry {
            width: 780.0,
            height,
            position: Some((75.0, 50.0)),
            maximized: false,
        };
        db.set(kind.key(), &saved).await.unwrap();
        let windows = DialogWindows::new(window::Id::unique(), load(&db).await);
        let geometry = windows.geometry(kind, Geometry::default());
        assert_eq!(
            geometry,
            Geometry {
                height: expected,
                ..saved
            }
        );
        assert_eq!(dialog_settings(kind, geometry).size.height, expected);
    }
}

#[test]
fn measured_forms_follow_content_without_saving_temporary_heights() {
    use crate::app::window_state::WindowChange;
    let mut windows = DialogWindows::default();
    let id = window::Id::unique();
    let kind = DialogWindow::Transfer;
    let geometry = windows.geometry(kind, Geometry::default());
    windows.opened(kind, id, geometry);
    assert_eq!(windows.fit_content(id, f32::NAN), None);
    let short = windows.fit_content(id, 140.5).unwrap();
    assert_eq!(short, Size::new(geometry.width, 173.0));
    windows.observe(id, WindowChange::Resized(short), false);
    assert_eq!(windows.fit_content(id, 140.5), None);
    assert_eq!(windows.open_geometries()[0].1, geometry);
    let tall = windows.fit_content(id, 2000.0).unwrap();
    assert_eq!(tall.height, 600.0);
    windows.observe(id, WindowChange::Resized(tall), false);
    assert_eq!(windows.closed(id).unwrap().1, geometry);
    assert_eq!(windows.fit_content(id, 180.0), None);
    let id = window::Id::unique();
    windows.opening(kind, id, geometry);
    let fitted = windows.fit_content(id, 10.0).unwrap();
    assert_eq!(fitted.height, kind.min_size().height);
    windows.observe(id, WindowChange::Resized(fitted), false);
    windows.observe(id, WindowChange::Resized(tall), true);
    assert_eq!(windows.fit_content(id, 220.0), None);
    let manual = Size::new(790.0, 315.0);
    windows.observe(id, WindowChange::Resized(manual), false);
    assert_eq!(windows.fit_content(id, 240.0), None);
    let saved = windows.closed(id).unwrap().1;
    assert_eq!((saved.width, saved.height), (manual.width, manual.height));
}

#[tokio::test]
async fn compact_defaults_replace_old_form_heights_but_leave_lists_and_custom_sizes_alone() {
    let root = tempfile::tempdir().unwrap();
    let db = Db::open(&root.path().join("ecommander.db")).await.unwrap();
    for kind in DialogWindow::ALL {
        let old = kind.former_heights();
        let height = old.first().copied().unwrap_or(400.0);
        let geometry = Geometry {
            width: 1000.0,
            height,
            ..Geometry::default()
        };
        db.set(kind.key(), &geometry).await.unwrap();
    }
    for (kind, geometry) in load(&db).await {
        let size = kind.default_size();
        assert!(size.height >= kind.min_size().height);
        if kind.former_heights().is_empty() {
            assert_eq!(geometry.height, 400.0_f32.max(kind.min_size().height));
        } else {
            assert_eq!(geometry.height, size.height);
        }
    }
    let kind = DialogWindow::NewItem;
    for (height, expected) in [(400.0, kind.default_size().height), (317.0, 317.0)] {
        let geometry = Geometry {
            height,
            ..Geometry::default()
        };
        db.set(kind.key(), &geometry).await.unwrap();
        let windows = DialogWindows::new(window::Id::unique(), load(&db).await);
        assert_eq!(windows.geometry(kind, Geometry::default()).height, expected);
    }
}

#[test]
fn properties_grows_with_metadata_and_caps_long_lists() {
    use crate::app::window_state::WindowChange;
    let mut windows = DialogWindows::default();
    let id = window::Id::unique();
    let kind = DialogWindow::Properties;
    let mut geometry = windows.geometry(kind, Geometry::default());
    geometry.height = 501.0;
    windows.opened(kind, id, geometry);
    let fitted = windows.fit_content(id, 680.0).unwrap();
    assert_eq!(fitted, Size::new(geometry.width, 712.0));
    windows.observe(id, WindowChange::Resized(fitted), false);
    assert_eq!(windows.fit_content(id, 1500.0).unwrap().height, 780.0);
}
