use crate::{
    ButtonBarStoreError, DURABLE_TABLES, Db, MAX_BUTTON_BAR_NAME, MAX_BUTTON_BAR_SPEC,
    MAX_BUTTON_BARS,
};

async fn db() -> Db {
    Db::open_in_memory().await.expect("open")
}

const EMPTY: &str = r#"{"version":1,"items":[]}"#;

#[test]
fn the_table_is_durable() {
    assert!(
        DURABLE_TABLES
            .iter()
            .any(|(name, _)| *name == "button_bars"),
        "a person makes and removes the bars"
    );
}

#[tokio::test]
async fn the_first_start_has_the_bar_default() {
    let db = db().await;
    let bars = db.button_bars().await.expect("read");
    assert_eq!(bars.len(), 1);
    assert_eq!(bars[0].name, "Default");
    assert!(bars[0].spec.contains("panel.refresh"));
    let spec: serde_json::Value = serde_json::from_str(&bars[0].spec).expect("spec");
    let views: Vec<_> = spec["items"].as_array().expect("items")[2..5]
        .iter()
        .map(|item| {
            item["action"]["command"]["command"]
                .as_str()
                .expect("command")
        })
        .collect();
    assert_eq!(views, ["view_full", "view_brief", "view_thumbnails"]);
    let selection: Vec<_> = spec["items"].as_array().expect("items")[6..11]
        .iter()
        .map(|item| {
            item["action"]["command"]["command"]
                .as_str()
                .expect("command")
        })
        .collect();
    assert_eq!(
        selection,
        [
            "panel.select_all",
            "panel.deselect_all",
            "panel.select_by_mask",
            "panel.deselect_by_mask",
            "panel.invert_selection",
        ]
    );
    let archives: Vec<_> = spec["items"].as_array().expect("items")[12..14]
        .iter()
        .map(|item| {
            item["action"]["command"]["command"]
                .as_str()
                .expect("archive command")
        })
        .collect();
    assert_eq!(archives, ["archive.pack_here", "archive.extract_here"]);
}

#[tokio::test]
async fn the_previous_archive_seed_is_refreshed_without_overwriting_customizations() {
    let db = db().await;
    let previous = super::spec_for_rows(super::PRE_HERE_ROWS);
    db.save_button_bar(Some(1), "Default", &previous.to_string())
        .await
        .expect("old default");
    let other = db
        .save_button_bar(None, "Other", &previous.to_string())
        .await
        .expect("other bar");
    super::refresh_default(db.json_store()).expect("refresh");
    let refreshed = db.button_bar(1).await.expect("read").expect("default");
    let spec: serde_json::Value = serde_json::from_str(&refreshed.spec).expect("spec");
    assert_eq!(spec, super::spec_for_rows(super::DEFAULT_BUTTON_BAR_ROWS));
    super::refresh_default(db.json_store()).expect("repeat");
    assert_eq!(db.button_bar(1).await.expect("read"), Some(refreshed));
    assert_eq!(db.button_bar(other.id).await.expect("read"), Some(other));

    let mut custom = previous.clone();
    custom["items"][12]["tooltip"] = serde_json::json!("Pack to the other panel");
    let customized = db
        .save_button_bar(Some(1), "Default", &custom.to_string())
        .await
        .expect("customize");
    super::refresh_default(db.json_store()).expect("keep custom");
    assert_eq!(db.button_bar(1).await.expect("read"), Some(customized));
    let renamed = db
        .save_button_bar(Some(1), "My tools", &previous.to_string())
        .await
        .expect("rename");
    super::refresh_default(db.json_store()).expect("keep renamed");
    assert_eq!(db.button_bar(1).await.expect("read"), Some(renamed));
}

