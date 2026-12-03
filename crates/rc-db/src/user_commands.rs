//! Own commands (`user_commands.json`, migration 0027, RC-100-86): Total Commander's `em_<name>`
//! commands, each a program, a list of keymap rows or another own command, with its parameters,
//! folder, window and whether it starts as administrator.
//!
//! The engine checks what goes in (the name, the kind, the rows, the placeholders) and reads what
//! comes back as untrusted; this module keeps the rows, holds the table to [`MAX_USER_COMMANDS`]
//! rows and every field to [`MAX_USER_COMMAND_FIELD`] characters, and keeps the checks the old
//! columns carried. The Start menu's tree is `start_menu.rs`; both tables are durable
//! ([`crate::DURABLE_TABLES`]).
//!
//! The table lives in `user_commands.json` beside the database because a person changes it while
//! the program runs ([`crate::JsonStore`]); [`adopt`] copies an older folder's rows out of the
//! database once.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::Row as _;

use crate::{Db, DbError, JsonStore, Result, timestamp};

/// The table's file.
const TABLE: &str = "user_commands";

/// The most own commands kept.
pub const MAX_USER_COMMANDS: usize = 512;

/// The most characters of one field (command, parameters, folder, tooltip, title, symbol).
pub const MAX_USER_COMMAND_FIELD: usize = 4096;

/// The shortest and the longest name the table takes: `em_` and at least one character.
const NAME_RANGE: std::ops::RangeInclusive<usize> = 4..=43;

/// What a command does, as stored: the fields an own command and a Start menu entry share.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommandFields {
    /// `program`, `internal` or `own`.
    pub kind: String,
    /// The program, the keymap rows separated by commas, or the `em_` name.
    pub command: String,
    pub params: String,
    pub folder: String,
    /// `normal`, `minimized` or `maximized`.
    pub show: String,
    pub elevated: bool,
}

/// A command that does nothing yet: a program, in its normal window. The old columns carried
/// these as defaults, and a caller that names no kind means them.
impl Default for CommandFields {
    fn default() -> Self {
        Self {
            kind: "program".to_owned(),
            command: String::new(),
            params: String::new(),
            folder: String::new(),
            show: "normal".to_owned(),
            elevated: false,
        }
    }
}

/// The kinds a command may have, the words the old column's `CHECK` named.
pub(crate) const COMMAND_KINDS: [&str; 3] = ["program", "internal", "own"];

/// The windows a command may start in.
pub(crate) const SHOWS: [&str; 3] = ["normal", "minimized", "maximized"];

impl CommandFields {
    /// A row's command fields; `kind_column` names the column that holds the kind, which is
    /// `command_kind` in `start_menu_items`.
    pub(crate) fn of(row: &Value, kind_column: &str) -> Self {
        Self {
            kind: text(row, kind_column),
            command: text(row, "command"),
            params: text(row, "params"),
            folder: text(row, "folder"),
            show: text_or(row, "show", "normal"),
            elevated: row
                .get("elevated")
                .and_then(Value::as_bool)
                .unwrap_or(false),
        }
    }

    /// The fields as the file's fields.
    pub(crate) fn parts(&self, kind_column: &str) -> Vec<(String, Value)> {
        let mut parts = vec![(kind_column.to_owned(), Value::from(self.kind.clone()))];
        parts.extend([
            ("command".to_owned(), Value::from(self.command.clone())),
            ("params".to_owned(), Value::from(self.params.clone())),
            ("folder".to_owned(), Value::from(self.folder.clone())),
            ("show".to_owned(), Value::from(self.show.clone())),
            ("elevated".to_owned(), Value::from(self.elevated)),
        ]);
        parts
    }
}

/// One own command to store.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UserCommandRecord {
    /// `em_<name>`, in lower case.
    pub name: String,
    pub fields: CommandFields,
    pub tooltip: String,
    /// The symbol's file and its index in it; empty for none.
    pub icon_path: String,
    pub icon_index: i64,
}

/// One own command as stored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredUserCommand {
    pub id: i64,
    pub record: UserCommandRecord,
}

