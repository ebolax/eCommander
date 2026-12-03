//! The directory hotlist (`hotlist`, migration 0008): Total Commander's Ctrl+D menu, entries
//! and folders (submenus) in the order a person gave them.
//!
//! A row without a location is a folder; only a folder holds rows. Every write checks before it
//! writes: a parent exists and is a folder, a folder never moves into itself or below, and nothing
//! nests deeper than [`HOTLIST_MAX_DEPTH`]. Locations are the engine's `VfsPath` JSON, opaque here.
//!
//! The table lives in `hotlist.json` beside the database ([`crate::JsonStore`]), because the menu
//! changes while the program runs; [`adopt`] copies it out of an older build. Where the database
//! used a recursive CTE and a foreign key with `ON DELETE CASCADE`, this module walks the rows:
//! what a transaction guaranteed is guaranteed by one write of the whole list instead.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::Row as _;

use crate::{Db, DbError, JsonStore, Result};

/// The table's file.
const TABLE: &str = "hotlist";

/// How deep the hotlist nests; the top level is 1.
pub const HOTLIST_MAX_DEPTH: usize = 8;

/// The longest name, in characters.
pub const HOTLIST_MAX_NAME: usize = 200;

/// One entry or folder of the hotlist.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HotlistItem {
    pub id: i64,
    /// The folder it is in; `None` at the top.
    pub parent_id: Option<i64>,
    pub name: String,
    /// The folder it opens, as `VfsPath` JSON; `None` for a hotlist folder.
    pub location: Option<String>,
    /// What the other panel shows with it, as `VfsPath` JSON.
    pub target: Option<String>,
    /// Its place among its siblings.
    pub sort_order: i64,
}

/// A row as the file holds it: the item and the two times the table had, which no caller reads
/// but a person may.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Row {
    #[serde(default)]
    id: i64,
    #[serde(default)]
    parent_id: Option<i64>,
    name: String,
    #[serde(default)]
    location: Option<String>,
    #[serde(default)]
    target: Option<String>,
    #[serde(default)]
    sort_order: i64,
    #[serde(default)]
    created_at: String,
    #[serde(default)]
    updated_at: String,
}

impl Row {
    /// The item a row is.
    fn item(&self) -> HotlistItem {
        HotlistItem {
            id: self.id,
            parent_id: self.parent_id,
            name: self.name.clone(),
            location: self.location.clone(),
            target: self.target.clone(),
            sort_order: self.sort_order,
        }
    }

    /// Whether it is a folder of the hotlist (a submenu), not an entry.
    fn is_folder(&self) -> bool {
        self.location.is_none()
    }
}

impl HotlistItem {
    /// Whether it is a folder of the hotlist (a submenu), not an entry.
    #[must_use]
    pub fn is_folder(&self) -> bool {
        self.location.is_none()
    }
}

/// A row to add.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NewHotlistItem<'a> {
    pub parent_id: Option<i64>,
    pub name: &'a str,
    /// `None` adds a folder.
    pub location: Option<&'a str>,
    /// Only for an entry; a folder's is dropped.
    pub target: Option<&'a str>,
}

/// What an update changes; `None` keeps a field.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HotlistPatch {
    pub name: Option<String>,
    pub location: Option<String>,
    /// `Some(None)` removes the target.
    pub target: Option<Option<String>>,
}

/// Why a hotlist change was refused or failed.
#[derive(Debug, thiserror::Error)]
pub enum HotlistError {
    #[error("there is no hotlist entry {id}")]
    NotFound { id: i64 },
    #[error("hotlist entry {id} is not a folder")]
    NotAFolder { id: i64 },
    #[error("hotlist entry {id} is a folder; it has no path")]
    NotAnEntry { id: i64 },
    #[error("a hotlist folder cannot move into itself or one of its folders")]
    Cycle,
    #[error("the hotlist nests at most {max} levels deep")]
    TooDeep { max: usize },
    #[error("a hotlist name is not blank and has at most {max} characters")]
    BadName { max: usize },
    #[error(transparent)]
    Db(#[from] DbError),
}

impl From<sqlx::Error> for HotlistError {
    fn from(error: sqlx::Error) -> Self {
        Self::Db(DbError::Sqlx(error))
    }
}

type HotlistResult<T> = Result<T, HotlistError>;

/// `name` trimmed, when it is not blank and not too long.
fn checked_name(name: &str) -> HotlistResult<String> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > HOTLIST_MAX_NAME {
        return Err(HotlistError::BadName {
            max: HOTLIST_MAX_NAME,
        });
    }
    Ok(name.to_owned())
}

impl Db {
    /// Every row, top level first, each level in its order.
    ///
    /// # Errors
    ///
    /// The file does not read.
    pub async fn hotlist(&self) -> HotlistResult<Vec<HotlistItem>> {
        Ok(self.hotlist_rows()?.iter().map(Row::item).collect())
    }

    /// The row `id`.
    ///
    /// # Errors
    ///
    /// [`HotlistError::NotFound`], or the file does not read.
    pub async fn hotlist_item(&self, id: i64) -> HotlistResult<HotlistItem> {
        Ok(found(&self.hotlist_rows()?, id)?.item())
    }

