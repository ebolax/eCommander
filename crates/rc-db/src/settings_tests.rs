use crate::SETTINGS_FILE;
use serde::{Deserialize, Serialize};

use crate::{Db, DbError};

#[derive(Debug, PartialEq, Serialize, Deserialize)]
struct Columns {
    widths: Vec<u16>,
    sort: String,
    descending: bool,
}

#[tokio::test]
async fn a_typed_value_round_trips() {
    let db = Db::open_in_memory().await.expect("open");
    let columns = Columns {
        widths: vec![240, 80, 120],
        sort: "name".to_owned(),
        descending: false,
    };
    db.set("view.columns", &columns).await.expect("set");
    assert_eq!(
        db.get::<Columns>("view.columns").await.expect("get"),
        Some(columns)
    );
}

#[tokio::test]
async fn a_missing_key_is_none() {
    let db = Db::open_in_memory().await.expect("open");
    assert_eq!(db.get::<bool>("never.set").await.expect("get"), None);
}

#[tokio::test]
async fn set_replaces_the_value_under_a_key() {
    let db = Db::open_in_memory().await.expect("open");
    db.set("theme", "dark").await.expect("set");
    db.set("theme", "light").await.expect("replace");
    assert_eq!(
        db.get::<String>("theme").await.expect("get"),
        Some("light".to_owned())
    );
    // One key, one value: replacing leaves no second entry behind.
    let all = db.get_json_prefix("").await;
    assert_eq!(all.len(), 1);
}

#[tokio::test]
async fn delete_says_whether_there_was_a_value() {
    let db = Db::open_in_memory().await.expect("open");
    db.set("hotlist", &["C:\\", "D:\\"]).await.expect("set");
    assert!(db.delete("hotlist").await.expect("delete"));
    assert!(!db.delete("hotlist").await.expect("delete again"));
    assert_eq!(db.get::<Vec<String>>("hotlist").await.expect("get"), None);
}

#[tokio::test]
async fn a_value_of_another_type_is_a_json_error_naming_the_key() {
    let db = Db::open_in_memory().await.expect("open");
    db.set("font.size", "large").await.expect("set");
    let error = db.get::<u32>("font.size").await.expect_err("wrong type");
    assert!(
        matches!(&error, DbError::Json { key, .. } if key == "font.size"),
        "{error}"
    );
}

#[tokio::test]
async fn concurrent_writers_take_turns() {
    let db = Db::open_in_memory().await.expect("open");
    let writes = (0..32).map(|index| {
        let db = db.clone();
        tokio::spawn(async move { db.set(&format!("key.{index}"), &index).await })
    });
    for write in writes {
        write.await.expect("task").expect("set");
    }
    assert_eq!(db.get_json_prefix("").await.len(), 32);
    assert_eq!(
        db.get::<i32>("key.7").await.expect("get"),
        Some(7),
        "every write holds, not the last one only"
    );
}

/// A file-backed store writes the file, and a store opened on that file reads it back: the round
/// trip a person sees when they edit `ecommander.json` in Notepad and start the program again.
#[tokio::test]
async fn a_file_holds_the_settings_and_reads_back_after_a_restart() {
    let dir = tempfile::tempdir().expect("dir");
    let database = dir.path().join(crate::DB_FILE);
    let file = crate::settings_path_for(&database);
    {
        let db = Db::open(&database).await.expect("open");
        db.set("appearance.theme", "fluent-dark")
            .await
            .expect("set");
        db.set("viewer.text_zoom", &1.25_f64).await.expect("set");
        db.set("appearance.name_cut", &false).await.expect("set");
        db.close().await;
    }
    let text = std::fs::read_to_string(&file).expect("settings file");
    // Pretty-printed, sorted and with the values as JSON: what Notepad shows.
    assert!(text.contains("\"appearance.name_cut\": false"), "{text}");
    assert!(text.contains("\"viewer.text_zoom\": 1.25"), "{text}");
    assert!(
        text.find("appearance.name_cut") < text.find("appearance.theme"),
        "{text}"
    );

    let db = Db::open(&database).await.expect("reopen");
    assert_eq!(
        db.get::<String>("appearance.theme")
            .await
            .expect("get")
            .as_deref(),
        Some("fluent-dark")
    );
    assert_eq!(
        db.get::<f64>("viewer.text_zoom").await.expect("get"),
        Some(1.25)
    );
    db.close().await;
}

