//! The button bars (`button_bars`, RC-100-87): Total Commander's `.bar` files, one row per bar
//! with its name and its buttons as versioned JSON.
//!
//! The engine checks what goes in (the spec, the sub-bars, cycles and depth) and reads what comes
//! back as untrusted; this module keeps the text, holds the table to [`MAX_BUTTON_BARS`] rows, a
//! name to [`MAX_BUTTON_BAR_NAME`] characters and a spec to [`MAX_BUTTON_BAR_SPEC`] bytes. The
//! table lives in `button_bars.json` beside the database, like every table that changes while the
//! program runs ([`crate::JsonStore`]); a folder an older build wrote still has it in the
//! database, and [`adopt`] copies it out the first time this build reads it - which is also how
//! the bar "Default" that the migration made arrives. An untouched legacy seed is refreshed
//! after adoption; customized bars keep their exact contents.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::Row as _;

use crate::{Db, DbError, JsonStore, Result};

/// The table's file.
const TABLE: &str = "button_bars";

/// The initial toolbar's command rows; `None` separates command groups.
pub const DEFAULT_BUTTON_BAR_ROWS: &[Option<&str>] = &[
    Some("panel.refresh"),
    None,
    Some("view_full"),
    Some("view_brief"),
    Some("view_thumbnails"),
    None,
    Some("panel.select_all"),
    Some("panel.deselect_all"),
    Some("panel.select_by_mask"),
    Some("panel.deselect_by_mask"),
    Some("panel.invert_selection"),
    None,
    Some("archive.pack_here"),
    Some("archive.extract_here"),
    None,
    Some("files.find_dialog"),
    Some("multi_rename.open_dialog"),
    Some("sync.open_dialog"),
    Some("compare.select_differences"),
    None,
    Some("panel.toggle_terminal"),
];

// Recognize the untouched default before adding Compare directories.
const PRE_COMPARE_ROWS: &[Option<&str>] = &[
    Some("panel.refresh"),
    None,
    Some("view_full"),
    Some("view_brief"),
    Some("view_thumbnails"),
    None,
    Some("panel.select_all"),
    Some("panel.deselect_all"),
    Some("panel.select_by_mask"),
    Some("panel.deselect_by_mask"),
    Some("panel.invert_selection"),
    None,
    Some("archive.pack_here"),
    Some("archive.extract_here"),
    None,
    Some("files.find_dialog"),
    Some("multi_rename.open_dialog"),
    Some("sync.open_dialog"),
    None,
    Some("panel.toggle_terminal"),
];

// Keep the previous opposite-panel archive actions recognizable without changing custom bars.
const PRE_HERE_ROWS: &[Option<&str>] = &[
    Some("panel.refresh"),
    None,
    Some("view_full"),
    Some("view_brief"),
    Some("view_thumbnails"),
    None,
    Some("panel.select_all"),
    Some("panel.deselect_all"),
    Some("panel.select_by_mask"),
    Some("panel.deselect_by_mask"),
    Some("panel.invert_selection"),
    None,
    Some("archive.pack"),
    Some("archive.extract"),
    None,
    Some("files.find_dialog"),
    Some("multi_rename.open_dialog"),
    Some("sync.open_dialog"),
    None,
    Some("panel.toggle_terminal"),
];

// Keep historical seeds independent of later additions so upgrades match only untouched bars.
const PRE_SELECTION_ROWS: &[Option<&str>] = &[
    Some("panel.refresh"),
    None,
    Some("view_full"),
    Some("view_brief"),
    Some("view_thumbnails"),
    None,
    Some("panel.invert_selection"),
    None,
    Some("archive.pack"),
    Some("archive.extract"),
    None,
    Some("files.find_dialog"),
    Some("multi_rename.open_dialog"),
    Some("sync.open_dialog"),
    None,
    Some("panel.toggle_terminal"),
];

fn spec_for_rows(rows: &[Option<&str>]) -> Value {
    let items: Vec<Value> = rows
        .iter()
        .map(|row| match row {
            Some(command) => serde_json::json!({
                "type": "button",
                "action": {"command": {"kind": "internal", "command": command}},
            }),
            None => serde_json::json!({"type": "separator"}),
        })
        .collect();
    serde_json::json!({"version": 1, "items": items})
}

fn legacy_default_spec() -> Value {
    let mut rows: Vec<_> = PRE_SELECTION_ROWS
        .iter()
        .copied()
        .filter(|row| *row != Some("view_thumbnails"))
        .collect();
    rows.swap(2, 3);
    spec_for_rows(&rows)
}

