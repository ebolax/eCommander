use super::*;

#[test]
fn geometry_changes_coalesce_and_stale_timeouts_cannot_save() {
    let mut state = WindowState::new(None);
    // A monotonic clock may report the same tick for consecutive window events.
    let now = Instant::now();
    state.observe_at(WindowChange::Resized(Size::new(1000.0, 700.0)), false, now);
    let old = state.save_deadline.unwrap();
    assert_eq!(old, now + SAVE_DELAY);
    state.observe_at(WindowChange::Resized(Size::new(1100.0, 750.0)), false, now);
    let latest = state.save_deadline.unwrap();
    assert!(latest > old);
    assert_eq!(state.take_save(old), None);
    assert_eq!(state.take_save(latest), Some(state.geometry()));
    assert_eq!(state.take_save(latest), None);
}

#[tokio::test]
async fn maximized_geometry_round_trips_and_restores_the_normal_size() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("ecommander.db");
    let db = Db::open(&path).await.unwrap();
    let mut state = WindowState::new(None);
    state.observe(WindowChange::Resized(Size::new(1000.0, 700.0)), false);
    state.observe(WindowChange::Moved(Point::new(80.0, 60.0)), false);
    state.observe(WindowChange::Resized(Size::new(1800.0, 1100.0)), true);
    let geometry = state.take_save(state.save_deadline.unwrap()).unwrap();
    save(&db, geometry).await.unwrap();
    let reopened = Db::open(&path).await.unwrap();
    let mut restored = WindowState::new(load(&reopened).await);
    let settings = restored.geometry().window_settings();
    assert!(settings.maximized);
    assert_eq!(settings.size, Size::new(1000.0, 700.0));
    assert_eq!(restored.geometry().position, Some((80.0, 60.0)));
    restored.observe(WindowChange::Resized(settings.size), false);
    let geometry = restored.take_save(restored.save_deadline.unwrap()).unwrap();
    save(&db, geometry).await.unwrap();
    assert!(!WindowState::new(load(&db).await).geometry().maximized);
}

#[test]
fn invalid_or_unchanged_reports_do_not_schedule_writes() {
    let mut state = WindowState::new(None);
    for change in [
        WindowChange::Resized(DEFAULT_SIZE),
        WindowChange::Resized(Size::ZERO),
        WindowChange::Resized(Size::new(f32::INFINITY, 800.0)),
        WindowChange::Moved(Point::new(f32::NAN, 0.0)),
    ] {
        state.observe(change, false);
    }
    assert_eq!(state.geometry(), Geometry::default());
    assert!(state.save_deadline.is_none());
}

#[test]
fn later_changes_restart_the_delay_but_invalid_or_unchanged_reports_do_not() {
    let mut state = WindowState::new(None);
    let now = Instant::now();
    let size = Size::new(1000.0, 700.0);
    state.observe_at(WindowChange::Resized(size), false, now);
    let first = state.save_deadline.unwrap();
    let later = now + Duration::from_millis(250);
    for change in [
        WindowChange::Resized(size),
        WindowChange::Resized(Size::ZERO),
        WindowChange::Moved(Point::new(f32::NAN, 0.0)),
    ] {
        state.observe_at(change, false, later);
        assert_eq!(state.save_deadline, Some(first));
    }
    state.observe_at(WindowChange::Moved(Point::new(80.0, 60.0)), false, later);
    let latest = state.save_deadline.unwrap();
    assert_eq!(latest, later + SAVE_DELAY);
    assert_eq!(state.take_save(first), None);
    let saved = state.take_save(latest).unwrap();
    assert_eq!((saved.width, saved.height), (1000.0, 700.0));
    assert_eq!(saved.position, Some((80.0, 60.0)));
}
