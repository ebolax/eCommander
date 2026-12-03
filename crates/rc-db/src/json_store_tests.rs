//! The table store: ids, order, the file beside the folder, and what an unreadable file costs.

use serde_json::{Value, json};

use super::JsonStore;

/// A folder of its own per test: they run on several threads and each one writes files.
fn folder(tag: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!("rc-db-json-{}-{tag}", std::process::id()))
}

fn store(tag: &str) -> JsonStore {
    let path = folder(tag);
    let _ = std::fs::remove_dir_all(&path);
    JsonStore::new(&path).expect("store")
}

#[test]
fn a_row_without_an_id_is_numbered_and_never_reuses_one() {
    let store = store("ids");
    let first = store
        .put("themes", json!({ "name": "Night" }))
        .expect("put");
    let second = store
        .put("themes", json!({ "name": "Day", "id": 0 }))
        .expect("put");
    assert_eq!(first["id"], json!(1));
    assert_eq!(second["id"], json!(2));
    store.remove("themes", &json!(2)).expect("remove");
    let third = store.put("themes", json!({ "name": "Dusk" })).expect("put");
    assert_eq!(
        third["id"],
        json!(3),
        "the id of a deleted row is not handed out again"
    );
}

#[test]
fn a_row_is_replaced_by_name_and_the_rows_stay_in_order() {
    let store = store("order");
    for name in ["Night", "Day", "Dusk"] {
        store
            .put("sets", json!({ "name": name, "dark": name == "Night" }))
            .expect("put");
    }
    assert_eq!(store.count("sets").expect("count"), 3);
    let ids: Vec<i64> = store
        .read_all("sets")
        .expect("read")
        .iter()
        .map(|row| row["id"].as_i64().expect("a stored id"))
        .collect();
    assert_eq!(ids, [1, 2, 3], "the file holds the rows by id");

    store
        .put("sets", json!({ "id": 2, "name": "Bright" }))
        .expect("replace");
    assert_eq!(
        store.count("sets").expect("count"),
        3,
        "replaced, not added"
    );
    let replaced = store.one("sets", &json!(2)).expect("read").expect("there");
    assert_eq!(replaced["name"], json!("Bright"));
}

#[test]
fn a_table_named_by_text_keeps_one_row_per_name() {
    let store = store("named");
    let slot = json!("example.com|22|ssh-ed25519");
    store
        .put("hosts", json!({ "key": slot, "public_key": "AAA" }))
        .expect("put");
    store
        .put("hosts", json!({ "key": slot, "public_key": "BBB" }))
        .expect("put");
    assert_eq!(store.count("hosts").expect("count"), 1);
    let held = store.one("hosts", &slot).expect("read").expect("there");
    assert_eq!(held["public_key"], json!("BBB"));
    assert_eq!(
        store
            .select("hosts", |row| row["public_key"] == json!("BBB"))
            .expect("select")
            .len(),
        1
    );
}

#[test]
fn a_replace_writes_the_file_and_a_removal_clears_it() {
    let store = store("files");
    let rows: Vec<Value> = (1..=3)
        .map(|n| json!({ "id": n, "name": n.to_string() }))
        .collect();
    store.replace_all("tabs", rows).expect("replace");
    assert!(store.file("tabs").is_file(), "the file is the table");
    let text = std::fs::read_to_string(store.file("tabs")).expect("read");
    assert!(text.contains("\"version\""), "{text}");

    assert_eq!(
        store
            .remove_where("tabs", |row| row["id"].as_i64() == Some(2))
            .expect("remove"),
        1
    );
    assert_eq!(store.count("tabs").expect("count"), 2);
    store.replace_all("tabs", Vec::new()).expect("clear");
    assert_eq!(store.count("tabs").expect("count"), 0);
    assert!(
        store.file("tabs").is_file(),
        "an empty table is still a file"
    );
}