/// Why a change of the own commands or the Start menu was refused or failed.
#[derive(Debug, thiserror::Error)]
pub enum UserCommandStoreError {
    /// No row has this id.
    #[error("there is no row {id}")]
    NotFound { id: i64 },
    /// The table holds its most rows already.
    #[error("at most {max} rows are kept")]
    TooMany { max: usize },
    /// A field is longer than [`MAX_USER_COMMAND_FIELD`] characters.
    #[error("the field {field} has more than {max} characters")]
    Field { field: &'static str, max: usize },
    /// The parent of a Start menu row is no submenu.
    #[error("row {id} is no submenu")]
    NotASubmenu { id: i64 },
    /// A submenu would move into itself or below.
    #[error("a submenu cannot move into itself or one of its submenus")]
    Cycle,
    /// The Start menu would nest deeper than [`crate::START_MENU_MAX_DEPTH`].
    #[error("the Start menu nests at most {max} levels deep")]
    TooDeep { max: usize },
    /// A submenu that still holds rows would become an entry or a separator.
    #[error("submenu {id} still holds rows")]
    NotEmpty { id: i64 },
    #[error(transparent)]
    Db(#[from] DbError),
}

impl From<sqlx::Error> for UserCommandStoreError {
    fn from(error: sqlx::Error) -> Self {
        Self::Db(DbError::Sqlx(error))
    }
}

impl UserCommandStoreError {
    /// Whether a write failed on a name another row has: what the old unique index answered with
    /// a constraint error.
    #[must_use]
    pub fn is_unique_violation(&self) -> bool {
        matches!(self, Self::Db(error) if error.is_unique_violation())
    }
}

pub(crate) type StoreResult<T> = std::result::Result<T, UserCommandStoreError>;

impl Db {
    /// Every own command, by name.
    ///
    /// # Errors
    ///
    /// The file does not read.
    pub async fn user_commands(&self) -> StoreResult<Vec<StoredUserCommand>> {
        let mut held = self.held_commands()?;
        held.sort_by(|a, b| {
            (a.record.name.to_lowercase(), a.id).cmp(&(b.record.name.to_lowercase(), b.id))
        });
        Ok(held)
    }

    /// The own command named `name` (case does not count); `None` when there is none.
    ///
    /// # Errors
    ///
    /// The file does not read.
    pub async fn user_command_named(&self, name: &str) -> StoreResult<Option<StoredUserCommand>> {
        Ok(self
            .held_commands()?
            .into_iter()
            .find(|held| held.record.name.eq_ignore_ascii_case(name)))
    }

    /// Stores `record` as a new own command (`id` `None`) or over the command `id`; the command
    /// as stored.
    ///
    /// # Errors
    ///
    /// [`UserCommandStoreError::NotFound`], [`UserCommandStoreError::TooMany`] for a new one
    /// beyond [`MAX_USER_COMMANDS`], [`UserCommandStoreError::Field`] for a field too long, a name
    /// another command has, or a kind the table does not know; nothing is stored.
    pub async fn save_user_command(
        &self,
        id: Option<i64>,
        record: &UserCommandRecord,
    ) -> StoreResult<StoredUserCommand> {
        check_fields(&record.fields)?;
        check_field("tooltip", &record.tooltip)?;
        check_field("icon_path", &record.icon_path)?;
        check_record(record)?;
        let held = self.held_commands()?;
        let taken = held.iter().any(|other| {
            other.id != id.unwrap_or(0) && other.record.name.eq_ignore_ascii_case(&record.name)
        });
        if taken {
            return Err(DbError::NameTaken {
                name: record.name.clone(),
            }
            .into());
        }
        let created = match id {
            Some(id) => {
                if !held.iter().any(|other| other.id == id) {
                    return Err(UserCommandStoreError::NotFound { id });
                }
                self.json_store()
                    .one(TABLE, &Value::from(id))
                    .ok()
                    .flatten()
                    .map(|row| text(&row, "created_at"))
                    .unwrap_or_default()
            }
            None => {
                if held.len() >= MAX_USER_COMMANDS {
                    return Err(UserCommandStoreError::TooMany {
                        max: MAX_USER_COMMANDS,
                    });
                }
                // A new row: the store stamps both times.
                String::new()
            }
        };
        let stored = self
            .json_store()
            .put(TABLE, row_of(id.unwrap_or(0), record, &created))?;
        Ok(held_of(stored))
    }

    /// Removes the own command `id`; whether there was one.
    ///
    /// # Errors
    ///
    /// The write fails.
    pub async fn delete_user_command(&self, id: i64) -> StoreResult<bool> {
        Ok(self.json_store().remove(TABLE, &Value::from(id))?)
    }

    /// The commands as the file holds them.
    fn held_commands(&self) -> StoreResult<Vec<StoredUserCommand>> {
        Ok(self
            .json_store()
            .read_all(TABLE)?
            .into_iter()
            .map(held_of)
            .collect())
    }
}

/// A command as the file's row: the fields flat, as the table held them as columns, so the file
/// reads like the list on screen. `id` 0 asks the store for the next one.
fn row_of(id: i64, record: &UserCommandRecord, created: &str) -> Value {
    let mut row = serde_json::Map::new();
    row.insert("id".to_owned(), Value::from(id));
    row.insert("name".to_owned(), Value::from(record.name.clone()));
    for (key, value) in record.fields.parts("kind") {
        row.insert(key, value);
    }
    row.insert("tooltip".to_owned(), Value::from(record.tooltip.clone()));
    row.insert(
        "icon_path".to_owned(),
        Value::from(record.icon_path.clone()),
    );
    row.insert("icon_index".to_owned(), Value::from(record.icon_index));
    let now = timestamp::now_iso8601();
    row.insert("updated_at".to_owned(), Value::from(now.clone()));
    row.insert(
        "created_at".to_owned(),
        Value::from(if created.is_empty() {
            now
        } else {
            created.to_owned()
        }),
    );
    Value::Object(row)
}

/// The file's row as a command; a row whose fields do not fit reads with the defaults the table
/// gave rather than vanish, so one hand edit does not hide the other commands.
fn held_of(row: Value) -> StoredUserCommand {
    StoredUserCommand {
        id: row.get("id").and_then(Value::as_i64).unwrap_or(0),
        record: UserCommandRecord {
            name: text(&row, "name"),
            fields: CommandFields::of(&row, "kind"),
            tooltip: text(&row, "tooltip"),
            icon_path: text(&row, "icon_path"),
            icon_index: row.get("icon_index").and_then(Value::as_i64).unwrap_or(0),
        },
    }
}

/// A row's field as text, empty when it is not there.
pub(crate) fn text(row: &Value, key: &str) -> String {
    row.get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

/// A row's field as text, or `fallback` when it is not there.
pub(crate) fn text_or(row: &Value, key: &str, fallback: &str) -> String {
    let held = text(row, key);
    if held.is_empty() {
        fallback.to_owned()
    } else {
        held
    }
}

/// The checks the old columns carried, which a JSON file has none of: the name is an `em_` name of
/// 4 to 43 characters, and the kind and the window are words the table knew.
fn check_record(record: &UserCommandRecord) -> StoreResult<()> {
    let length = record.name.chars().count();
    if !record.name.starts_with("em_") || !NAME_RANGE.contains(&length) {
        return Err(DbError::BadRow {
            table: TABLE,
            field: "name",
            value: record.name.clone(),
        }
        .into());
    }
    check_words(TABLE, record.fields.kind.as_str(), &COMMAND_KINDS, "kind")?;
    check_words(TABLE, record.fields.show.as_str(), &SHOWS, "show")
}

/// Refuses a word the table's `CHECK` did not list.
pub(crate) fn check_words(
    table: &'static str,
    value: &str,
    allowed: &[&str],
    field: &'static str,
) -> StoreResult<()> {
    if allowed.contains(&value) {
        Ok(())
    } else {
        Err(DbError::BadRow {
            table,
            field,
            value: value.to_owned(),
        }
        .into())
    }
}

/// Refuses a field longer than [`MAX_USER_COMMAND_FIELD`] characters.
pub(crate) fn check_field(field: &'static str, text: &str) -> StoreResult<()> {
    if text.chars().count() > MAX_USER_COMMAND_FIELD {
        return Err(UserCommandStoreError::Field {
            field,
            max: MAX_USER_COMMAND_FIELD,
        });
    }
    Ok(())
}

/// Refuses a command whose fields are too long.
pub(crate) fn check_fields(fields: &CommandFields) -> StoreResult<()> {
    check_field("command", &fields.command)?;
    check_field("params", &fields.params)?;
    check_field("folder", &fields.folder)
}

/// Copies the own commands out of an older build's database, when `user_commands.json` is not
/// there.
pub(crate) async fn adopt(writer: &mut sqlx::SqliteConnection, store: &JsonStore) -> Result<()> {
    if !store.has_file(TABLE) {
        let rows = sqlx::query(
            "SELECT id, name, kind, command, params, folder, show, elevated, tooltip, icon_path, \
             icon_index, created_at, updated_at FROM user_commands ORDER BY id",
        )
        .fetch_all(&mut *writer)
        .await?;
        let held: Vec<Value> = rows
            .iter()
            .map(|row| {
                let id: i64 = row.try_get("id").unwrap_or(0);
                let record = UserCommandRecord {
                    name: row.try_get("name").unwrap_or_default(),
                    fields: CommandFields {
                        kind: row.try_get("kind").unwrap_or_default(),
                        command: row.try_get("command").unwrap_or_default(),
                        params: row.try_get("params").unwrap_or_default(),
                        folder: row.try_get("folder").unwrap_or_default(),
                        show: row.try_get("show").unwrap_or_else(|_| "normal".to_owned()),
                        elevated: row.try_get::<i64, _>("elevated").unwrap_or(0) != 0,
                    },
                    tooltip: row.try_get("tooltip").unwrap_or_default(),
                    icon_path: row.try_get("icon_path").unwrap_or_default(),
                    icon_index: row.try_get("icon_index").unwrap_or(0),
                };
                let mut held = row_of(id, &record, "");
                for key in ["created_at", "updated_at"] {
                    if let Ok(value) = row.try_get::<String, _>(key) {
                        held[key] = Value::from(value);
                    }
                }
                held
            })
            .collect();
        store.adopt(TABLE, held)?;
    }
    Ok(())
}

#[cfg(test)]
#[path = "user_commands_tests.rs"]
mod tests;
