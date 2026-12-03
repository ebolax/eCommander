//! Workspaces (RC-100-68): what both panels show, saved under a name that is unique without
//! regard to case, in the order the person put them.
//!
//! The spec is a JSON object the engine wrote and checked
//! (`rc_engine::workspaces::WorkspaceSpec`: folders, connection ids, shell names, never a secret);
//! this module keeps the text and nothing more, and the engine checks what it reads back like any
//! other input. The table lives in `workspaces.json` beside the database, like every table that
//! changes while the program runs ([`crate::JsonStore`]); a folder an older build wrote still has
//! it in the database, and [`adopt`] copies it out the first time this build reads it.
//!
//! A workspace keeps the ids of its own colour themes (RC-100-50). A theme that was deleted is not
//! cleared from here: the themes' own delete takes the id off what names it.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::Row as _;

use crate::{Db, DbError, JsonStore, Result};

/// The table's file.
const TABLE: &str = "workspaces";

/// One workspace as stored.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredWorkspace {
    pub id: i64,
    pub name: String,
    /// Its place in the list, smallest first.
    pub sort_order: i64,
    /// The engine's JSON.
    pub spec: String,
    /// The theme ids of the light and the dark mode; `None` leaves the window's.
    pub theme_light: Option<String>,
    pub theme_dark: Option<String>,
    /// When it was made, UTC.
    pub created_at: String,
    /// When it changed last, UTC.
    pub updated_at: String,
}

/// A workspace to store: a new one, or the changes to a stored one.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WorkspacePatch {
    pub name: Option<String>,
    pub spec: Option<String>,
    /// `Some(None)` clears the theme, `None` leaves it.
    pub theme_light: Option<Option<String>>,
    pub theme_dark: Option<Option<String>>,
}

impl Db {
    /// Every workspace in the person's order.
    ///
    /// # Errors
    ///
    /// The file does not read.
    pub async fn workspaces(&self) -> Result<Vec<StoredWorkspace>> {
        self.all()
    }

    /// The workspace `id`; `None` when there is none.
    ///
    /// # Errors
    ///
    /// The file does not read.
    pub async fn workspace(&self, id: i64) -> Result<Option<StoredWorkspace>> {
        self.one(id)
    }

    /// Stores a new workspace after the last one; the workspace as stored. A name another
    /// workspace has is refused here, since a JSON file has no unique index to fail on.
    ///
    /// # Errors
    ///
    /// A taken name ([`DbError::NameTaken`]) or a write that fails; nothing is stored.
    pub async fn create_workspace(
        &self,
        name: &str,
        spec: &str,
        theme_light: Option<&str>,
        theme_dark: Option<&str>,
    ) -> Result<StoredWorkspace> {
        check_name(name)?;
        check_spec(spec)?;
        let held = self.all()?;
        if held.iter().any(|held| held.name.eq_ignore_ascii_case(name)) {
            return Err(DbError::NameTaken {
                name: name.to_owned(),
            });
        }
        let now = crate::timestamp::now_iso8601();
        let sort_order = held
            .iter()
            .map(|held| held.sort_order + 1)
            .max()
            .unwrap_or(0);
        let row = self.json_store().put(
            TABLE,
            value(&StoredWorkspace {
                id: 0,
                name: name.to_owned(),
                sort_order,
                spec: spec.to_owned(),
                theme_light: theme(themed(theme_light)),
                theme_dark: theme(themed(theme_dark)),
                created_at: now.clone(),
                updated_at: now,
            }),
        )?;
        Ok(held_of(row))
    }

    /// Changes what `patch` names of the workspace `id`; the workspace as stored now, `None`
    /// when there is none.
    ///
    /// # Errors
    ///
    /// A taken name, or a write that fails; nothing changes.
    pub async fn update_workspace(
        &self,
        id: i64,
        patch: &WorkspacePatch,
    ) -> Result<Option<StoredWorkspace>> {
        let Some(current) = self.one(id)? else {
            return Ok(None);
        };
        if let Some(spec) = patch.spec.as_deref() {
            check_spec(spec)?;
        }
        if let Some(name) = patch.name.as_deref() {
            check_name(name)?;
            let taken = self
                .all()?
                .into_iter()
                .any(|held| held.id != id && held.name.eq_ignore_ascii_case(name));
            if taken {
                return Err(DbError::NameTaken {
                    name: name.to_owned(),
                });
            }
        }
        let updated = StoredWorkspace {
            name: patch.name.clone().unwrap_or(current.name),
            spec: patch.spec.clone().unwrap_or(current.spec),
            theme_light: match &patch.theme_light {
                Some(light) => theme(light.clone()),
                None => current.theme_light,
            },
            theme_dark: match &patch.theme_dark {
                Some(dark) => theme(dark.clone()),
                None => current.theme_dark,
            },
            updated_at: crate::timestamp::now_iso8601(),
            ..current
        };
        let row = self.json_store().put(TABLE, value(&updated))?;
        Ok(Some(held_of(row)))
    }

