//! The tables that change while the program runs, one JSON file each.
//!
//! `ecommander.json` holds the person's settings and nothing else: a value that the program
//! rewrites on its own - an open tab, a trusted host key, a saved workspace - does not belong in
//! the file someone opens in an editor to change their language. Each of those tables is
//! therefore its own file in the data folder, named after the table the SQLite database held:
//! `themes.json`, `tabs.json`, `known_hosts.json`, and so on. What is relational, secret-bearing
//! or written in bulk - the connections with their credentials, the queue, the logs - stays in
//! `ecommander.db` (the owner's decision of 2026-12-03, in `AGENTS.md`).
//!
//! The file itself - an object with a `version` and the `rows` under it, the name a row is found
//! by, and the order they are kept in - is `json_store/file.rs`; a person reading `themes.json`
//! sees the themes, not a serialised SQL row.
//!
//! Writes go through [`write_private_file`]: a temporary name beside the target, `0600`, flushed,
//! then renamed, so a reader never sees half a file and a failed write leaves the previous content
//! standing. Rows are held in memory between calls and written on every change, because a JSON
//! file has no transaction to defer to: what a call answers as stored is on disk by then.
//!
//! A file that does not parse is moved aside as `<table>.json.rejected` and the table starts
//! empty, the way an unreadable settings file is handled (`settings.rs`): a stray comma in a hand
//! edit costs that table, never the program's start.

use file::{check_name, following, name_of, order};

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use serde_json::Value;

use crate::DbError;
use crate::Result;
use crate::recover::LockOrRecover as _;

/// The table's file: its shape, and the name and order of its rows.
mod file;

/// The layout this build writes. A higher number in a file means a newer eCommander wrote it.
pub const VERSION: u32 = 1;

/// The tables of one data folder: their rows in memory and the files they came from.
///
/// Held behind an `Arc` by every [`crate::Db`] clone, so the window's copies and the engine's
/// share one set of tables and one set of files.
#[derive(Debug)]
pub struct JsonStore {
    /// The folder the files live in; `None` for a store that never writes.
    dir: Option<PathBuf>,
    tables: Mutex<BTreeMap<String, Table>>,
}

/// One table: its rows and the id the next row takes.
#[derive(Debug)]
struct Table {
    rows: Vec<Value>,
    /// One past the largest id the table ever held, so the id of a deleted row is never handed
    /// out again - what `AUTOINCREMENT` did, and what a caller that named a row by id relies on.
    next: i64,
}

impl JsonStore {
    /// A store whose files live in `dir`, which is created when it is missing.
    ///
    /// # Errors
    ///
    /// The folder cannot be created.
    pub fn new(dir: &Path) -> Result<Self> {
        std::fs::create_dir_all(dir).map_err(|source| DbError::CreateDir {
            path: dir.to_path_buf(),
            source,
        })?;
        Ok(Self {
            dir: Some(dir.to_path_buf()),
            tables: Mutex::new(BTreeMap::new()),
        })
    }

    /// A store that keeps its tables in memory and writes nothing: a database in memory.
    #[must_use]
    pub fn memory() -> Self {
        Self {
            dir: None,
            tables: Mutex::new(BTreeMap::new()),
        }
    }

    /// The folder the files live in; `None` for a store that writes nothing.
    #[must_use]
    pub fn dir(&self) -> Option<&Path> {
        self.dir.as_deref()
    }

    /// The file of `table`.
    #[must_use]
    pub fn file(&self, table: &str) -> PathBuf {
        self.dir.as_ref().map_or_else(
            || PathBuf::from(format!("{table}.json")),
            |dir| dir.join(format!("{table}.json")),
        )
    }

    /// Whether `table`'s file is on disk already: a table first used by this build has none, and
    /// its rows are still in the SQLite table it came from ([`JsonStore::adopt`]).
    #[must_use]
    pub fn has_file(&self, table: &str) -> bool {
        self.file(table).is_file()
    }

