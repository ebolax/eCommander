//! Column sets (RC-100-90): the person's own columns of the file list, saved under a name that is
//! unique without regard to case, in the order the person put them.
//!
//! The spec is a JSON object the engine wrote and checked (`rc_engine::columns::ColumnSetSpec`);
//! this module keeps the text and nothing more, and the engine checks what it reads back like any
//! other input. The table lives in `column_sets.json` beside the database, like every table that
//! changes while the program runs ([`crate::JsonStore`]); a folder an older build wrote still has
//! it in the database, and [`adopt`] copies it out the first time this build reads it. The table
//! stays durable in the sense of [`crate::DURABLE_TABLES`]: a person makes and removes the sets.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::Row as _;

use crate::{Db, DbError, JsonStore, Result};

/// The table's file.
const TABLE: &str = "column_sets";

/// One column set as stored.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredColumnSet {
    pub id: i64,
    pub name: String,
    /// Its place in the list, smallest first.
    pub position: i64,
    /// The engine's JSON.
    pub spec: String,
}

impl Db {
    /// Every column set in the person's order.
    ///
    /// # Errors
    ///
    /// The file does not read.
    pub async fn column_sets(&self) -> Result<Vec<StoredColumnSet>> {
        self.all_sets()
    }

    /// The column set `id`; `None` when there is none.
    ///
    /// # Errors
    ///
    /// The file does not read.
    pub async fn column_set(&self, id: i64) -> Result<Option<StoredColumnSet>> {
        self.one_set(id)
    }

    /// Stores a new column set after the last one; the set as stored. The caller checks the name
    /// and the count; a name another set has is refused here, since a JSON file has no unique
    /// index to fail on.
    ///
    /// # Errors
    ///
    /// A taken name ([`DbError::NameTaken`]) or a write that fails; nothing is stored.
    pub async fn create_column_set(&self, name: &str, spec: &str) -> Result<StoredColumnSet> {
        check_name(name)?;
        check_spec(spec)?;
        let held = self.all_sets()?;
        if held.iter().any(|set| set.name.eq_ignore_ascii_case(name)) {
            return Err(DbError::NameTaken {
                name: name.to_owned(),
            });
        }
        let position = held.iter().map(|set| set.position + 1).max().unwrap_or(0);
        let row = self.json_store().put(
            TABLE,
            value(&StoredColumnSet {
                id: 0,
                name: name.to_owned(),
                position,
                spec: spec.to_owned(),
            }),
        )?;
        Ok(set_of(row))
    }

    /// Changes the name and/or the spec of the column set `id` (`None` leaves it); the set as
    /// stored now, `None` when there is none.
    ///
    /// # Errors
    ///
    /// A taken name, or a write that fails; nothing changes.
    pub async fn update_column_set(
        &self,
        id: i64,
        name: Option<&str>,
        spec: Option<&str>,
    ) -> Result<Option<StoredColumnSet>> {
        if name.is_some() {
            check_name(name.unwrap_or_default())?;
        }
        if let Some(spec) = spec {
            check_spec(spec)?;
        }
        let Some(current) = self.one_set(id)? else {
            return Ok(None);
        };
        let held = self.all_sets()?;
        if name.is_some_and(|name| {
            held.iter()
                .any(|set| set.id != id && set.name.eq_ignore_ascii_case(name))
        }) {
            return Err(DbError::NameTaken {
                name: name.unwrap_or_default().to_owned(),
            });
        }
        let updated = StoredColumnSet {
            name: name.unwrap_or(&current.name).to_owned(),
            spec: spec.unwrap_or(&current.spec).to_owned(),
            ..current
        };
        let row = self.json_store().put(TABLE, value(&updated))?;
        Ok(Some(set_of(row)))
    }

    /// Puts the column set `id` at `position` (from 0, the last place when beyond it) and numbers
    /// the list anew; whether there was such a set.
    ///
    /// # Errors
    ///
    /// The write fails; the order stays as it was.
    pub async fn move_column_set(&self, id: i64, position: usize) -> Result<bool> {
        let mut sets = self.all_sets()?;
        let Some(from) = sets.iter().position(|set| set.id == id) else {
            return Ok(false);
        };
        let moved = sets.remove(from);
        sets.insert(position.min(sets.len()), moved);
        self.renumber(&sets)
    }

