//! Settings: one JSON value per key, held in `ecommander.json` beside the database file and
//! typed at the call.
//!
//! The file is the person's own: it is written pretty-printed with its keys sorted, so it opens
//! in Notepad, reads and edits there. A value is stored as JSON, not as a string that holds
//! JSON - `"viewer.text_zoom": 1.1`, `"appearance.name_cut": false`, a table of numbers where a
//! setting's value is one. The window reads it once when it opens; a change made in the file
//! takes effect at the next start.
//!
//! The text goes to a temporary name beside the file and is renamed into place, owner-only on
//! Unix and flushed before it takes its name (`write_private_file`), so a reader never sees half
//! a file and a failed write leaves the one that was there standing.
//!
//! A database first opened by this build still has its settings in the `settings` table: those
//! rows are copied out once, into the file, and the table is left as it is. A database in memory
//! keeps its settings in memory and writes nothing.

use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::recover::LockOrRecover as _;
use crate::{Db, DbError, Result, write_private_file};

/// The settings file's name, beside the database file in the data folder.
pub const SETTINGS_FILE: &str = "ecommander.json";

/// The database's own row that says the settings moved from its table to the file: no schema
/// row, never shown, never exported. It stays in the database with the other rows that must not
/// be a file's content, so a reset is a person deleting the file on purpose.
pub(crate) const MIGRATED_KEY: &str = "db.settings_migrated";

/// The settings file of the database at `database`: beside it, named after it - the default
/// `ecommander.db` gives the person the file they asked for, `ecommander.json`, while a second
/// database in the same folder (`other.db`, a test's, a profile's) keeps its own settings
/// (`other.json`) instead of overwriting the first one's.
#[must_use]
pub fn settings_path_for(database: &Path) -> PathBuf {
    let name = database
        .file_stem()
        .map(|stem| format!("{}.json", stem.to_string_lossy()))
        .unwrap_or_else(|| SETTINGS_FILE.to_owned());
    match database.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent.join(name),
        _ => PathBuf::from(name),
    }
}

impl Db {
    /// The settings' store, shared by every clone of this database.
    #[must_use]
    pub fn settings(&self) -> &Store {
        &self.settings
    }

    /// The setting `key` as `T`, or `None` when it was never set.
    ///
    /// # Errors
    ///
    /// The stored JSON does not fit the type asked ([`DbError::Json`]).
    pub async fn get<T: DeserializeOwned>(&self, key: &str) -> Result<Option<T>> {
        self.settings.value(key).map_or(Ok(None), |value| {
            serde_json::from_value(value)
                .map(Some)
                .map_err(|source| DbError::Json {
                    key: key.to_owned(),
                    source,
                })
        })
    }

    /// The stored JSON text of each of `keys` that is set: a caller that needs several settings
    /// per call reads them at once and decodes each as it would [`Db::get`]'s, so one bad value
    /// spoils only its own key.
    ///
    /// # Errors
    ///
    /// Never: the settings are in memory. The `Result` stays for the callers that had one.
    pub async fn get_json_many(&self, keys: &[&str]) -> Result<BTreeMap<String, String>> {
        Ok(self.settings.texts(keys))
    }

    /// Stores `value` under `key`, replacing what was there.
    ///
    /// # Errors
    ///
    /// `value` does not serialize ([`DbError::Json`]), or the file cannot be written
    /// ([`DbError::SettingsFile`]).
    pub async fn set<T: Serialize + ?Sized>(&self, key: &str, value: &T) -> Result<()> {
        let value = serde_json::to_value(value).map_err(|source| DbError::Json {
            key: key.to_owned(),
            source,
        })?;
        self.settings.set(key, value)
    }

    /// Removes the setting `key`; says whether there was one.
    ///
    /// # Errors
    ///
    /// The file cannot be written ([`DbError::SettingsFile`]).
    pub async fn delete(&self, key: &str) -> Result<bool> {
        self.settings.delete(key)
    }

