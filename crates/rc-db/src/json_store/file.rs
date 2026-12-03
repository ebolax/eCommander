//! A table's file: its shape on disk, and what a row is named by.
//!
//! Split from [`crate::JsonStore`] to keep the file under the length the repository allows; the
//! store holds the rows in memory, this holds how they are read and written.
//!
//! A file is an object, not a bare array:
//!
//! ```json
//! { "version": 1, "rows": [ { "id": 1, "name": "Default" } ] }
//! ```
//!
//! The `version` is there so a later layout can be recognised instead of read as broken, and the
//! `rows` array keeps each row's fields as the module that owns the table defines them - a person
//! reading `themes.json` sees the themes, not a serialised SQL row.
//!
//! A file that does not parse is moved aside as `<table>.json.rejected` and the table starts
//! empty, the way an unreadable settings file is handled (`settings.rs`): a stray comma in a hand
//! edit costs that table, never the program's start.

use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::DbError;
use crate::Result;
use crate::write_private_file;

use super::VERSION;

/// A table's file.
#[derive(Debug, Serialize, Deserialize)]
struct File {
    /// Read so a newer file can be refused; nothing else uses it.
    #[serde(default = "version")]
    #[allow(dead_code, reason = "read to refuse a newer file, not otherwise used")]
    version: u32,
    #[serde(default)]
    rows: Vec<Value>,
    /// Absent in a file written by hand: the rows say what the counter has to be.
    #[serde(default)]
    next: Option<i64>,
}

fn version() -> u32 {
    VERSION
}

/// The file's rows and the id the next one takes. A file that is not there is an empty table
/// whose first row takes 1; one that does not parse is moved aside and answers the same, so a
/// person's bad edit costs its table and not the start.
pub(super) fn read(path: &Path, table: &str) -> Result<(Vec<Value>, i64)> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(source) if source.kind() == io::ErrorKind::NotFound => return Ok((Vec::new(), 1)),
        Err(source) => {
            return Err(DbError::TableFile {
                path: path.to_path_buf(),
                source,
            });
        }
    };
    match serde_json::from_str::<File>(&text) {
        // A file written by hand has no counter: the rows say what the next id has to be.
        Ok(file) => {
            let next = file.next.unwrap_or(0).max(following(&file.rows, 1));
            Ok((file.rows, next))
        }
        Err(source) => {
            let rejected = rejected(path);
            match std::fs::rename(path, &rejected) {
                Ok(()) => tracing::error!(
                    %source,
                    table,
                    rejected = %rejected.display(),
                    "a table file does not parse; it is moved aside and the table starts empty"
                ),
                Err(moved) => tracing::error!(
                    %source,
                    %moved,
                    table,
                    "an unreadable table file cannot be moved aside; the table starts empty"
                ),
            }
            Ok((Vec::new(), 1))
        }
    }
}

/// `rows` as the table's file, written the way a backup is: never through a name that is half
/// written, and owner-only like every file beside the database (RC-080-68).
pub(super) fn write(path: &Path, table: &str, rows: &[Value], next: Option<i64>) -> Result<()> {
    let text = serde_json::to_string_pretty(&File {
        version: VERSION,
        rows: rows.to_vec(),
        next,
    })
    .map_err(|source| DbError::Json {
        key: table.to_owned(),
        source,
    })?;
    write_private_file(path, text.as_bytes(), true).map_err(|source| DbError::TableFile {
        path: path.to_path_buf(),
        source: io::Error::other(source.to_string()),
    })
}

/// The name an unreadable table file is moved to: `<table>.json.rejected`, beside the good one.
fn rejected(path: &Path) -> PathBuf {
    let name = format!(
        "{}.rejected",
        path.file_name()
            .map_or_else(String::new, |name| name.to_string_lossy().into_owned())
    );
    match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent.join(name),
        _ => PathBuf::from(name),
    }
}

/// The id the row after `rows` takes: one past the largest stored, never below `was`.
pub(super) fn following(rows: &[Value], was: i64) -> i64 {
    rows.iter()
        .filter_map(|row| row.get("id").and_then(Value::as_i64))
        .max()
        .map_or(was, |largest| largest + 1)
        .max(was)
}

/// The rows in the store's order: by name, so a file reads top to bottom like the list on screen.
/// `Value` has no order of its own, so the name is read into a plain key first: numbered rows by
/// id, rows named by text in that text's order, and an unnamed row - one a caller is about to be
/// given an id - last.
pub(super) fn order(mut rows: Vec<Value>) -> Vec<Value> {
    rows.sort_by_key(sort_key);
    rows
}

/// What `order` compares two rows by.
fn sort_key(row: &Value) -> (u8, i64, String) {
    match name_of(row) {
        Some(Value::Number(_)) => (
            0,
            row.get("id").and_then(Value::as_i64).unwrap_or(i64::MAX),
            String::new(),
        ),
        Some(Value::String(text)) => (1, 0, text.to_lowercase()),
        Some(_) => (0, i64::MAX, String::new()),
        None => (2, 0, String::new()),
    }
}

/// The value that names a row: its `id`, or its `key` for a table whose rows are named by text -
/// the host keys, where host, port and key type together say what a row is. An `id` of 0 names
/// nothing: it is what a caller writes when it wants the store to number the row.
pub(super) fn name_of(row: &Value) -> Option<&Value> {
    match row.get("key") {
        Some(key) if !key.is_null() => Some(key),
        _ => row
            .get("id")
            .filter(|id| id.as_i64().map_or(!id.is_null(), |number| number != 0)),
    }
}

/// Refuses a table name that could not be a file: a caller's bug, never a person's text.
pub(super) fn check_name(table: &str) -> Result<()> {
    let plain = !table.is_empty()
        && table
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'));
    if plain {
        Ok(())
    } else {
        Err(DbError::BadIdentifier {
            name: table.to_owned(),
        })
    }
}
