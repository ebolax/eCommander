//! The most visited folders (`dir_frequent`, migration 0031, RC-100-92): the lower end of the
//! history list (Alt+Down), as Total Commander 11 shows its frequently used folders.
//!
//! One row per folder, its location the engine's `VfsPath` JSON, opaque here. A visit adds one to
//! the folder's count; every 30 days since a row was last halved its count is halved, on the way in
//! (a visit) and on the way out (a read), so a folder used often long ago fades without a sweep of
//! its own. The table lives in `dir_frequent.json` beside the database ([`crate::JsonStore`]) and
//! is retained (`RETAINED_TABLES`): the shared sweep drops rows not visited for long and, past the
//! row limit, the ones that were there first - the rows' `id`, which is the order they were added.
//! [`adopt`] copies the rows out of an older build's database.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::Row as _;

use crate::{Db, JsonStore, Result, timestamp};

/// The table's file.
const TABLE: &str = "dir_frequent";

/// The time after which a count is halved, in seconds: 30 days.
pub const FREQUENT_HALF_LIFE_SECS: i64 = 30 * 24 * 60 * 60;

/// The longest location a row takes (the table's check).
const MAX_LOCATION: usize = 8192;

/// One folder and its count, as read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrequentDir {
    /// The folder, as the engine's `VfsPath` JSON.
    pub location: String,
    /// The visits, halved for every 30 days since the count was last halved.
    pub visits: i64,
}

/// A folder as the file holds it.
#[derive(Debug, Serialize, Deserialize)]
struct Row {
    #[serde(default)]
    id: i64,
    location: String,
    visits: i64,
    /// Unix seconds from which `visits` counts, moved on by every halving.
    counted_since: i64,
    /// When it was last shown, UTC: the sweep's age limit reads this.
    last_visit: String,
}

/// `visits` counted since `since` (unix seconds) as they stand at `now`: halved once for every
/// whole [`FREQUENT_HALF_LIFE_SECS`] in between, and the time from which the halved count runs.
#[must_use]
pub fn decayed(visits: i64, since: i64, now: i64) -> (i64, i64) {
    let periods = now.saturating_sub(since).max(0) / FREQUENT_HALF_LIFE_SECS;
    if periods == 0 {
        return (visits, since);
    }
    let halved = if periods >= 63 {
        0
    } else {
        visits.max(0) >> periods
    };
    (
        halved,
        since.saturating_add(periods.saturating_mul(FREQUENT_HALF_LIFE_SECS)),
    )
}

impl Db {
    /// Counts a visit of `location` at `now` (unix seconds): one more for a folder known, halved
    /// first as [`decayed`] says; a new row otherwise. A location longer than the table takes is
    /// not counted.
    ///
    /// # Errors
    ///
    /// The file does not read or write.
    pub async fn record_frequent(&self, location: &str, now: i64) -> Result<()> {
        if location.len() > MAX_LOCATION {
            return Ok(());
        }
        let store = self.json_store();
        let known = store
            .read_all(TABLE)?
            .into_iter()
            .filter_map(of)
            .find(|held| held.location == location);
        let held = match known {
            Some(found) => {
                let (visits, since) = decayed(found.visits, found.counted_since, now);
                Row {
                    visits: visits.saturating_add(1),
                    counted_since: since,
                    last_visit: timestamp::now_iso8601(),
                    ..found
                }
            }
            None => Row {
                id: 0,
                location: location.to_owned(),
                visits: 1,
                counted_since: now,
                last_visit: timestamp::now_iso8601(),
            },
        };
        store.put(TABLE, to_row(&held))?;
        Ok(())
    }

    /// The `limit` folders with the most visits at `now`, most first (equal counts: the one
    /// visited last first); folders whose count has faded to nothing are left out.
    ///
    /// # Errors
    ///
    /// The file does not read.
    pub async fn frequent_dirs(&self, limit: usize, now: i64) -> Result<Vec<FrequentDir>> {
        if limit == 0 {
            return Ok(Vec::new());
        }
        let mut held: Vec<Row> = self
            .json_store()
            .read_all(TABLE)?
            .into_iter()
            .filter_map(of)
            .map(|row| Row {
                visits: decayed(row.visits, row.counted_since, now).0,
                ..row
            })
            .filter(|row| row.visits > 0)
            .collect();
        // Most visits first; of equal counts the folder visited last stays first, and of equal
        // times the one added first, which is what the old `ORDER BY last_visit DESC` plus a
        // stable sort gave.
        held.sort_by(|a, b| {
            b.visits
                .cmp(&a.visits)
                .then_with(|| b.last_visit.cmp(&a.last_visit))
                .then_with(|| a.id.cmp(&b.id))
        });
        Ok(held
            .into_iter()
            .take(limit)
            .map(|row| FrequentDir {
                location: row.location,
                visits: row.visits,
            })
            .collect())
    }
}

/// A row as a folder; a row whose fields do not fit is left out rather than counted as a folder
/// without a name.
fn of(row: Value) -> Option<Row> {
    serde_json::from_value(row).ok()
}

/// A folder as a row.
fn to_row(held: &Row) -> Value {
    serde_json::to_value(held).unwrap_or(Value::Null)
}

/// Copies the folders out of an older build's database, when `dir_frequent.json` is not there.
pub(crate) async fn adopt(writer: &mut sqlx::SqliteConnection, store: &JsonStore) -> Result<()> {
    if !store.has_file(TABLE) {
        let rows = sqlx::query(
            "SELECT id, location, visits, counted_since, last_visit FROM dir_frequent ORDER BY id",
        )
        .fetch_all(&mut *writer)
        .await?;
        let held: Vec<Value> = rows
            .iter()
            .filter_map(|row| {
                let held = Row {
                    id: row.try_get("id").ok()?,
                    location: row.try_get("location").ok()?,
                    visits: row.try_get("visits").ok()?,
                    counted_since: row.try_get("counted_since").ok()?,
                    last_visit: row.try_get("last_visit").ok()?,
                };
                serde_json::to_value(held).ok()
            })
            .collect();
        store.adopt(TABLE, held)?;
    }
    Ok(())
}

#[cfg(test)]
#[path = "dir_frequent_tests.rs"]
mod tests;