    /// The stored JSON text of every key whose name starts with `prefix`, as
    /// [`Db::get_json_many`] gives it: the retention limits, which name their table in the key.
    #[must_use]
    pub async fn get_json_prefix(&self, prefix: &str) -> BTreeMap<String, String> {
        self.settings.texts_with_prefix(prefix)
    }

    /// The database's own row of `key` in the table, as the JSON text it holds: the restore's
    /// digest, which stays inside the database on purpose. What a person edits is never read
    /// here; it lives in the settings' file.
    ///
    /// # Errors
    ///
    /// The read fails.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) async fn internal_row(&self, key: &str) -> Result<Option<String>> {
        read_row(&mut *self.writer().await, key).await
    }

    /// Stores `value` as the database's own row of `key`, holding it as JSON: the counterpart of
    /// [`Db::internal_row`].
    ///
    /// # Errors
    ///
    /// The write fails.
    pub(crate) async fn set_internal_row(&self, key: &str, value: &str) -> Result<()> {
        let text = serde_json::to_string(value).unwrap_or_default();
        write_row(&mut *self.writer().await, key, &text).await
    }

    /// Removes the database's own row of `key`.
    ///
    /// # Errors
    ///
    /// The write fails.
    pub(crate) async fn forget_internal_row(&self, key: &str) -> Result<()> {
        forget_row(&mut *self.writer().await, key).await
    }
}

/// The settings of one database: the file's keys in memory and the file they came from.
///
/// Held behind an `Arc` by every [`Db`] clone, so the window's copies and the engine's share one
/// set and one file.
#[derive(Debug)]
pub struct Store {
    /// The file; `None` for a database in memory, which writes nothing.
    file: Option<PathBuf>,
    values: Mutex<BTreeMap<String, Value>>,
}

/// The shared store of a database.
pub type SharedStore = Arc<Store>;

impl Store {
    /// The store of `file`, read from it when it is there; `None` for a database in memory.
    ///
    /// A file that does not read or does not parse never stops the program: it is moved aside as
    /// `<file>.rejected`, its name kept for the person to fix, and the run starts on the schema's
    /// defaults with a warning in the error log. This is the file a person edits by hand, so a
    /// stray comma costs the settings it holds, never the window.
    pub(crate) fn load(file: Option<PathBuf>) -> Self {
        let Some(path) = file else {
            return Self::memory();
        };
        let values = match std::fs::read_to_string(&path) {
            Ok(text) => parse(&path, &text).unwrap_or_else(|error| {
                let rejected = rejected_path(&path);
                match std::fs::rename(&path, &rejected) {
                    Ok(()) => tracing::error!(
                        %error,
                        rejected = %rejected.display(),
                        "the settings file does not read; it is moved aside and the defaults hold"
                    ),
                    Err(source) => tracing::error!(
                        %source,
                        path = %path.display(),
                        "the unreadable settings file cannot be moved aside; the defaults hold"
                    ),
                }
                BTreeMap::new()
            }),
            Err(source) if source.kind() == io::ErrorKind::NotFound => BTreeMap::new(),
            Err(source) => {
                tracing::error!(
                    %source,
                    path = %path.display(),
                    "the settings file does not read; the defaults hold"
                );
                BTreeMap::new()
            }
        };
        Self {
            file: Some(path),
            values: Mutex::new(values),
        }
    }

    /// A store that keeps its settings in memory only: a database in memory.
    #[must_use]
    pub(crate) fn memory() -> Self {
        Self {
            file: None,
            values: Mutex::new(BTreeMap::new()),
        }
    }

    /// The settings file, when there is one: what a backup copies and what a restore replaces.
    #[must_use]
    pub fn path(&self) -> Option<&Path> {
        self.file.as_deref()
    }

    /// The whole set as the file's text: what a backup writes beside the database copy.
    #[must_use]
    pub fn snapshot(&self) -> Vec<u8> {
        let text = serde_json::to_string_pretty(&*self.held())
            .expect("a map of json values always writes");
        text.into_bytes()
    }

