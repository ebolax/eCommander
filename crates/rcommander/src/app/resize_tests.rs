use super::*;
use crate::app::harness::{Harness, tree};
use rc_engine::{ColumnSetSpec, EngineEvent, Field as ColumnField, ListMode, PanelId};
use serde_json::json;

#[tokio::test]
async fn size_format_persists_on_reopen_and_invalid_stored_values_use_binary() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("ecommander.db");
    let db = Db::open(&path).await.unwrap();
    assert_eq!(load(db.clone()).await.3, SizeFormat::Binary);
    for (value, expected) in [
        ("binary", SizeFormat::Binary),
        ("decimal", SizeFormat::Decimal),
        ("bytes", SizeFormat::Bytes),
    ] {
        db.set(SIZE_FORMAT_KEY, value).await.unwrap();
        let reopened = Db::open(&path).await.unwrap();
        assert_eq!(load(reopened).await.3, expected);
    }
    for value in [json!("invalid"), json!(123), json!(null)] {
        db.set(SIZE_FORMAT_KEY, &value).await.unwrap();
        assert_eq!(load(db.clone()).await.3, SizeFormat::Binary);
    }
}

#[tokio::test]
async fn applying_size_format_updates_shared_panel_layout_without_changing_custom_views() {
    let root = tree(&[("file.txt", "data")]);
    let db = Db::open_in_memory().await.unwrap();
    let mut harness = Harness::on_db(root.path(), db.clone()).await;
    harness.app.db = Some(db.clone());
    let rc_engine::Outcome::ColumnSets(saved) = harness
        .app
        .engine
        .dispatch(Command::CreateColumnSet {
            name: "Sizes".into(),
            spec: ColumnSetSpec::of(&[ColumnField::Name, ColumnField::Size]),
        })
        .await
        .unwrap()
    else {
        panic!("column set")
    };
    let rc_engine::ColumnSetsOutcome::Saved { id: set } = *saved else {
        panic!("saved")
    };
    harness
        .app
        .engine
        .dispatch(Command::SetListMode {
            panel: Some(PanelId::Left),
            mode: ListMode::Custom { set },
        })
        .await
        .unwrap();
    for (value, expected) in [
        ("decimal", SizeFormat::Decimal),
        ("bytes", SizeFormat::Bytes),
        ("binary", SizeFormat::Binary),
    ] {
        harness
            .app
            .engine
            .dispatch(Command::SetSetting {
                key: SIZE_FORMAT_KEY.into(),
                value: json!(value),
            })
            .await
            .unwrap();
        let effects = harness
            .app
            .apply(Message::Engine(EngineEvent::SettingChanged {
                key: SIZE_FORMAT_KEY.into(),
            }));
        assert!(
            effects
                .iter()
                .any(|effect| matches!(effect, Effect::Task(_))),
            "live reload must be scheduled"
        );
        let (columns, split, datetime, format) = load(db.clone()).await;
        harness
            .send(wrap(ResizeMsg::Loaded(columns, split, datetime, format)))
            .await;
        assert_eq!(harness.app.resize.size_format, expected);
        assert_eq!(
            harness.app.pane(PanelId::Left).state.mode,
            ListMode::Custom { set }
        );
        assert_eq!(harness.app.pane(PanelId::Right).state.mode, ListMode::Full);
    }
}
