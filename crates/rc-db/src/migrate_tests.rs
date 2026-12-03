use super::*;
use crate::Db;

/// A folder as an older build left it: its own rows in the tables this build keeps in files.
async fn older_folder(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("rc-db-move-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("folder");
    let database = dir.join(crate::DB_FILE);

    let db = Db::open_an_older_folder(&database).await.expect("open");
    let mut writer = db.writer().await;
    sqlx::query(
        "INSERT INTO themes (id, name, dark, accent, tokens) VALUES ('own', 'Old', 1, '', '{}')",
    )
    .execute(&mut *writer)
    .await
    .expect("theme");
    sqlx::query(
        "INSERT INTO tabs (id, panel, position, active, locked, location, sort, mode) VALUES \
         (1, 'left', 0, 1, 0, '{\"path\":\"/old\"}', 'null', 'null')",
    )
    .execute(&mut *writer)
    .await
    .expect("tab");
    sqlx::query(
        "INSERT INTO dir_history (id, tab_id, step, location) VALUES (1, 1, -1, '{\"path\":\"/back\"}')",
    )
    .execute(&mut *writer)
    .await
    .expect("history");
    std::mem::drop(writer);
    drop(db);
    dir
}

/// The move ends with the tables gone and their rows readable: the copy out happens first, so
/// nothing of an upgrading person is lost, and the tables never come back.
#[tokio::test]
async fn a_moved_table_is_copied_out_and_then_dropped() {
    let dir = older_folder("drop").await;
    let database = dir.join(crate::DB_FILE);

    let db = Db::open(&database).await.expect("open");
    assert_eq!(
        db.themes().await.expect("themes").len(),
        1,
        "the row was copied out of the table before it went"
    );
    let tabs = db.load_tabs().await.expect("tabs");
    assert_eq!(tabs.len(), 1);
    assert_eq!(
        tabs[0].history.len(),
        1,
        "and the history still names its tab"
    );
    assert!(
        !any_left(&mut *db.writer().await).await.expect("look"),
        "every table that crossed over is gone"
    );
    // What stayed is untouched: the settings table holds the migration marker, and a connection
    // row has no file yet.
    let left: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name IN ('settings', 'connections', 'credentials', 'error_log')",
    )
    .fetch_one(&mut *db.writer().await)
    .await
    .expect("tables");
    assert_eq!(left, 4, "the tables that stay in SQLite stay");
    drop(db);

    // A second start asks the database for nothing it no longer has, and keeps the files.
    let db = Db::open(&database).await.expect("reopen");
    assert_eq!(db.themes().await.expect("themes").len(), 1);
    assert_eq!(db.load_tabs().await.expect("tabs").len(), 1);
    drop(db);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A folder this build made has nothing to copy and nothing to drop: the move costs one query.
#[tokio::test]
async fn a_folder_of_this_build_starts_without_the_moved_tables() {
    let dir = std::env::temp_dir().join(format!("rc-db-move-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("folder");
    let database = dir.join(crate::DB_FILE);

    let db = Db::open(&database).await.expect("open");
    assert!(
        !any_left(&mut *db.writer().await).await.expect("look"),
        "a first start is already moved out"
    );
    // The first start's bar "Default" is seeded by migration 0033 and arrives through the same
    // step, so dropping the table loses it nowhere.
    let bars = db.button_bars().await.expect("bars");
    assert_eq!(
        bars.iter().map(|bar| bar.name.as_str()).collect::<Vec<_>>(),
        ["Default"],
        "the bar of the first start survives its table"
    );
    drop(db);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The file is the person's: an older table that is still there does not come back over it.
#[tokio::test]
async fn a_hand_edit_survives_the_table_it_came_from() {
    let dir = older_folder("edit").await;
    let database = dir.join(crate::DB_FILE);

    // The first move writes the file; then the person renames the theme in it.
    let db = Db::open(&database).await.expect("open");
    drop(db);
    let path = dir.join("themes.json");
    let mut file: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&path).expect("read")).expect("file");
    file["rows"][0]["name"] = serde_json::json!("Renamed");
    std::fs::write(&path, serde_json::to_vec_pretty(&file).expect("text")).expect("write");

    let db = Db::open(&database).await.expect("reopen");
    assert_eq!(
        db.theme("own").await.expect("read").expect("there").name,
        "Renamed"
    );
    drop(db);
    let _ = std::fs::remove_dir_all(&dir);
}