    /// Adds an entry or a folder after the last row of its folder.
    ///
    /// # Errors
    ///
    /// A blank name, the parent missing or no folder, nesting too deep, or the write fails.
    pub async fn add_hotlist(&self, new: &NewHotlistItem<'_>) -> HotlistResult<HotlistItem> {
        let name = checked_name(new.name)?;
        let rows = self.hotlist_rows()?;
        if depth_below(&rows, new.parent_id)? + 1 > HOTLIST_MAX_DEPTH {
            return Err(HotlistError::TooDeep {
                max: HOTLIST_MAX_DEPTH,
            });
        }
        let sort_order = siblings(&rows, new.parent_id)
            .iter()
            .map(|row| row.sort_order + 1)
            .max()
            .unwrap_or(0);
        let now = crate::timestamp::now_iso8601();
        let held = Row {
            id: 0,
            parent_id: new.parent_id,
            name,
            location: new.location.map(str::to_owned),
            // A folder has no target.
            target: new.location.and(new.target).map(str::to_owned),
            sort_order,
            created_at: now.clone(),
            updated_at: now,
        };
        let stored = self.json_store().put(TABLE, to_row(&held))?;
        Ok(of(stored).unwrap_or(held).item())
    }

    /// Changes a row's name, location or target. A folder takes neither a location nor a
    /// target.
    ///
    /// # Errors
    ///
    /// The row missing, a blank name, a location or target for a folder, or the write fails.
    pub async fn update_hotlist(
        &self,
        id: i64,
        patch: &HotlistPatch,
    ) -> HotlistResult<HotlistItem> {
        let name = patch.name.as_deref().map(checked_name).transpose()?;
        let mut rows = self.hotlist_rows()?;
        let current = found(&rows, id)?.clone();
        if current.is_folder() && (patch.location.is_some() || patch.target.is_some()) {
            return Err(HotlistError::NotAnEntry { id });
        }
        let updated = Row {
            name: name.unwrap_or(current.name),
            location: patch.location.clone().or(current.location),
            target: match &patch.target {
                Some(target) => target.clone(),
                None => current.target.clone(),
            },
            updated_at: crate::timestamp::now_iso8601(),
            ..current
        };
        replace(&mut rows, &updated);
        self.write(&rows)?;
        Ok(updated.item())
    }

    /// Moves a row, a folder with everything in it, into `parent` (the top when `None`) at
    /// `position` among its rows, or after the last; the rows there are numbered anew.
    ///
    /// # Errors
    ///
    /// A row missing, the parent no folder, a folder into itself or below, nesting too deep, or
    /// the write fails.
    pub async fn move_hotlist(
        &self,
        id: i64,
        parent: Option<i64>,
        position: Option<usize>,
    ) -> HotlistResult<HotlistItem> {
        let mut rows = self.hotlist_rows()?;
        found(&rows, id)?;
        let above = path_to_top(&rows, parent)?;
        if above.contains(&id) {
            return Err(HotlistError::Cycle);
        }
        if above.len() + subtree_height(&rows, id)? > HOTLIST_MAX_DEPTH {
            return Err(HotlistError::TooDeep {
                max: HOTLIST_MAX_DEPTH,
            });
        }
        let mut siblings: Vec<i64> = siblings(&rows, parent)
            .iter()
            .filter(|row| row.id != id)
            .map(|row| row.id)
            .collect();
        let at = position.unwrap_or(siblings.len()).min(siblings.len());
        siblings.insert(at, id);
        let now = crate::timestamp::now_iso8601();
        for (order, sibling) in siblings.iter().enumerate() {
            if let Some(row) = rows.iter_mut().find(|row| row.id == *sibling) {
                row.parent_id = parent;
                row.sort_order = i64::try_from(order).unwrap_or(i64::MAX);
                row.updated_at = now.clone();
            }
        }
        self.write(&rows)?;
        Ok(found(&rows, id)?.item())
    }

    /// Removes a row; a folder goes with everything in it. The rows removed, the row itself
    /// counted.
    ///
    /// # Errors
    ///
    /// The row missing, or the write fails.
    pub async fn delete_hotlist(&self, id: i64) -> HotlistResult<u64> {
        let rows = self.hotlist_rows()?;
        found(&rows, id)?;
        let gone = subtree(&rows, id);
        self.json_store().remove_where(TABLE, |row| {
            found_id(row).is_some_and(|held| gone.contains(&held))
        })?;
        Ok(u64::try_from(gone.len()).unwrap_or(0))
    }

    /// The rows as the file holds them, in the order the hotlist shows them.
    fn hotlist_rows(&self) -> Result<Vec<Row>, HotlistError> {
        let mut rows: Vec<Row> = self
            .json_store()
            .read_all(TABLE)?
            .into_iter()
            .filter_map(of)
            .collect();
        rows.sort_by_key(|row| (row.parent_id.unwrap_or(0), row.sort_order, row.id));
        Ok(rows)
    }