    /// Takes `bytes` as the whole set of settings, in memory and in the file: what restoring a
    /// backup's copy does.
    ///
    /// # Errors
    ///
    /// `bytes` is not an object of settings, or the file cannot be written.
    pub fn restore(&self, bytes: &[u8]) -> Result<()> {
        let text = std::str::from_utf8(bytes).map_err(|source| DbError::SettingsFile {
            path: self
                .path()
                .unwrap_or(Path::new(SETTINGS_FILE))
                .to_path_buf(),
            source: io::Error::new(io::ErrorKind::InvalidData, source),
        })?;
        let values = parse(self.path().unwrap_or(Path::new(SETTINGS_FILE)), text)?;
        let Some(path) = &self.file else {
            *self.held_mut() = values;
            return Ok(());
        };
        // Written first: a file that does not take leaves the set in memory as it was.
        let text = serde_json::to_string_pretty(&values).map_err(|source| DbError::Json {
            key: SETTINGS_FILE.to_owned(),
            source,
        })?;
        write_private(path, text.as_bytes())?;
        *self.held_mut() = values;
        Ok(())
    }

    /// Whether the file is on disk already: a database first opened by this build has none, and
    /// its settings are still in the table.
    #[must_use]
    pub(crate) fn has_file(&self) -> bool {
        self.file.as_ref().is_some_and(|path| path.exists())
    }

    /// Takes the rows of the old `settings` table as the set: the one move from the database to
    /// the file, made once and marked by [`MIGRATED_KEY`] so it is never made again. Deleting the
    /// file afterwards is a person's reset to the defaults, not a reason to read the table.
    /// Says whether anything moved.
    pub(crate) fn adopt(
        &self,
        rows: Vec<(String, String)>,
        already_migrated: bool,
    ) -> Result<bool> {
        if self.file.is_none() || self.has_file() || already_migrated {
            return Ok(false);
        }
        let mut values = BTreeMap::new();
        for (key, text) in rows {
            match serde_json::from_str::<Value>(&text) {
                Ok(value) => {
                    values.insert(key, value);
                }
                Err(source) => {
                    tracing::warn!(key, %source, "a stored setting does not read; it is left behind");
                }
            }
        }
        if values.is_empty() {
            return Ok(false);
        }
        *self.held_mut() = values;
        self.write()?;
        Ok(true)
    }

    fn held(&self) -> MutexGuard<'_, BTreeMap<String, Value>> {
        self.values.lock_or_recover("db.settings")
    }

    fn held_mut(&self) -> MutexGuard<'_, BTreeMap<String, Value>> {
        self.values.lock_or_recover("db.settings")
    }

    /// The stored value of `key`, as a fresh `Value`.
    #[must_use]
    fn value(&self, key: &str) -> Option<Value> {
        self.held().get(key).cloned()
    }

    /// The JSON text of each of `keys` that is set.
    #[must_use]
    fn texts(&self, keys: &[&str]) -> BTreeMap<String, String> {
        let held = self.held();
        keys.iter()
            .filter_map(|key| {
                held.get(*key)
                    .map(|value| ((*key).to_owned(), value.to_string()))
            })
            .collect()
    }

    /// The JSON text of every key whose name starts with `prefix`.
    #[must_use]
    fn texts_with_prefix(&self, prefix: &str) -> BTreeMap<String, String> {
        self.held()
            .iter()
            .filter(|(key, _)| key.starts_with(prefix))
            .map(|(key, value)| (key.clone(), value.to_string()))
            .collect()
    }

    fn set(&self, key: &str, value: Value) -> Result<()> {
        self.held_mut().insert(key.to_owned(), value);
        self.write()
    }

    fn delete(&self, key: &str) -> Result<bool> {
        let gone = self.held_mut().remove(key).is_some();
        if gone {
            self.write()?;
        }
        Ok(gone)
    }

    /// Writes the whole set to the file; nothing for a database in memory.
    fn write(&self) -> Result<()> {
        let Some(path) = &self.file else {
            return Ok(());
        };
        let text = serde_json::to_string_pretty(&*self.held()).map_err(|source| DbError::Json {
            key: path.display().to_string(),
            source,
        })?;
        write_private(path, text.as_bytes())
    }
}

