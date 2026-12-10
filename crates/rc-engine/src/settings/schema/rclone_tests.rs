use super::*;
use crate::{Command, Engine, settings::stored_setting};
use serde_json::json;

#[test]
fn rclone_settings_accept_empty_configuration_and_preserve_pattern_syntax() {
    assert_eq!(COMMAND.default_value(), json!(""));
    assert_eq!(EXCLUDES.default_value(), json!(""));
    assert!(COMMAND.check(&json!("/opt/homebrew/bin/rclone")).is_ok());
    assert!(COMMAND.check(&json!("rclone")).is_err());
    assert!(COMMAND.check(&json!("/bin/rclone\n--help")).is_err());
    assert_eq!(
        EXCLUDES
            .check(&json!(
                " \r\n node_modules/**\r\n\nMy Files/**\n*.{tmp,bak}\n/._* \n"
            ))
            .unwrap(),
        json!("node_modules/**\nMy Files/**\n*.{tmp,bak}\n/._*")
    );
    assert!(EXCLUDES.check(&json!(false)).is_err());
    assert!(EXCLUDES.check(&json!("bad\0pattern")).is_err());
}

#[tokio::test]
async fn rclone_configuration_saves_reopens_and_clears_without_changing_panel_filters() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join(rc_db::DB_FILE);
    let db = rc_db::Db::open(&path).await.unwrap();
    let engine = Engine::headless(rc_vfs::VfsPath::local(root.path()))
        .await
        .unwrap();
    assert!(engine.attach_db(db.clone()));
    for key in [RCLONE_COMMAND_KEY, RCLONE_EXCLUDES_KEY] {
        assert_eq!(stored_setting(&db, key).await, Some(json!("")));
    }
    assert_eq!(
        stored_setting(&db, RCLONE_CLEAN_METADATA_KEY).await,
        Some(json!(false))
    );
    engine
        .dispatch(Command::SetSetting {
            key: RCLONE_CLEAN_METADATA_KEY.into(),
            value: json!(true),
        })
        .await
        .unwrap();
    let forbidden = engine
        .dispatch(Command::SetSetting {
            key: RCLONE_COMMAND_KEY.into(),
            value: json!("/opt/homebrew/bin/rclone"),
        })
        .await;
    assert!(
        forbidden.is_err(),
        "executable uses the same protected UI save route as RAR"
    );
    engine
        .set_protected_setting(RCLONE_COMMAND_KEY, &json!("/opt/homebrew/bin/rclone"))
        .await
        .unwrap();
    engine
        .dispatch(Command::SetSetting {
            key: RCLONE_EXCLUDES_KEY.into(),
            value: json!(" node_modules/**\r\n\nMy Files/**\n*.tmp "),
        })
        .await
        .unwrap();
    db.close().await;
    drop(engine);
    let db = rc_db::Db::open(&path).await.unwrap();
    assert_eq!(
        stored_setting(&db, RCLONE_CLEAN_METADATA_KEY).await,
        Some(json!(true))
    );
    db.set(RCLONE_CLEAN_METADATA_KEY, &false).await.unwrap();
    assert_eq!(
        stored_setting(&db, RCLONE_CLEAN_METADATA_KEY).await,
        Some(json!(false))
    );
    db.set(RCLONE_CLEAN_METADATA_KEY, "invalid").await.unwrap();
    assert_eq!(
        stored_setting(&db, RCLONE_CLEAN_METADATA_KEY).await,
        Some(json!(false))
    );
    assert_eq!(
        stored_setting(&db, RCLONE_COMMAND_KEY).await,
        Some(json!("/opt/homebrew/bin/rclone"))
    );
    assert_eq!(
        stored_setting(&db, RCLONE_EXCLUDES_KEY).await,
        Some(json!("node_modules/**\nMy Files/**\n*.tmp"))
    );
    assert!(
        db.get::<String>(crate::ignore_list::IGNORE_ENTRIES_KEY)
            .await
            .unwrap()
            .is_none()
    );
    db.set(RCLONE_COMMAND_KEY, "").await.unwrap();
    db.set(RCLONE_EXCLUDES_KEY, "").await.unwrap();
    for key in [RCLONE_COMMAND_KEY, RCLONE_EXCLUDES_KEY] {
        assert_eq!(stored_setting(&db, key).await, Some(json!("")));
    }
    db.close().await;
}