/// Update only known untouched seeds, preserving all user customizations.
pub(crate) fn refresh_default(store: &JsonStore) -> Result<()> {
    let Some(mut row) = store.one(TABLE, &Value::from(1))? else {
        return Ok(());
    };
    if row.get("name").and_then(Value::as_str) != Some("Default") {
        return Ok(());
    }
    let spec = row
        .get("spec")
        .and_then(Value::as_str)
        .and_then(|text| serde_json::from_str::<Value>(text).ok());
    if spec.as_ref().is_some_and(|spec| {
        *spec == legacy_default_spec()
            || *spec == spec_for_rows(PRE_SELECTION_ROWS)
            || *spec == spec_for_rows(PRE_HERE_ROWS)
            || *spec == spec_for_rows(PRE_COMPARE_ROWS)
    }) {
        row["spec"] = Value::String(spec_for_rows(DEFAULT_BUTTON_BAR_ROWS).to_string());
        store.put(TABLE, row)?;
    }
    Ok(())
}

/// The most button bars kept.
pub const MAX_BUTTON_BARS: usize = 64;

/// The longest name of a bar, in characters.
pub const MAX_BUTTON_BAR_NAME: usize = 64;

/// The largest spec of a bar, in bytes of its JSON.
pub const MAX_BUTTON_BAR_SPEC: usize = 64 * 1024;

/// One button bar as stored: its spec is the engine's JSON.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredButtonBar {
    pub id: i64,
    pub name: String,
    pub spec: String,
}

/// Why a change of the button bars was refused or failed.
#[derive(Debug, thiserror::Error)]
pub enum ButtonBarStoreError {
    /// No bar has this id.
    #[error("there is no button bar {id}")]
    NotFound { id: i64 },
    /// The table holds its most bars already.
    #[error("at most {max} button bars are kept")]
    TooMany { max: usize },
    /// The name is empty, too long or holds a control character.
    #[error("a bar's name has 1 to {max} characters and no control character")]
    Name { max: usize },
    /// The spec is larger than [`MAX_BUTTON_BAR_SPEC`] bytes.
    #[error("a bar's buttons take at most {max} bytes")]
    SpecTooLarge { max: usize },
    #[error(transparent)]
    Db(#[from] DbError),
}

impl ButtonBarStoreError {
    /// Whether a write failed on a name another bar has: the store answers
    /// [`DbError::NameTaken`], which is what the engine turns into its own message.
    #[must_use]
    pub fn is_unique_violation(&self) -> bool {
        matches!(self, Self::Db(error) if error.is_unique_violation())
    }
}

/// A `Result` of the button bars.
pub(crate) type StoreResult<T> = std::result::Result<T, ButtonBarStoreError>;

impl Db {
    /// Every button bar, by id: the bar "Default" of the first start first.
    ///
    /// # Errors
    ///
    /// The file does not read.
    pub async fn button_bars(&self) -> StoreResult<Vec<StoredButtonBar>> {
        self.bars()
    }

    /// The button bar `id`; `None` when there is none.
    ///
    /// # Errors
    ///
    /// The file does not read.
    pub async fn button_bar(&self, id: i64) -> StoreResult<Option<StoredButtonBar>> {
        self.bar(id)
    }

    /// Stores a bar as a new one (`id` `None`) or over the bar `id`, and returns it as stored. The
    /// engine checks the spec; a name another bar has is refused here, since a JSON file has no
    /// unique index to fail on.
    ///
    /// # Errors
    ///
    /// [`ButtonBarStoreError::NotFound`], [`ButtonBarStoreError::TooMany`] for a new one beyond
    /// [`MAX_BUTTON_BARS`], a name or spec that does not fit, a taken name, or the write fails;
    /// nothing is stored.
    pub async fn save_button_bar(
        &self,
        id: Option<i64>,
        name: &str,
        spec: &str,
    ) -> StoreResult<StoredButtonBar> {
        check_name(name)?;
        check_spec(spec)?;
        let held = self.bars()?;
        if held
            .iter()
            .any(|bar| Some(bar.id) != id && bar.name.eq_ignore_ascii_case(name))
        {
            return Err(ButtonBarStoreError::Db(DbError::NameTaken {
                name: name.to_owned(),
            }));
        }
        let stored = match id {
            Some(id) => {
                if !held.iter().any(|bar| bar.id == id) {
                    return Err(ButtonBarStoreError::NotFound { id });
                }
                StoredButtonBar {
                    id,
                    name: name.to_owned(),
                    spec: spec.to_owned(),
                }
            }
            None => {
                if held.len() >= MAX_BUTTON_BARS {
                    return Err(ButtonBarStoreError::TooMany {
                        max: MAX_BUTTON_BARS,
                    });
                }
                StoredButtonBar {
                    id: 0,
                    name: name.to_owned(),
                    spec: spec.to_owned(),
                }
            }
        };
        let row = self
            .json_store()
            .put(TABLE, serde_json::to_value(stored).map_err(DbError::Serde)?)
            .map_err(ButtonBarStoreError::Db)?;
        Ok(bar_of(row))
    }

