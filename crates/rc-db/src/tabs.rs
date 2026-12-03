//! The folder tabs of both panels and their folder history (`tabs`, `dir_history`, migration
//! 0008; a tab's name and file filter, migration 0031).
//!
//! The tabs are state the window leaves behind: [`Db::save_tabs`] replaces all of them, with
//! their history, when the app ends; [`Db::load_tabs`] reads them at the next start. Locations,
//! sort and mode are the engine's JSON, opaque here. Both tables live in files beside the
//! database - `tabs.json` and `dir_history.json` ([`crate::JsonStore`]) - because both are
//! rewritten while the program runs; [`adopt`] copies them out of an older build's database the
//! first time this build reads them.
//!
//! `dir_history` is a retained table (`RETAINED_TABLES`): a save writes the farthest steps of
//! every tab first, so the sweep, which deletes the lowest ids, takes the oldest folders first.
//! That order is the rows' `id`, not their place in the file, and it is the only thing that keeps
//! the folders next to a tab alive: the ids are assigned in the order the rows are handed over.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::{Row as _, SqliteConnection};

use crate::{Db, JsonStore, Result, timestamp};

/// The tabs' file.
const TABS: &str = "tabs";
/// The folder history's file, whose rows name the tab they belong to.
const HISTORY: &str = "dir_history";

/// One tab as stored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredTab {
    /// `left` or `right`.
    pub panel: String,
    /// Its place in the panel's tab row, from 0.
    pub position: i64,
    /// Whether it is the tab the panel shows.
    pub active: bool,
    pub locked: bool,
    /// The folder, as the engine's `VfsPath` JSON.
    pub location: String,
    /// The sort order, as the engine's JSON.
    pub sort: String,
    /// Full or brief, as the engine's JSON.
    pub mode: String,
    /// The name a person gave the tab; `None` while it shows its folder's (RC-100-92).
    pub title: Option<String>,
    /// The file filter, as the engine's JSON (RC-100-92).
    pub file_filter: String,
    /// The folders behind and ahead of `location`.
    pub history: Vec<StoredVisit>,
}

/// One folder of a tab's history.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredVisit {
    /// -1, -2, ... behind the tab's folder; 1, 2, ... ahead of it. Never 0.
    pub step: i64,
    /// The folder, as the engine's `VfsPath` JSON.
    pub location: String,
}

/// A tab as the file holds it: the same fields, without the history, which is its own table.
#[derive(Debug, Serialize, Deserialize)]
struct TabRow {
    #[serde(default)]
    id: i64,
    panel: String,
    position: i64,
    #[serde(default)]
    active: bool,
    #[serde(default)]
    locked: bool,
    location: String,
    #[serde(default = "null_json")]
    sort: String,
    #[serde(default = "null_json")]
    mode: String,
    #[serde(default)]
    title: Option<String>,
    #[serde(default = "null_json")]
    file_filter: String,
}

/// A folder of a tab's history as the file holds it.
#[derive(Debug, Serialize, Deserialize)]
struct VisitRow {
    #[serde(default)]
    id: i64,
    tab_id: i64,
    step: i64,
    location: String,
    /// When it was written, UTC: the sweep's age limit reads this.
    saved_at: String,
}

/// The default of the three columns that hold the engine's JSON and may say nothing.
fn null_json() -> String {
    "null".to_owned()
}

impl Db {
    /// Replaces every stored tab and its history with `tabs`. Visits with step 0 are skipped: the
    /// tab's own folder is its location.
    ///
    /// # Errors
    ///
    /// A write fails; the file a write reached keeps what it was given, so a tab list can be
    /// stored while its history is not.
    pub async fn save_tabs(&self, tabs: &[StoredTab]) -> Result<()> {
        let rows: Vec<Value> = tabs
            .iter()
            .map(|tab| {
                row(TabRow {
                    id: 0,
                    panel: tab.panel.clone(),
                    position: tab.position,
                    active: tab.active,
                    locked: tab.locked,
                    location: tab.location.clone(),
                    sort: tab.sort.clone(),
                    mode: tab.mode.clone(),
                    title: tab.title.clone(),
                    file_filter: tab.file_filter.clone(),
                })
            })
            .collect();
        // The store numbers them in this order, which is how the history below names them.
        let stored = self.json_store().replace_numbered(TABS, rows)?;
        let saved_at = timestamp::now_iso8601();
        let mut visits: Vec<(i64, &StoredVisit)> = Vec::new();
        for (tab, held) in tabs.iter().zip(&stored) {
            let Some(id) = held.get("id").and_then(Value::as_i64) else {
                continue;
            };
            visits.extend(
                tab.history
                    .iter()
                    .filter(|visit| visit.step != 0)
                    .map(|visit| (id, visit)),
            );
        }
        // The farthest steps first, and each tab's in its own order: the ids that follow say which
        // folders the sweep drops first, and those are every tab's oldest.
        visits.sort_by_key(|(_, visit)| std::cmp::Reverse(visit.step.abs()));
        let rows = visits
            .into_iter()
            .map(|(tab_id, visit)| {
                row(VisitRow {
                    id: 0,
                    tab_id,
                    step: visit.step,
                    location: visit.location.clone(),
                    saved_at: saved_at.clone(),
                })
            })
            .collect();
        self.json_store().replace_numbered(HISTORY, rows)?;
        Ok(())
    }