/// The name an unreadable settings file is moved to: `<file>.rejected`, beside the good one.
#[must_use]
fn rejected_path(path: &Path) -> PathBuf {
    let name = format!("{}.rejected", file_name_of(path));
    match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent.join(name),
        _ => PathBuf::from(name),
    }
}

/// The last part of a path, as an owned string; empty when it has none.
fn file_name_of(path: &Path) -> String {
    path.file_name()
        .map_or_else(String::new, |name| name.to_string_lossy().into_owned())
}

/// The file's text as its settings; a name that is not a string and a value that does not parse
/// are each left out with a warning, so one bad line of a hand edit costs one setting.
fn parse(path: &Path, text: &str) -> Result<BTreeMap<String, Value>> {
    let read: BTreeMap<String, Value> =
        serde_json::from_str(text).map_err(|source| DbError::SettingsFile {
            path: path.to_path_buf(),
            source: io::Error::new(io::ErrorKind::InvalidData, source),
        })?;
    Ok(read)
}

/// `bytes` into the file at `path`, the way a backup writes one.
fn write_private(path: &Path, bytes: &[u8]) -> Result<()> {
    write_private_file(path, bytes, true).map_err(|error| DbError::SettingsFile {
        path: path.to_path_buf(),
        source: io::Error::other(error.to_string()),
    })
}

/// A row of the database's `settings` table that must stay inside the database, read on
/// `connection`.
///
/// [`RESTORE_DIGEST_KEY`](crate::RESTORE_DIGEST_KEY) is such a row: the point of keeping it in
/// the database is that a program which can write files beside it cannot write a row in it, so
/// it cannot forge the digest of a staged restore. What a person may edit does not go here; it
/// lives in the settings' file, and nothing new is written to this table.
pub(crate) async fn read_row(
    connection: &mut sqlx::SqliteConnection,
    key: &str,
) -> Result<Option<String>> {
    Ok(
        sqlx::query_scalar("SELECT value FROM settings WHERE key = ?")
            .bind(key)
            .fetch_optional(connection)
            .await?,
    )
}

/// Stores an internal row of the database's `settings` table, on `connection`.
pub(crate) async fn write_row(
    connection: &mut sqlx::SqliteConnection,
    key: &str,
    text: &str,
) -> Result<()> {
    sqlx::query(
        "INSERT INTO settings (key, value) VALUES (?, ?) \
         ON CONFLICT (key) DO UPDATE SET value = excluded.value, \
         updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')",
    )
    .bind(key)
    .bind(text)
    .execute(connection)
    .await?;
    Ok(())
}

/// Removes an internal row of the database's `settings` table.
pub(crate) async fn forget_row(connection: &mut sqlx::SqliteConnection, key: &str) -> Result<()> {
    sqlx::query("DELETE FROM settings WHERE key = ?")
        .bind(key)
        .execute(connection)
        .await?;
    Ok(())
}

/// The settings of the database at `database`, read straight from its file before anything has
/// a [`Db`]: what a restore looks at for the digest of the file it staged.
///
/// `None` when there is no file, it does not read, or the key is not in it.
#[must_use]
pub fn read_setting_of(database: &Path, key: &str) -> Option<String> {
    let path = settings_path_for(database);
    let text = std::fs::read_to_string(&path).ok()?;
    let values = parse(&path, &text).ok()?;
    values.get(key).map(Value::to_string)
}

/// Removes one setting from the file of the database at `database`, leaving the rest as they
/// are: the digest of a staged restore once its file was swapped in or set aside. Says nothing
/// when the file does not read, which only ever costs a stale digest that matches no file.
pub fn forget_setting_of(database: &Path, key: &str) {
    let path = settings_path_for(database);
    let Ok(text) = std::fs::read_to_string(&path) else {
        return;
    };
    let Ok(mut values) = parse(&path, &text) else {
        return;
    };
    if values.remove(key).is_none() {
        return;
    }
    let Ok(pretty) = serde_json::to_string_pretty(&values) else {
        return;
    };
    let _ = write_private(&path, pretty.as_bytes());
}

#[cfg(test)]
#[path = "settings_tests.rs"]
mod tests;
