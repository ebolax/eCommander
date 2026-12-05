use super::*;

#[tokio::test]
async fn default_spec_matches_the_persisted_seed() {
    let db = rc_db::Db::open_in_memory().await.expect("open");
    let stored = db.button_bar(1).await.expect("read").expect("default");
    let spec: BarSpec = serde_json::from_str(&stored.spec).expect("valid spec");
    assert_eq!(spec, default_spec());
    let keymap = crate::Keymap::default();
    for row in DEFAULT_ROWS.iter().flatten() {
        assert!(keymap.bindings().iter().any(|entry| entry.name == *row));
    }
}