    /// The stored tabs, by panel and position, each with its history ordered by step.
    ///
    /// # Errors
    ///
    /// A file does not read.
    pub async fn load_tabs(&self) -> Result<Vec<StoredTab>> {
        let store = self.json_store();
        let mut tabs: Vec<(i64, StoredTab)> =
            store.read_all(TABS)?.into_iter().map(tab_of).collect();
        let visits = store.read_all(HISTORY)?;
        for (id, tab) in &mut tabs {
            let mut history: Vec<StoredVisit> = visits
                .iter()
                .filter(|visit| visit.get("tab_id").and_then(Value::as_i64) == Some(*id))
                .map(|visit| visit_of(visit.clone()))
                .collect();
            history.sort_by_key(|visit| visit.step);
            tab.history = history;
        }
        tabs.sort_by_key(|(id, tab)| (tab.panel.clone(), tab.position, *id));
        Ok(tabs.into_iter().map(|(_, tab)| tab).collect())
    }
}

/// A tab or a visit as a row; a value that cannot be written is refused by the store, not stored.
fn row<T: Serialize>(value: T) -> Value {
    serde_json::to_value(value).unwrap_or(Value::Null)
}

/// A row as a tab and the id its history names it by; a row whose fields do not fit is read with
/// the defaults the old table gave, so one hand edit does not hide the other tabs.
fn tab_of(row: Value) -> (i64, StoredTab) {
    let held: TabRow = serde_json::from_value(row).unwrap_or(TabRow {
        id: 0,
        panel: String::new(),
        position: 0,
        active: false,
        locked: false,
        location: String::new(),
        sort: null_json(),
        mode: null_json(),
        title: None,
        file_filter: null_json(),
    });
    (
        held.id,
        StoredTab {
            panel: held.panel,
            position: held.position,
            active: held.active,
            locked: held.locked,
            location: held.location,
            sort: held.sort,
            mode: held.mode,
            title: held.title,
            file_filter: held.file_filter,
            history: Vec::new(),
        },
    )
}

/// A row as a folder of a history.
fn visit_of(row: Value) -> StoredVisit {
    let held: VisitRow = serde_json::from_value(row).unwrap_or(VisitRow {
        id: 0,
        tab_id: 0,
        step: 0,
        location: String::new(),
        saved_at: String::new(),
    });
    StoredVisit {
        step: held.step,
        location: held.location,
    }
}

/// Copies the tabs and their history out of an older build's database, when their files are not
/// there. Each file is adopted on its own: a folder with one of the two already written keeps it.
pub(crate) async fn adopt(writer: &mut SqliteConnection, store: &JsonStore) -> Result<()> {
    adopt_tabs(writer, store).await?;
    adopt_history(writer, store).await
}

async fn adopt_tabs(writer: &mut sqlx::SqliteConnection, store: &JsonStore) -> Result<()> {
    if !store.has_file(TABS) {
        let rows = sqlx::query(
            "SELECT id, panel, position, active, locked, location, sort, mode, title, file_filter \
             FROM tabs ORDER BY id",
        )
        .fetch_all(&mut *writer)
        .await?;
        let held: Vec<Value> = rows
            .iter()
            .filter_map(|row| {
                let tab = TabRow {
                    id: row.try_get("id").ok()?,
                    panel: row.try_get("panel").ok()?,
                    position: row.try_get("position").ok()?,
                    active: row.try_get::<i64, _>("active").ok()? != 0,
                    locked: row.try_get::<i64, _>("locked").ok()? != 0,
                    location: row.try_get("location").ok()?,
                    sort: row.try_get("sort").ok()?,
                    mode: row.try_get("mode").ok()?,
                    title: row.try_get("title").ok()?,
                    file_filter: row.try_get("file_filter").ok()?,
                };
                serde_json::to_value(tab).ok()
            })
            .collect();
        store.adopt(TABS, held)?;
    }
    Ok(())
}

async fn adopt_history(writer: &mut sqlx::SqliteConnection, store: &JsonStore) -> Result<()> {
    if !store.has_file(HISTORY) {
        let rows =
            sqlx::query("SELECT id, tab_id, step, location, saved_at FROM dir_history ORDER BY id")
                .fetch_all(&mut *writer)
                .await?;
        let held: Vec<Value> = rows
            .iter()
            .filter_map(|row| {
                let visit = VisitRow {
                    id: row.try_get("id").ok()?,
                    tab_id: row.try_get("tab_id").ok()?,
                    step: row.try_get("step").ok()?,
                    location: row.try_get("location").ok()?,
                    saved_at: row.try_get("saved_at").ok()?,
                };
                serde_json::to_value(visit).ok()
            })
            .collect();
        store.adopt(HISTORY, held)?;
    }
    Ok(())
}

#[cfg(test)]
#[path = "tabs_tests.rs"]
mod tests;
