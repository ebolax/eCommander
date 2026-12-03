use super::*;
use crate::{DURABLE_TABLES, RetentionLimits, RetentionSettings, retained_table};

const DAY: i64 = 24 * 60 * 60;
const START: i64 = 1_800_000_000;

async fn db() -> Db {
    Db::open_in_memory().await.expect("open")
}

#[tokio::test]
async fn frequent_folders_count_visits() {
    let db = db().await;
    for _ in 0..3 {
        db.record_frequent("a", START).await.expect("a");
    }
    db.record_frequent("b", START).await.expect("b");
    let dirs = db.frequent_dirs(10, START).await.expect("read");
    assert_eq!(
        dirs,
        vec![
            FrequentDir {
                location: "a".to_owned(),
                visits: 3
            },
            FrequentDir {
                location: "b".to_owned(),
                visits: 1
            },
        ]
    );
    assert_eq!(db.frequent_dirs(1, START).await.expect("one").len(), 1);
    assert!(db.frequent_dirs(0, START).await.expect("none").is_empty());
}

#[tokio::test]
async fn counts_halve_after_thirty_days() {
    let db = db().await;
    for _ in 0..8 {
        db.record_frequent("a", START).await.expect("visit");
    }
    let later = START + 30 * DAY;
    assert_eq!(db.frequent_dirs(5, later).await.expect("read")[0].visits, 4);
    assert_eq!(
        db.frequent_dirs(5, START + 61 * DAY).await.expect("read")[0].visits,
        2
    );
    // A visit after the halving counts on from the halved number.
    db.record_frequent("a", later).await.expect("again");
    assert_eq!(db.frequent_dirs(5, later).await.expect("read")[0].visits, 5);
    // Faded to nothing: left out.
    assert!(
        db.frequent_dirs(5, later + 400 * DAY)
            .await
            .expect("read")
            .is_empty()
    );
}

#[test]
fn decay_halves_once_per_whole_period() {
    assert_eq!(decayed(8, START, START + 29 * DAY), (8, START));
    assert_eq!(decayed(8, START, START + 30 * DAY), (4, START + 30 * DAY));
    assert_eq!(decayed(8, START, START + 95 * DAY), (1, START + 90 * DAY));
    assert_eq!(decayed(8, START, START - DAY), (8, START));
    assert_eq!(decayed(i64::MAX, 0, i64::MAX).0, 0);
}

#[tokio::test]
async fn an_overlong_location_is_not_counted() {
    let db = db().await;
    db.record_frequent(&"x".repeat(9000), START)
        .await
        .expect("skipped");
    assert!(db.frequent_dirs(5, START).await.expect("read").is_empty());
}

#[test]
fn the_table_is_retained() {
    assert!(retained_table("dir_frequent").is_ok());
    assert!(
        !DURABLE_TABLES
            .iter()
            .any(|(name, _)| *name == "dir_frequent")
    );
}

/// A folder written by a build that kept the counts in the database: the first read by this one
/// copies them into `dir_frequent.json`, keeping each row's id so the sweep still knows which
/// folder was added first.
#[tokio::test]
async fn folders_cross_over_from_an_older_builds_database_once() {
    let dir = std::env::temp_dir().join(format!("rc-db-frequent-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("folder");
    let database = dir.join("ecommander.db");
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("clock")
        .as_secs() as i64;

    let db = Db::open_an_older_folder(&database).await.expect("open");
    sqlx::query(
        "INSERT INTO dir_frequent (id, location, visits, counted_since, last_visit) VALUES \
         (1, '{\"path\":\"/old\"}', 4, ?, '2020-01-01T00:00:00.000Z')",
    )
    .bind(now)
    .execute(&mut *db.writer().await)
    .await
    .expect("seed");
    drop(db);

    let db = Db::open(&database).await.expect("reopen");
    assert_eq!(
        db.frequent_dirs(10, now).await.expect("read"),
        vec![FrequentDir {
            location: r#"{"path":"/old"}"#.to_owned(),
            visits: 4,
        }],
        "the row is adopted"
    );
    // A visit of the same folder replaces its row rather than adding one: the old table had
    // `location UNIQUE`, and the module keeps that rule.
    db.record_frequent(r#"{"path":"/old"}"#, now)
        .await
        .expect("visit");
    assert_eq!(db.json_store().count(TABLE).expect("count"), 1);
    assert_eq!(db.frequent_dirs(10, now).await.expect("read")[0].visits, 5);
    drop(db);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The sweep keeps the file within the row limit by taking the folders that were added first,
/// which is what the old table's `id` ordered.
#[tokio::test]
async fn the_sweep_takes_the_folders_added_first() {
    let db = db().await;
    let table = retained_table("dir_frequent").expect("retained");
    let keep = usize::try_from(table.floor.max_rows).expect("limit");
    for n in 0..keep + 3 {
        db.record_frequent(&format!("dir{n}"), START)
            .await
            .expect("visit");
    }
    let checked = table
        .check(RetentionLimits {
            max_rows: table.floor.max_rows,
            max_age_days: table.defaults.max_age_days,
        })
        .expect("in range");
    let report = db
        .prune(&RetentionSettings::defaults().with(checked))
        .await
        .expect("prune");
    assert_eq!(report.deleted, 3, "the three folders added first");
    let dirs = db.frequent_dirs(keep + 3, START).await.expect("read");
    let held: Vec<String> = db
        .json_store()
        .read_all(TABLE)
        .expect("rows")
        .iter()
        .map(|row| row["location"].as_str().unwrap_or_default().to_owned())
        .collect();
    assert_eq!(
        (
            held.first().map(String::as_str),
            held.last().map(String::as_str)
        ),
        (Some("dir3"), Some("dir52")),
        "the folders added first are the ones that went"
    );
    assert_eq!(db.json_store().count(TABLE).expect("count"), keep);
    assert_eq!(dirs.len(), keep);
}