#[tokio::test]
async fn the_previous_view_seed_is_refreshed_without_overwriting_customizations() {
    let db = db().await;
    let previous = super::spec_for_rows(super::PRE_SELECTION_ROWS);
    db.save_button_bar(Some(1), "Default", &previous.to_string())
        .await
        .expect("previous default");
    super::refresh_default(db.json_store()).expect("refresh");
    let bar = db.button_bar(1).await.expect("read").expect("default");
    let spec: serde_json::Value = serde_json::from_str(&bar.spec).expect("spec");
    assert_eq!(spec, super::spec_for_rows(super::DEFAULT_BUTTON_BAR_ROWS));

    let mut custom = previous;
    custom["items"][2]["tooltip"] = serde_json::json!("My full view");
    let bar = db
        .save_button_bar(Some(1), "Default", &custom.to_string())
        .await
        .expect("customize");
    super::refresh_default(db.json_store()).expect("refresh");
    assert_eq!(db.button_bar(1).await.expect("read"), Some(bar));
}

#[tokio::test]
async fn an_untouched_legacy_bar_is_refreshed_on_reopen() {
    let dir = std::env::temp_dir().join(format!("rc-db-toolbar-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("folder");
    let path = dir.join(crate::DB_FILE);
    let db = Db::open(&path).await.expect("open");
    db.save_button_bar(
        Some(1),
        "Default",
        &super::legacy_default_spec().to_string(),
    )
    .await
    .expect("legacy seed");
    drop(db);

    let db = Db::open(&path).await.expect("reopen");
    let bar = db.button_bar(1).await.expect("read").expect("default");
    let spec: serde_json::Value = serde_json::from_str(&bar.spec).expect("spec");
    assert_eq!(spec, super::spec_for_rows(super::DEFAULT_BUTTON_BAR_ROWS));
    super::refresh_default(db.json_store()).expect("repeat");
    assert_eq!(db.button_bar(1).await.expect("read"), Some(bar));
    drop(db);
    std::fs::remove_dir_all(dir).expect("cleanup");
}

#[tokio::test]
async fn refreshing_the_default_preserves_customizations() {
    let db = db().await;
    let mut custom = super::legacy_default_spec();
    custom["items"][2]["tooltip"] = serde_json::json!("My brief view");
    let bar = db
        .save_button_bar(Some(1), "Default", &custom.to_string())
        .await
        .expect("customize");
    super::refresh_default(db.json_store()).expect("refresh");
    assert_eq!(db.button_bar(1).await.expect("read"), Some(bar));

    let bar = db
        .save_button_bar(
            Some(1),
            "My tools",
            &super::legacy_default_spec().to_string(),
        )
        .await
        .expect("rename");
    super::refresh_default(db.json_store()).expect("refresh");
    assert_eq!(db.button_bar(1).await.expect("read"), Some(bar));
}

#[tokio::test]
async fn a_bar_is_stored_read_changed_renamed_and_deleted() {
    let db = db().await;
    let made = db
        .save_button_bar(None, "Tools", EMPTY)
        .await
        .expect("save");
    assert_eq!(made.name, "Tools");
    assert_eq!(made.spec, EMPTY);
    let read = db.button_bar(made.id).await.expect("read").expect("there");
    assert_eq!(read, made);

    let spec = r#"{"version":1,"items":[{"type":"separator"}]}"#;
    let changed = db
        .save_button_bar(Some(made.id), "Tools", spec)
        .await
        .expect("change");
    assert_eq!(changed.id, made.id);
    assert_eq!(changed.spec, spec);

    let renamed = db
        .rename_button_bar(made.id, "More tools")
        .await
        .expect("rename");
    assert_eq!(renamed.name, "More tools");

    assert!(db.delete_button_bar(made.id).await.expect("delete"));
    assert!(!db.delete_button_bar(made.id).await.expect("delete again"));
    assert!(db.button_bar(made.id).await.expect("read").is_none());
}

#[tokio::test]
async fn a_name_is_taken_without_regard_to_case() {
    let db = db().await;
    let error = db
        .save_button_bar(None, "DEFAULT", EMPTY)
        .await
        .expect_err("taken");
    assert!(error.is_unique_violation(), "{error}");
}

#[tokio::test]
async fn names_and_specs_that_do_not_fit_are_refused() {
    let db = db().await;
    for name in ["", "tab\there", &"x".repeat(MAX_BUTTON_BAR_NAME + 1)] {
        let error = db
            .save_button_bar(None, name, EMPTY)
            .await
            .expect_err("no name");
        assert!(matches!(error, ButtonBarStoreError::Name { .. }), "{error}");
    }
    let large = format!("{{\"pad\":\"{}\"}}", "x".repeat(MAX_BUTTON_BAR_SPEC));
    let error = db
        .save_button_bar(None, "Large", &large)
        .await
        .expect_err("too large");
    assert!(matches!(error, ButtonBarStoreError::SpecTooLarge { .. }));
    let error = db.rename_button_bar(1, "").await.expect_err("no name");
    assert!(matches!(error, ButtonBarStoreError::Name { .. }));
}

#[tokio::test]
async fn an_unknown_bar_is_not_found() {
    let db = db().await;
    let error = db
        .save_button_bar(Some(999), "Gone", EMPTY)
        .await
        .expect_err("not there");
    assert!(matches!(error, ButtonBarStoreError::NotFound { id: 999 }));
    let error = db
        .rename_button_bar(999, "Gone")
        .await
        .expect_err("not there");
    assert!(matches!(error, ButtonBarStoreError::NotFound { id: 999 }));
}

#[tokio::test]
async fn at_most_64_bars_are_kept() {
    let db = db().await;
    // The migration made "Default".
    for index in 1..MAX_BUTTON_BARS {
        db.save_button_bar(None, &format!("Bar {index}"), EMPTY)
            .await
            .expect("room");
    }
    let error = db
        .save_button_bar(None, "One too many", EMPTY)
        .await
        .expect_err("full");
    assert!(matches!(
        error,
        ButtonBarStoreError::TooMany {
            max: MAX_BUTTON_BARS
        }
    ));
}

#[tokio::test]
async fn compare_button_is_added_after_sync_only_to_the_untouched_previous_default() {
    let db = db().await;
    let previous = super::spec_for_rows(super::PRE_COMPARE_ROWS);
    db.save_button_bar(Some(1), "Default", &previous.to_string())
        .await
        .unwrap();
    let other = db
        .save_button_bar(None, "Other", &previous.to_string())
        .await
        .unwrap();
    super::refresh_default(db.json_store()).unwrap();
    let updated = db.button_bar(1).await.unwrap().unwrap();
    let spec: serde_json::Value = serde_json::from_str(&updated.spec).unwrap();
    assert_eq!(spec, super::spec_for_rows(super::DEFAULT_BUTTON_BAR_ROWS));
    let rows = super::DEFAULT_BUTTON_BAR_ROWS;
    let sync = rows
        .iter()
        .position(|row| *row == Some("sync.open_dialog"))
        .unwrap();
    assert_eq!(rows[sync + 1], Some("compare.select_differences"));
    super::refresh_default(db.json_store()).unwrap();
    assert_eq!(db.button_bar(1).await.unwrap(), Some(updated));
    assert_eq!(db.button_bar(other.id).await.unwrap(), Some(other));
    let mut custom = previous.clone();
    custom["items"][0]["tooltip"] = serde_json::json!("Custom refresh");
    let stored = db
        .save_button_bar(Some(1), "Default", &custom.to_string())
        .await
        .unwrap();
    super::refresh_default(db.json_store()).unwrap();
    assert_eq!(db.button_bar(1).await.unwrap(), Some(stored));
    let renamed = db
        .save_button_bar(Some(1), "My tools", &previous.to_string())
        .await
        .unwrap();
    super::refresh_default(db.json_store()).unwrap();
    assert_eq!(db.button_bar(1).await.unwrap(), Some(renamed));
}