    /// Takes `rows` as the whole table, in memory and in the file, but only while the table has
    /// no file of its own: the one move from the database to the file, so a later edit by hand is
    /// never overwritten by an old row. Says whether anything moved.
    ///
    /// # Errors
    ///
    /// The file cannot be written.
    pub fn adopt(&self, table: &str, rows: Vec<Value>) -> Result<bool> {
        if rows.is_empty() || self.has_file(table) {
            return Ok(false);
        }
        let next = following(&rows, 1);
        {
            let mut held = self.lock();
            held.insert(
                table.to_owned(),
                Table {
                    rows: order(rows),
                    next,
                },
            );
        }
        self.write(table)?;
        Ok(true)
    }

    /// Every row of `table`, each table's rows in the store's order.
    ///
    /// # Errors
    ///
    /// `table` is not a plain file name, or its file cannot be read.
    pub fn read_all(&self, table: &str) -> Result<Vec<Value>> {
        let mut held = self.lock();
        Ok(rows_of(&mut held, self, table)?.rows.clone())
    }

    /// The rows of `table` that answer `keep`, in the store's order.
    ///
    /// # Errors
    ///
    /// As [`JsonStore::read_all`].
    pub fn select<P>(&self, table: &str, keep: P) -> Result<Vec<Value>>
    where
        P: Fn(&Value) -> bool,
    {
        Ok(self
            .read_all(table)?
            .into_iter()
            .filter(|row| keep(row))
            .collect())
    }

    /// The row of `table` named by `key` (`id`, or `key` for a table named by text).
    ///
    /// # Errors
    ///
    /// As [`JsonStore::read_all`].
    pub fn one(&self, table: &str, key: &Value) -> Result<Option<Value>> {
        Ok(self
            .read_all(table)?
            .into_iter()
            .find(|row| name_of(row).is_some_and(|held| held == key)))
    }

    /// Whether `table` holds a row named by `key`.
    ///
    /// # Errors
    ///
    /// As [`JsonStore::read_all`].
    pub fn exists(&self, table: &str, key: &Value) -> Result<bool> {
        Ok(self.one(table, key)?.is_some())
    }

    /// How many rows `table` holds.
    ///
    /// # Errors
    ///
    /// As [`JsonStore::read_all`].
    pub fn count(&self, table: &str) -> Result<usize> {
        Ok(self.read_all(table)?.len())
    }

    /// The id the next row of `table` takes: one past the largest stored, so the id of a deleted
    /// row is never handed out again - what `AUTOINCREMENT` did.
    ///
    /// # Errors
    ///
    /// As [`JsonStore::read_all`].
    pub fn next_id(&self, table: &str) -> Result<i64> {
        let mut held = self.lock();
        Ok(rows_of(&mut held, self, table)?.next)
    }

    /// Stores `row` in `table`, replacing the row of the same name and appending it when there is
    /// none; answers the row as stored, with an `id` filled in when the caller left it out or
    /// gave it 0.
    ///
    /// # Errors
    ///
    /// As [`JsonStore::read_all`], or the file cannot be written.
    pub fn put(&self, table: &str, mut row: Value) -> Result<Value> {
        let named = name_of(&row).cloned();
        if named.is_none() {
            let mut held = self.lock();
            let number = rows_of(&mut held, self, table)?.next;
            if let Some(map) = row.as_object_mut() {
                map.insert("id".to_owned(), Value::from(number));
            }
        }
        let named = name_of(&row).cloned();
        {
            let mut held = self.lock();
            let table = rows_of(&mut held, self, table)?;
            table.next = following(std::slice::from_ref(&row), table.next);
            match named {
                Some(key) => match table.rows.iter_mut().find(|row| name_of(row) == Some(&key)) {
                    Some(held) => *held = row.clone(),
                    None => table.rows.push(row.clone()),
                },
                None => table.rows.push(row.clone()),
            }
            table.rows = order(std::mem::take(&mut table.rows));
        }
        self.write(table)?;
        Ok(row)
    }

    /// Takes the row of `table` named by `key` out; whether there was one.
    ///
    /// # Errors
    ///
    /// As [`JsonStore::read_all`], or the file cannot be written.
    pub fn remove(&self, table: &str, key: &Value) -> Result<bool> {
        self.remove_where(table, |row| name_of(row) == Some(key))
            .map(|gone| gone > 0)
    }