    /// Removes the column set `id`; whether there was one.
    ///
    /// # Errors
    ///
    /// The write fails.
    pub async fn delete_column_set(&self, id: i64) -> Result<bool> {
        self.json_store().remove(TABLE, &Value::from(id))
    }

    /// The sets in the person's order, then numbered 0, 1, 2, ... in that order.
    fn renumber(&self, sets: &[StoredColumnSet]) -> Result<bool> {
        let rows = sets
            .iter()
            .enumerate()
            .map(|(place, set)| {
                value(&StoredColumnSet {
                    position: i64::try_from(place).unwrap_or(i64::MAX),
                    ..set.clone()
                })
            })
            .collect();
        self.json_store().replace_all(TABLE, rows)?;
        Ok(true)
    }

    /// The sets as the file holds them, by place then id.
    fn all_sets(&self) -> Result<Vec<StoredColumnSet>> {
        let mut held: Vec<StoredColumnSet> = self
            .json_store()
            .read_all(TABLE)?
            .into_iter()
            .map(set_of)
            .collect();
        held.sort_by_key(|set| (set.position, set.id));
        Ok(held)
    }

    /// One set by id.
    fn one_set(&self, id: i64) -> Result<Option<StoredColumnSet>> {
        Ok(self.json_store().one(TABLE, &Value::from(id))?.map(set_of))
    }
}

/// The rules the old table wrote as `CHECK`, which a JSON file has none of: a name that is not
/// blank and at most 64 characters, and a spec that is JSON of at most 16 KiB. A name that fails
/// is refused as an identifier, not as a taken name, so the engine reports it as it did a
/// constraint failure.
fn check_name(name: &str) -> Result<()> {
    if name.trim().is_empty() || name.chars().count() > MAX_NAME {
        return Err(DbError::BadIdentifier {
            name: name.to_owned(),
        });
    }
    Ok(())
}

/// The longest name the table takes.
const MAX_NAME: usize = 64;

/// The largest spec the table takes.
const MAX_SPEC: usize = 16 * 1024;

/// Refuses a spec that is not JSON or larger than [`MAX_SPEC`] bytes.
fn check_spec(spec: &str) -> Result<()> {
    if spec.len() > MAX_SPEC {
        return Err(DbError::BadIdentifier {
            name: "spec".to_owned(),
        });
    }
    serde_json::from_str::<Value>(spec).map_err(|source| DbError::Json {
        key: TABLE.to_owned(),
        source,
    })?;
    Ok(())
}

/// A set as a row.
fn value(set: &StoredColumnSet) -> Value {
    serde_json::to_value(set).unwrap_or(Value::Null)
}

/// A row as a set; a row whose fields do not fit reads as an empty one rather than vanishing.
fn set_of(row: Value) -> StoredColumnSet {
    serde_json::from_value(row).unwrap_or(StoredColumnSet {
        id: 0,
        name: String::new(),
        position: 0,
        spec: String::new(),
    })
}

/// Copies the sets out of an older build's database, when `column_sets.json` is not there yet.
pub(crate) async fn adopt(writer: &mut sqlx::SqliteConnection, store: &JsonStore) -> Result<()> {
    if !store.has_file(TABLE) {
        let rows =
            sqlx::query("SELECT id, name, position, spec FROM column_sets ORDER BY position, id")
                .fetch_all(&mut *writer)
                .await?;
        let sets: Vec<Value> = rows
            .iter()
            .filter_map(|row| {
                let held = StoredColumnSet {
                    id: row.try_get("id").ok()?,
                    name: row.try_get("name").ok()?,
                    position: row.try_get("position").ok()?,
                    spec: row.try_get("spec").ok()?,
                };
                serde_json::to_value(held).ok()
            })
            .collect();
        store.adopt(TABLE, sets)?;
    }
    Ok(())
}

#[cfg(test)]
#[path = "column_sets_tests.rs"]
mod tests;