/// A file that does not parse is the person's own hand edit gone wrong: the table starts empty
/// and the text is kept for them to fix, not read as rows and not lost.
#[test]
fn an_unreadable_file_is_moved_aside_and_the_table_starts_empty() {
    let store = store("broken");
    store
        .put("themes", json!({ "id": 1, "name": "Night" }))
        .expect("put");
    std::fs::write(store.file("themes"), b"{ a stray comma,").expect("break");
    let fresh = JsonStore::new(&folder("broken")).expect("reopen");
    assert!(fresh.read_all("themes").expect("read").is_empty());
    assert!(
        std::fs::read_dir(folder("broken"))
            .expect("list")
            .flatten()
            .any(|entry| entry.file_name().to_string_lossy().ends_with(".rejected")),
        "the unreadable file is kept beside the good one"
    );
}

/// The move from an older build's database happens once: a file that exists is the person's, and
/// an old row may not overwrite it.
#[test]
fn rows_are_adopted_only_while_the_table_has_no_file() {
    let moved = store("adopt");
    assert!(
        moved
            .adopt("sets", vec![json!({ "id": 1, "name": "Old" })])
            .expect("adopt"),
        "an empty folder takes the database's rows"
    );
    assert!(moved.has_file("sets"), "the rows reached the file");
    let none = store("adopt0");
    assert!(
        !none.adopt("sets", Vec::new()).expect("nothing to move"),
        "no rows move"
    );
    assert!(
        !none.has_file("sets"),
        "a table with no rows writes no file, so an empty database is not mistaken for a move"
    );
    let kept = store("adopt2");
    kept.adopt("sets", vec![json!({ "id": 1, "name": "Mine" })])
        .expect("first");
    assert!(kept.has_file("sets"), "the file is there now");
    assert!(
        !kept
            .adopt("sets", vec![json!({ "id": 9, "name": "Stale" })])
            .expect("second"),
        "the database's copy never overwrites the file"
    );
    assert_eq!(kept.count("sets").expect("count"), 1);
    let row = kept.one("sets", &json!(1)).expect("read").expect("there");
    assert_eq!(row["name"], json!("Mine"));
}

#[test]
fn a_table_name_that_could_not_be_a_file_is_refused() {
    let store = store("names");
    assert!(store.read_all("../secrets").is_err());
    assert!(store.read_all("").is_err());
    assert!(store.read_all("tabs ").is_err());
}

#[test]
fn a_store_that_writes_nothing_keeps_its_rows_in_memory() {
    let store = JsonStore::memory();
    store
        .put("themes", json!({ "name": "Night" }))
        .expect("memory put");
    assert_eq!(store.count("themes").expect("count"), 1);
    assert!(!store.file("themes").exists(), "nothing reaches the disk");
    assert!(!store.has_file("themes"));
}

#[test]
fn a_reopen_reads_the_file_another_clone_wrote() {
    let store = store("reopen");
    store
        .put("workspaces", json!({ "name": "Work", "spec": "{}" }))
        .expect("put");
    let again = JsonStore::new(&folder("reopen")).expect("reopen");
    assert_eq!(again.count("workspaces").expect("count"), 1);
    assert_eq!(again.next_id("workspaces").expect("next"), 2);
    assert!(again.flush().is_ok(), "a flush of read tables is harmless");
}

/// A list handed over in one piece keeps the order the old table's `last_insert_rowid` gave: the
/// rows are numbered as they are given, so a caller that numbers a second table off the first can
/// do it in one write.
#[test]
fn a_replacement_numbers_its_rows_in_the_order_it_gives_them() {
    let store = store("tabs");
    let rows: Vec<Value> = (0..3)
        .map(|n| json!({ "panel": format!("p{n}"), "location": "here" }))
        .collect();
    let stored = store.replace_numbered("tabs", rows).expect("replace");
    let ids: Vec<i64> = stored
        .iter()
        .map(|row| row["id"].as_i64().expect("a stored id"))
        .collect();
    assert_eq!(ids, [1, 2, 3], "numbered in the order they were given");
    let panels: Vec<&str> = stored
        .iter()
        .map(|row| row["panel"].as_str().expect("a panel"))
        .collect();
    assert_eq!(panels, ["p0", "p1", "p2"], "and returned in that order");
    // A list written anew continues the counter, so an id of a removed row is not handed out.
    let again = store
        .replace_numbered("tabs", vec![json!({ "panel": "later" })])
        .expect("replace");
    assert_eq!(again[0]["id"], json!(4));
}
