use crate::{DURABLE_TABLES, Db, StoredTheme};

async fn db() -> Db {
    Db::open_in_memory().await.expect("open")
}

fn theme(id: &str, name: &str, dark: bool) -> StoredTheme {
    StoredTheme {
        id: id.to_owned(),
        name: name.to_owned(),
        dark,
        accent: String::new(),
        tokens: "{\"window\":\"#101010\"}".to_owned(),
        saved_at: String::new(),
    }
}

#[tokio::test]
async fn a_theme_is_saved_read_back_replaced_and_deleted() {
    let db = db().await;
    assert!(db.themes().await.expect("read").is_empty());
    let saved = db
        .save_theme(&theme("own-1", "Night", true))
        .await
        .expect("save");
    assert_eq!((saved.id.as_str(), saved.name.as_str()), ("own-1", "Night"));
    assert!(saved.dark);
    assert!(saved.saved_at.ends_with('Z'));
    db.save_theme(&theme("own-2", "Day", false))
        .await
        .expect("save");
    let names: Vec<String> = db
        .themes()
        .await
        .expect("read")
        .into_iter()
        .map(|theme| theme.name)
        .collect();
    assert_eq!(names, ["Day", "Night"], "the light ones first");

    let mut renamed = theme("own-1", "Midnight", true);
    renamed.accent = "#ff8000".to_owned();
    db.save_theme(&renamed).await.expect("replace");
    let read = db.theme("own-1").await.expect("read").expect("there");
    assert_eq!(read.name, "Midnight");
    assert_eq!(read.accent, "#ff8000");
    assert_eq!(
        db.themes().await.expect("read").len(),
        2,
        "replaced, not added"
    );

    assert!(db.delete_theme("own-1").await.expect("delete"));
    assert!(!db.delete_theme("own-1").await.expect("delete again"));
    assert!(db.theme("own-1").await.expect("read").is_none());
}

/// Two themes never share a name, whatever its case; tokens that are no JSON are refused.
#[tokio::test]
async fn names_are_unique_and_tokens_are_json() {
    let db = db().await;
    db.save_theme(&theme("own-1", "Night", true))
        .await
        .expect("save");
    assert!(
        db.save_theme(&theme("own-2", "NIGHT", false))
            .await
            .is_err()
    );
    let mut broken = theme("own-3", "Broken", false);
    broken.tokens = "{not json".to_owned();
    assert!(db.save_theme(&broken).await.is_err());
    assert!(db.save_theme(&theme("own-4", "  ", false)).await.is_err());
    assert_eq!(db.themes().await.expect("read").len(), 1);
}

/// A folder written by a build that kept the themes in the database: the first read by this one
/// copies them into `themes.json`, and the old rows are left alone so going back still works.
#[tokio::test]
async fn themes_cross_over_from_an_older_builds_database_once() {
    let dir = std::env::temp_dir().join(format!("rc-db-themes-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("folder");
    let database = dir.join("ecommander.db");

    let db = Db::open_an_older_folder(&database).await.expect("open");
    // What an older build left in its `themes` table.
    sqlx::query(
        "INSERT INTO themes (id, name, dark, accent, tokens) VALUES ('own-old', 'Old', 1, '', '{}')",
    )
    .execute(&mut *db.writer().await)
    .await
    .expect("seed");
    drop(db);

    // The next start finds the row in the database and moves it out.
    let db = Db::open(&database).await.expect("reopen");
    assert_eq!(
        db.themes().await.expect("read").len(),
        1,
        "the row is adopted"
    );
    assert!(db.json_store().file(crate::themes::TABLE).is_file());
    drop(db);

    // A hand edit of the file is the person's: the old row never comes back over it.
    let path = dir.join("themes.json");
    let mut file: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&path).expect("read")).expect("file");
    file["rows"][0]["name"] = serde_json::json!("Renamed");
    std::fs::write(&path, serde_json::to_vec_pretty(&file).expect("text")).expect("write");
    let db = Db::open(&database).await.expect("reopen");
    assert_eq!(
        db.theme("own-old")
            .await
            .expect("read")
            .expect("there")
            .name,
        "Renamed",
        "the file wins over the old table"
    );
    drop(db);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_table_is_durable() {
    assert!(DURABLE_TABLES.iter().any(|(name, _)| *name == "themes"));
}