    /// Takes every row of `table` that answers `drop` out; how many went.
    ///
    /// # Errors
    ///
    /// As [`JsonStore::read_all`], or the file cannot be written.
    pub fn remove_where<P>(&self, table: &str, gone: P) -> Result<usize>
    where
        P: Fn(&Value) -> bool,
    {
        let mut held = self.lock();
        let rows = &mut rows_of(&mut held, self, table)?.rows;
        let before = rows.len();
        rows.retain(|row| !gone(row));
        let gone = before - rows.len();
        std::mem::drop(held);
        if gone > 0 {
            self.write(table)?;
        }
        Ok(gone)
    }

    /// Replaces the whole table with `rows`: what a caller that builds a list and hands it over in
    /// one piece needs, such as the panels' tabs at the end of a session.
    ///
    /// # Errors
    ///
    /// As [`JsonStore::read_all`], or the file cannot be written.
    pub fn replace_all(&self, table: &str, rows: Vec<Value>) -> Result<()> {
        self.replace_numbered(table, rows).map(|_| ())
    }

    /// [`JsonStore::replace_all`], answering the rows as stored: every row the caller left unnamed
    /// takes an `id` of its own, in the order it was given, so a list rebuilt whole keeps the
    /// insertion order the old table's `AUTOINCREMENT` and `last_insert_rowid` gave - which is what
    /// the retention sweep deletes by, and what a caller that numbers the next table off these rows
    /// needs. One write for the whole list, because a JSON file has no transaction to batch into.
    ///
    /// # Errors
    ///
    /// As [`JsonStore::read_all`], or the file cannot be written.
    pub fn replace_numbered(&self, name: &str, rows: Vec<Value>) -> Result<Vec<Value>> {
        let mut held = self.lock();
        let table = rows_of(&mut held, self, name)?;
        let mut rows = rows;
        for row in &mut rows {
            if name_of(row).is_none()
                && let Some(map) = row.as_object_mut()
            {
                map.insert("id".to_owned(), Value::from(table.next));
                table.next += 1;
            }
        }
        table.next = following(&rows, table.next);
        table.rows = order(rows);
        let stored = table.rows.clone();
        std::mem::drop(held);
        self.write(name)?;
        Ok(stored)
    }

    /// Puts every table that has rows in memory back on disk. A store that writes on every change
    /// needs this only after a read that filled the cache without changing it.
    ///
    /// # Errors
    ///
    /// A file cannot be written; the files written before it stay written.
    pub fn flush(&self) -> Result<()> {
        let names: Vec<String> = self.lock().keys().cloned().collect();
        for name in names {
            self.write(&name)?;
        }
        Ok(())
    }

    /// The tables, held while a call reads or changes one. The lock is what keeps two writers of
    /// one table from losing a row, as one SQLite writer did.
    fn lock(&self) -> MutexGuard<'_, BTreeMap<String, Table>> {
        self.tables.lock_or_recover("db.json.tables")
    }

    /// Refuses a table name that could not be a file.
    fn check(&self, table: &str) -> Result<()> {
        check_name(table)
    }

    /// The file's rows, in the format `json_store/file.rs` defines; a file that does not parse is
    /// moved aside and answers none.
    fn load(&self, table: &str) -> Result<(Vec<Value>, i64)> {
        file::read(&self.file(table), table)
    }

    /// The table's file, written the way a backup is: never through a name that is half written.
    fn write(&self, table: &str) -> Result<()> {
        let Some(dir) = self.dir.as_ref() else {
            return Ok(());
        };
        let (rows, next) = {
            let held = self.lock();
            let found = held.get(table);
            (
                found.map_or_else(Vec::new, |held| held.rows.clone()),
                found.map(|held| held.next),
            )
        };
        file::write(&dir.join(format!("{table}.json")), table, &rows, next)
    }
}

/// One table's rows, read from its file into the map the first time it is asked for.
///
/// A free function rather than a method so the map's borrow ends where the caller's block does:
/// the write that follows takes the lock again.
fn rows_of<'a>(
    held: &'a mut BTreeMap<String, Table>,
    store: &JsonStore,
    table: &str,
) -> Result<&'a mut Table> {
    store.check(table)?;
    if !held.contains_key(table) {
        let (rows, next) = store.load(table)?;
        held.insert(table.to_owned(), Table { rows, next });
    }
    Ok(held
        .get_mut(table)
        .expect("the table was read into the map just above"))
}

#[cfg(test)]
#[path = "json_store_tests.rs"]
mod tests;