    /// The whole table, in the order it was read, written back in one piece.
    fn write(&self, rows: &[Row]) -> Result<(), HotlistError> {
        let held = rows.iter().map(to_row).collect();
        self.json_store().replace_all(TABLE, held)?;
        Ok(())
    }
}

/// A row as `Row`; one whose fields do not fit is left out, so a hand edit cannot hide the rest.
fn of(row: Value) -> Option<Row> {
    serde_json::from_value(row).ok()
}

/// A `Row` as a file row.
fn to_row(row: &Row) -> Value {
    serde_json::to_value(row).unwrap_or(Value::Null)
}

/// The id a file row names itself by.
fn found_id(row: &Value) -> Option<i64> {
    row.get("id").and_then(Value::as_i64)
}

/// The row `id`; [`HotlistError::NotFound`] when the file has none.
fn found(rows: &[Row], id: i64) -> HotlistResult<&Row> {
    rows.iter()
        .find(|row| row.id == id)
        .ok_or(HotlistError::NotFound { id })
}

/// Puts `updated` in place of the row of its id.
fn replace(rows: &mut [Row], updated: &Row) {
    if let Some(row) = rows.iter_mut().find(|row| row.id == updated.id) {
        *row = updated.clone();
    }
}

/// The rows of `parent`, in their order.
fn siblings(rows: &[Row], parent: Option<i64>) -> Vec<&Row> {
    rows.iter().filter(|row| row.parent_id == parent).collect()
}

/// The folder `parent` and the folders above it, nearest first; empty for the top. The parent
/// must be a folder. The walk stops after twice the depth the hotlist takes, so rows hand-edited
/// into a loop cannot hang it.
fn path_to_top(rows: &[Row], parent: Option<i64>) -> HotlistResult<Vec<i64>> {
    let Some(parent) = parent else {
        return Ok(Vec::new());
    };
    if !found(rows, parent)?.is_folder() {
        return Err(HotlistError::NotAFolder { id: parent });
    }
    let limit = HOTLIST_MAX_DEPTH * 2;
    let mut above = Vec::with_capacity(limit);
    let mut next = Some(parent);
    while let Some(id) = next {
        if above.len() >= limit {
            break;
        }
        above.push(id);
        next = found(rows, id)?.parent_id;
    }
    Ok(above)
}

/// How many levels lie above a row added to `parent`.
fn depth_below(rows: &[Row], parent: Option<i64>) -> HotlistResult<usize> {
    Ok(path_to_top(rows, parent)?.len())
}

/// The levels of `id`'s subtree, itself counted: 1 for an entry or an empty folder. The walk
/// stops after twice the depth the hotlist takes, so a file hand-edited into a loop cannot hang
/// it.
fn subtree_height(rows: &[Row], id: i64) -> HotlistResult<usize> {
    let limit = HOTLIST_MAX_DEPTH * 2;
    let mut height = 1;
    let mut frontier = vec![id];
    let mut levels = 0;
    while levels < limit {
        let below: Vec<i64> = rows
            .iter()
            .filter(|row| {
                row.parent_id
                    .is_some_and(|parent| frontier.contains(&parent))
            })
            .map(|row| row.id)
            .collect();
        if below.is_empty() {
            break;
        }
        frontier = below;
        height += 1;
        levels += 1;
    }
    Ok(height)
}

/// `id` and every row below it, breadth first, at most as many levels as the walk of a looped
/// file could produce.
fn subtree(rows: &[Row], id: i64) -> Vec<i64> {
    let limit = HOTLIST_MAX_DEPTH * 2;
    let mut gone = vec![id];
    let mut frontier = vec![id];
    let mut levels = 0;
    while levels < limit {
        frontier = rows
            .iter()
            .filter(|row| {
                row.parent_id
                    .is_some_and(|parent| frontier.contains(&parent))
            })
            .map(|row| row.id)
            .collect();
        gone.extend(&frontier);
        levels += 1;
    }
    gone
}

/// Copies the hotlist out of an older build's database, when `hotlist.json` is not there yet.
pub(crate) async fn adopt(writer: &mut sqlx::SqliteConnection, store: &JsonStore) -> Result<()> {
    if !store.has_file(TABLE) {
        let rows = sqlx::query(
            "SELECT id, parent_id, name, location, target, sort_order, created_at, updated_at \
             FROM hotlist ORDER BY id",
        )
        .fetch_all(&mut *writer)
        .await?;
        let held: Vec<Value> = rows
            .iter()
            .filter_map(|row| {
                let held = Row {
                    id: row.try_get("id").ok()?,
                    parent_id: row.try_get("parent_id").ok()?,
                    name: row.try_get("name").ok()?,
                    location: row.try_get("location").ok()?,
                    target: row.try_get("target").ok()?,
                    sort_order: row.try_get("sort_order").ok()?,
                    created_at: row.try_get("created_at").ok()?,
                    updated_at: row.try_get("updated_at").ok()?,
                };
                serde_json::to_value(held).ok()
            })
            .collect();
        store.adopt(TABLE, held)?;
    }
    Ok(())
}

#[cfg(test)]
#[path = "hotlist_tests.rs"]
mod tests;