    /// Gives the bar `id` the name `name`; the bar as stored.
    ///
    /// # Errors
    ///
    /// [`ButtonBarStoreError::NotFound`], a name that does not fit or another bar has, or the
    /// write fails.
    pub async fn rename_button_bar(&self, id: i64, name: &str) -> StoreResult<StoredButtonBar> {
        check_name(name)?;
        let current = self.bar(id)?.ok_or(ButtonBarStoreError::NotFound { id })?;
        let taken = self
            .bars()?
            .into_iter()
            .any(|bar| bar.id != id && bar.name.eq_ignore_ascii_case(name));
        if taken {
            return Err(ButtonBarStoreError::Db(DbError::NameTaken {
                name: name.to_owned(),
            }));
        }
        let row = self
            .json_store()
            .put(
                TABLE,
                serde_json::to_value(StoredButtonBar {
                    name: name.to_owned(),
                    ..current
                })
                .map_err(DbError::Serde)?,
            )
            .map_err(ButtonBarStoreError::Db)?;
        Ok(bar_of(row))
    }

    /// Removes the bar `id`; whether there was one. The engine refuses a bar another opens.
    ///
    /// # Errors
    ///
    /// The write fails.
    pub async fn delete_button_bar(&self, id: i64) -> StoreResult<bool> {
        self.json_store()
            .remove(TABLE, &Value::from(id))
            .map_err(ButtonBarStoreError::Db)
    }

    /// The bars as the file holds them, by id.
    fn bars(&self) -> StoreResult<Vec<StoredButtonBar>> {
        Ok(self
            .json_store()
            .read_all(TABLE)
            .map_err(ButtonBarStoreError::Db)?
            .into_iter()
            .map(bar_of)
            .collect())
    }

    /// One bar by id.
    fn bar(&self, id: i64) -> StoreResult<Option<StoredButtonBar>> {
        Ok(self
            .json_store()
            .one(TABLE, &Value::from(id))
            .map_err(ButtonBarStoreError::Db)?
            .map(bar_of))
    }
}

/// A row as a bar; a row whose fields do not fit is read as an empty bar rather than lost, so one
/// hand edit does not hide the others.
fn bar_of(row: Value) -> StoredButtonBar {
    StoredButtonBar {
        id: row.get("id").and_then(Value::as_i64).unwrap_or(0),
        name: row
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned(),
        spec: row
            .get("spec")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned(),
    }
}

/// Refuses a name that is empty, too long or holds a control character.
fn check_name(name: &str) -> StoreResult<()> {
    let length = name.chars().count();
    if length == 0 || length > MAX_BUTTON_BAR_NAME || name.chars().any(char::is_control) {
        return Err(ButtonBarStoreError::Name {
            max: MAX_BUTTON_BAR_NAME,
        });
    }
    Ok(())
}

/// Refuses a spec larger than [`MAX_BUTTON_BAR_SPEC`] bytes.
fn check_spec(spec: &str) -> StoreResult<()> {
    if spec.len() > MAX_BUTTON_BAR_SPEC {
        return Err(ButtonBarStoreError::SpecTooLarge {
            max: MAX_BUTTON_BAR_SPEC,
        });
    }
    Ok(())
}

/// Copies the bars out of an older build's database, when `button_bars.json` is not there yet.
pub(crate) async fn adopt(writer: &mut sqlx::SqliteConnection, store: &JsonStore) -> Result<()> {
    if !store.has_file(TABLE) {
        let rows = sqlx::query("SELECT id, name, spec FROM button_bars ORDER BY id")
            .fetch_all(&mut *writer)
            .await?;
        let bars: Vec<Value> = rows
            .iter()
            .filter_map(|row| {
                let held = StoredButtonBar {
                    id: row.try_get("id").ok()?,
                    name: row.try_get("name").ok()?,
                    spec: row.try_get("spec").ok()?,
                };
                serde_json::to_value(held).ok()
            })
            .collect();
        store.adopt(TABLE, bars)?;
    }
    Ok(())
}

#[cfg(test)]
#[path = "button_bars_tests.rs"]
mod tests;