    /// Puts the workspace `id` at `position` (from 0, the last place when beyond it) and numbers
    /// the list anew; whether there was such a workspace.
    ///
    /// # Errors
    ///
    /// The write fails; the order stays as it was.
    pub async fn move_workspace(&self, id: i64, position: usize) -> Result<bool> {
        let mut held = self.all()?;
        let Some(from) = held.iter().position(|workspace| workspace.id == id) else {
            return Ok(false);
        };
        let moved = held.remove(from);
        held.insert(position.min(held.len()), moved);
        let rows = held
            .iter()
            .enumerate()
            .map(|(place, workspace)| {
                value(&StoredWorkspace {
                    sort_order: i64::try_from(place).unwrap_or(i64::MAX),
                    ..workspace.clone()
                })
            })
            .collect();
        self.json_store().replace_all(TABLE, rows)?;
        Ok(true)
    }

    /// Removes the workspace `id`; whether there was one.
    ///
    /// # Errors
    ///
    /// The write fails.
    pub async fn delete_workspace(&self, id: i64) -> Result<bool> {
        self.json_store().remove(TABLE, &Value::from(id))
    }

    /// The workspaces as the file holds them, by place then id.
    fn all(&self) -> Result<Vec<StoredWorkspace>> {
        let mut held: Vec<StoredWorkspace> = self
            .json_store()
            .read_all(TABLE)?
            .into_iter()
            .map(held_of)
            .collect();
        held.sort_by_key(|workspace| (workspace.sort_order, workspace.id));
        Ok(held)
    }

    /// One workspace by id.
    fn one(&self, id: i64) -> Result<Option<StoredWorkspace>> {
        Ok(self.json_store().one(TABLE, &Value::from(id))?.map(held_of))
    }
}

/// The rule the old table wrote as `CHECK (length(trim(name)) > 0)`, which a JSON file has none
/// of: a name that is not blank. Refused as an identifier, so the engine reports it as it did the
/// constraint failure.
fn check_name(name: &str) -> Result<()> {
    if name.trim().is_empty() {
        return Err(DbError::BadIdentifier {
            name: name.to_owned(),
        });
    }
    Ok(())
}

/// The rule `CHECK (json_valid(spec))`: the spec is the engine's JSON, and a value that does not
/// parse is refused before it reaches the file.
fn check_spec(spec: &str) -> Result<()> {
    serde_json::from_str::<Value>(spec).map_err(|source| DbError::Json {
        key: TABLE.to_owned(),
        source,
    })?;
    Ok(())
}

/// A workspace as a row.
fn value(workspace: &StoredWorkspace) -> Value {
    serde_json::to_value(workspace).unwrap_or(Value::Null)
}

/// A row as a workspace; a row whose fields do not fit reads as an empty one rather than vanish.
fn held_of(row: Value) -> StoredWorkspace {
    serde_json::from_value(row).unwrap_or(StoredWorkspace {
        id: 0,
        name: String::new(),
        sort_order: 0,
        spec: String::new(),
        theme_light: None,
        theme_dark: None,
        created_at: String::new(),
        updated_at: String::new(),
    })
}

/// An empty theme text is no theme: the window's own applies.
fn themed(text: Option<&str>) -> Option<String> {
    text.map(str::trim)
        .filter(|text| !text.is_empty())
        .map(str::to_owned)
}

/// The same, for a value already owned.
fn theme(text: Option<String>) -> Option<String> {
    text.map(|text| text.trim().to_owned())
        .filter(|text| !text.is_empty())
}

/// Copies the workspaces out of an older build's database, when `workspaces.json` is not there.
pub(crate) async fn adopt(writer: &mut sqlx::SqliteConnection, store: &JsonStore) -> Result<()> {
    if !store.has_file(TABLE) {
        let rows = sqlx::query(
            "SELECT id, name, sort_order, spec, theme_light, theme_dark, created_at, updated_at \
             FROM workspaces ORDER BY sort_order, id",
        )
        .fetch_all(&mut *writer)
        .await?;
        let held: Vec<Value> = rows
            .iter()
            .filter_map(|row| {
                let workspace = StoredWorkspace {
                    id: row.try_get("id").ok()?,
                    name: row.try_get("name").ok()?,
                    sort_order: row.try_get("sort_order").ok()?,
                    spec: row.try_get("spec").ok()?,
                    theme_light: row.try_get("theme_light").ok()?,
                    theme_dark: row.try_get("theme_dark").ok()?,
                    created_at: row.try_get("created_at").ok()?,
                    updated_at: row.try_get("updated_at").ok()?,
                };
                serde_json::to_value(workspace).ok()
            })
            .collect();
        store.adopt(TABLE, held)?;
    }
    Ok(())
}

#[cfg(test)]
#[path = "workspaces_tests.rs"]
mod tests;
