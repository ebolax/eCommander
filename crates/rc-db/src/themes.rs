//! Own colour themes (RC-100-50): a set of colours a person made, kept under a name that is
//! unique without regard to case. The built-in themes are code in the window, never rows here.
//!
//! The tokens are a JSON object the engine wrote and checked (`token -> "#rrggbb"`); this module
//! keeps the text and nothing more, and the engine checks what it reads back like any other
//! input. The table lives in `themes.json` beside the database, like every table that changes
//! while the program runs ([`crate::JsonStore`]); a folder written by an older build still has it
//! in the database, and [`adopt`] copies it out the first time this build reads it.
//!
//! A theme is named by the engine's id, such as `own-1f2e3d4c`, which stays when the theme is
//! renamed. Two themes never share a name: a JSON file has no unique index to fail on, so the
//! write looks the name up first and answers [`crate::DbError::NameTaken`], which the engine turns
//! into its own `NameTaken` exactly as it did for the constraint.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::Row as _;

use crate::{Db, DbError, JsonStore, Result};

/// The table's file.
pub(crate) const TABLE: &str = "themes";

/// One own theme as stored.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredTheme {
    /// The engine's id, such as `own-1f2e3d4c`; it stays when the theme is renamed.
    pub id: String,
    pub name: String,
    /// The theme is for the dark mode; otherwise for the light one.
    pub dark: bool,
    /// Empty for the system's accent, else `#rrggbb`.
    pub accent: String,
    /// The JSON object `token -> "#rrggbb"`.
    pub tokens: String,
    /// When it was saved last, UTC.
    pub saved_at: String,
}

impl Db {
    /// Every own theme: the light ones first, each mode by name.
    ///
    /// # Errors
    ///
    /// The file does not read.
    pub async fn themes(&self) -> Result<Vec<StoredTheme>> {
        self.themes_raw()
    }

    /// The own theme `id`; `None` when there is none.
    ///
    /// # Errors
    ///
    /// The file does not read.
    pub async fn theme(&self, id: &str) -> Result<Option<StoredTheme>> {
        Ok(self
            .json_store()
            .one(TABLE, &Value::String(id.to_owned()))?
            .and_then(theme))
    }

    /// Stores `theme` under its id, replacing the theme of that id; the theme as saved. A blank
    /// name, a name another theme has, or tokens that are no JSON are refused and nothing changes.
    ///
    /// # Errors
    ///
    /// [`DbError::BadIdentifier`] for a blank name, [`DbError::NameTaken`] for a name in use,
    /// [`DbError::Json`] for tokens that do not parse, or the write fails.
    pub async fn save_theme(&self, theme: &StoredTheme) -> Result<StoredTheme> {
        if theme.name.trim().is_empty() {
            return Err(DbError::BadIdentifier {
                name: theme.name.clone(),
            });
        }
        serde_json::from_str::<Value>(&theme.tokens).map_err(|source| DbError::Json {
            key: "appearance.theme".to_owned(),
            source,
        })?;
        let stored = StoredTheme {
            saved_at: crate::timestamp::now_iso8601(),
            ..theme.clone()
        };
        let taken = self
            .themes_raw()?
            .into_iter()
            .any(|other| other.id != stored.id && other.name.eq_ignore_ascii_case(&stored.name));
        if taken {
            return Err(DbError::NameTaken {
                name: stored.name.clone(),
            });
        }
        self.json_store()
            .put(TABLE, serde_json::to_value(stored.clone())?)?;
        Ok(stored)
    }

    /// Removes the own theme `id` and takes it off the connections that named it; whether there
    /// was one.
    ///
    /// The old build read a dangling id back as `NULL` on every read, because the themes were a
    /// table of the same database. The themes are a file now, so a read cannot ask the database
    /// that question; clearing the connections when the theme goes is the same guarantee, stated
    /// once at the moment it becomes true (RC-100-51).
    ///
    /// # Errors
    ///
    /// The write fails.
    pub async fn delete_theme(&self, id: &str) -> Result<bool> {
        let gone = self
            .json_store()
            .remove(TABLE, &Value::String(id.to_owned()))?;
        if gone {
            let mut writer = self.writer().await;
            // Two literal statements rather than one built from a name: the columns are known.
            sqlx::query(
                "UPDATE connections SET theme_light = NULL, \
                 updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') WHERE theme_light = ?",
            )
            .bind(id)
            .execute(&mut *writer)
            .await?;
            sqlx::query(
                "UPDATE connections SET theme_dark = NULL, \
                 updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') WHERE theme_dark = ?",
            )
            .bind(id)
            .execute(&mut *writer)
            .await?;
        }
        Ok(gone)
    }

    /// The themes as the file holds them, the light ones first and each mode by name: the order
    /// the settings' list shows them in.
    fn themes_raw(&self) -> Result<Vec<StoredTheme>> {
        let mut held: Vec<StoredTheme> = self
            .json_store()
            .read_all(TABLE)?
            .into_iter()
            .filter_map(theme)
            .collect();
        held.sort_by(|a, b| {
            a.dark
                .cmp(&b.dark)
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        });
        Ok(held)
    }
}

/// A row as a theme; a row whose fields do not fit is left out, as a row the engine wrote
/// wrongly would be.
fn theme(row: Value) -> Option<StoredTheme> {
    serde_json::from_value(row).ok()
}

/// Copies the themes out of an older build's database, when `themes.json` is not there yet.
pub(crate) async fn adopt(writer: &mut sqlx::SqliteConnection, store: &JsonStore) -> Result<()> {
    if !store.has_file(TABLE) {
        let rows = sqlx::query(
            "SELECT id, name, dark, accent, tokens, saved_at FROM themes ORDER BY dark, \
             name COLLATE NOCASE, id",
        )
        .fetch_all(&mut *writer)
        .await?;
        let themes: Vec<Value> = rows
            .iter()
            .filter_map(|row| {
                let held = StoredTheme {
                    id: row.try_get("id").ok()?,
                    name: row.try_get("name").ok()?,
                    // The column is an INTEGER of 0 or 1.
                    dark: row.try_get::<i64, _>("dark").ok()? != 0,
                    accent: row.try_get("accent").ok()?,
                    tokens: row.try_get("tokens").ok()?,
                    saved_at: row.try_get("saved_at").ok()?,
                };
                serde_json::to_value(held).ok()
            })
            .collect();
        store.adopt(TABLE, themes)?;
    }
    Ok(())
}

#[cfg(test)]
#[path = "themes_tests.rs"]
mod tests;
