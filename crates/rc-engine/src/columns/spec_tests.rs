use super::*;
use crate::{ListMode, SortKey, SortOrder};
use serde_json::json;

#[test]
fn stored_sets_drop_comment_columns_without_losing_other_fields_or_masks() {
    let saved = json!({
        "version": 1,
        "columns": [
            {"field": "name", "title": "Filename", "width": 300},
            {"field": "comment", "title": "Notes", "width": 240},
            {"field": "size", "width": 96, "align": "right"}
        ],
        "masks": ["/project/*"]
    });
    let spec = ColumnSetSpec::parse(&saved.to_string()).unwrap();
    assert_eq!(spec.columns.len(), 2);
    assert_eq!(spec.columns[0].field, Field::Name);
    assert_eq!(spec.columns[0].title.as_deref(), Some("Filename"));
    assert_eq!(spec.columns[0].width, 300);
    assert_eq!(spec.columns[1].field, Field::Size);
    assert_eq!(spec.columns[1].align, Align::Right);
    assert_eq!(spec.masks, ["/project/*"]);
    assert!(!spec.to_json().unwrap().contains("comment"));
    // New command input must not recreate a removed column.
    assert!(ColumnSetSpec::from_value(saved).is_err());
}

#[test]
fn comment_only_saved_sets_use_name_but_empty_and_invalid_sets_still_fail() {
    let mut saved = json!({"version": 1, "columns": [{"field": "comment", "width": 240}]});
    let spec = ColumnSetSpec::parse(&saved.to_string()).unwrap();
    assert_eq!(spec, ColumnSetSpec::of(&[Field::Name]));
    saved["columns"] = json!([]);
    assert!(ColumnSetSpec::parse(&saved.to_string()).is_err());
    saved["columns"] = json!([{"field": "unknown", "width": 240}]);
    assert!(ColumnSetSpec::parse(&saved.to_string()).is_err());
}

#[test]
fn legacy_comment_modes_and_sorts_load_as_supported_values() {
    let mode: ListMode = serde_json::from_value(json!("comments")).unwrap();
    let sort: SortOrder =
        serde_json::from_value(json!({"key": "comment", "descending": true})).unwrap();
    assert_eq!(mode, ListMode::Full);
    assert_eq!(sort.key, SortKey::Name);
    assert!(sort.descending);
    assert_eq!(serde_json::to_value(mode).unwrap(), json!("full"));
    assert_eq!(serde_json::to_value(sort).unwrap()["key"], json!("name"));
}