/// What a person writes in the file is what the next start reads.
#[tokio::test]
async fn a_hand_edited_file_is_the_setting_at_the_next_start() {
    let dir = tempfile::tempdir().expect("dir");
    let database = dir.path().join(crate::DB_FILE);
    let file = crate::settings_path_for(&database);
    let db = Db::open(&database).await.expect("open");
    db.set("appearance.theme", "fluent-light")
        .await
        .expect("set");
    db.close().await;

    std::fs::write(
        &file,
        std::fs::read_to_string(&file)
            .expect("read")
            .replace("fluent-light", "midnight"),
    )
    .expect("edit");

    let db = Db::open(&database).await.expect("reopen");
    assert_eq!(
        db.get::<String>("appearance.theme")
            .await
            .expect("get")
            .as_deref(),
        Some("midnight"),
        "the edit holds"
    );
    db.close().await;
}

/// The first start of this build on an older database moves its rows to the file.
#[tokio::test]
async fn the_rows_of_an_older_database_move_to_the_file() {
    let dir = tempfile::tempdir().expect("dir");
    let database = dir.path().join(crate::DB_FILE);
    let file = crate::settings_path_for(&database);
    {
        let db = Db::open(&database).await.expect("open");
        // What an older build left in its `settings` table: JSON text per key.
        let mut writer = db.writer().await;
        sqlx::query("INSERT INTO settings (key, value) VALUES ('old.key', '\"old value\"')")
            .execute(&mut *writer)
            .await
            .expect("plant");
        drop(writer);
        db.close().await;
    }
    assert!(!file.exists(), "nothing wrote the file yet");

    let db = Db::open(&database).await.expect("open");
    assert_eq!(
        db.get::<String>("old.key").await.expect("get").as_deref(),
        Some("old value"),
        "the row reads as a setting"
    );
    assert!(file.exists(), "the row moved to the file");
    db.close().await;
}

/// Deleting the file is a reset to the defaults: the table's rows moved once and do not come
/// back, so a person who removes `ecommander.json` starts clean rather than on the old values.
#[tokio::test]
async fn a_deleted_file_is_a_reset_not_a_rollback() {
    let dir = tempfile::tempdir().expect("dir");
    let database = dir.path().join(crate::DB_FILE);
    let file = crate::settings_path_for(&database);
    {
        let db = Db::open(&database).await.expect("open");
        let mut writer = db.writer().await;
        sqlx::query("INSERT INTO settings (key, value) VALUES ('old.key', '\"old value\"')")
            .execute(&mut *writer)
            .await
            .expect("plant");
        drop(writer);
        db.close().await;
    }
    let db = Db::open(&database).await.expect("open");
    assert_eq!(
        db.get::<String>("old.key").await.expect("get").as_deref(),
        Some("old value"),
        "the row moved"
    );
    db.close().await;

    std::fs::remove_file(&file).expect("delete");
    let db = Db::open(&database).await.expect("reopen");
    assert_eq!(
        db.get::<String>("old.key").await.expect("get"),
        None,
        "the move is not made twice: a deleted file is a reset"
    );
    db.close().await;
}

/// A file that does not parse is a failure that names it, not a silent loss of every setting.
#[tokio::test]
async fn a_broken_file_is_moved_aside() {
    let dir = tempfile::tempdir().expect("dir");
    let database = dir.path().join(crate::DB_FILE);
    let file = crate::settings_path_for(&database);
    let db = Db::open(&database).await.expect("open");
    db.set("appearance.theme", "fluent-light")
        .await
        .expect("set");
    db.close().await;
    std::fs::write(&file, "{ not json").expect("write");

    // The window opens anyway: the unreadable file is moved aside and the defaults hold.
    let db = Db::open(&database).await.expect("open after a bad edit");
    assert_eq!(
        db.get::<String>("appearance.theme").await.expect("get"),
        None,
        "the broken file is not read"
    );
    db.close().await;
    assert!(!file.exists(), "the broken file moved aside");
    let rejected = dir.path().join(format!("{SETTINGS_FILE}.rejected"));
    assert_eq!(
        std::fs::read_to_string(&rejected).expect("kept"),
        "{ not json"
    );
}

#[tokio::test]
async fn several_keys_are_read_at_once_as_stored_text() {
    let db = Db::open_in_memory().await.expect("open");
    db.set("a.one", &1_u32).await.expect("set");
    db.set("a.two", "two").await.expect("set");
    db.set("b.other", &true).await.expect("set");
    let read = db
        .get_json_many(&["a.one", "a.two", "never.set"])
        .await
        .expect("read");
    assert_eq!(
        read.into_iter().collect::<Vec<_>>(),
        [
            ("a.one".to_owned(), "1".to_owned()),
            ("a.two".to_owned(), "\"two\"".to_owned())
        ]
    );
    assert!(db.get_json_many(&[]).await.expect("read").is_empty());
}
