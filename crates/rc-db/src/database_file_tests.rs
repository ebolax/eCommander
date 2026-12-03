use std::path::PathBuf;

use super::*;

/// A file of `text` with SQLite's header in front of it.
fn written(dir: &Path, name: &str, text: &[u8]) -> PathBuf {
    let path = dir.join(name);
    fs::write(&path, [SQLITE_HEADER.as_slice(), text].concat()).expect("write");
    path
}

#[test]
fn the_vault_table_names_the_programs_own_database() {
    let dir = tempfile::tempdir().expect("dir");
    let own = written(dir.path(), "ecommander.db", b"...CREATE TABLE vault_meta (");
    assert!(looks_like_rcommander_database(&own), "the vault's table");
    // A name across two pieces is still found: the read goes in pages.
    let far = dir.path().join("far.db");
    let padding = vec![b'x'; 70 * 1024];
    fs::write(
        &far,
        [SQLITE_HEADER.as_slice(), &padding, b"vault_meta"].concat(),
    )
    .expect("write");
    assert!(
        looks_like_rcommander_database(&far),
        "found past the first piece"
    );
}

#[test]
fn anything_else_is_not_it() {
    let dir = tempfile::tempdir().expect("dir");
    // A SQLite file of another program: the header, no vault table.
    let other = written(dir.path(), "other.db", b"CREATE TABLE songs (");
    assert!(!looks_like_rcommander_database(&other));
    // A text file that only says the name.
    fs::write(dir.path().join("notes.txt"), b"vault_meta").expect("write");
    assert!(!looks_like_rcommander_database(
        &dir.path().join("notes.txt")
    ));
    // A folder, a name that is not there, and a truncated header.
    assert!(!looks_like_rcommander_database(dir.path()));
    assert!(!looks_like_rcommander_database(&dir.path().join("gone.db")));
    let short = dir.path().join("short.db");
    fs::write(&short, b"SQLite").expect("write");
    assert!(!looks_like_rcommander_database(&short));
}

/// The real thing: a database this crate opened, with everything the migrations made.
#[tokio::test]
async fn an_opened_database_is_recognised() {
    let dir = tempfile::tempdir().expect("dir");
    let path = dir.path().join(crate::DB_FILE);
    crate::Db::open(&path).await.expect("open").close().await;
    assert!(looks_like_rcommander_database(&path));
}
