//! The errors of the database.

use std::{io, path::PathBuf};

/// The result of every database call.
pub type Result<T, E = DbError> = std::result::Result<T, E>;

/// What went wrong with the database.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum DbError {
    /// The platform reports no data directory (no home directory).
    #[error("no data directory for rCommander on this system")]
    NoDataDir,
    /// The database's directory could not be created.
    #[error("create database directory {}: {source}", path.display())]
    CreateDir {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    /// The database file or one of SQLite's files beside it could not be created or made
    /// owner-only (RC-080-68).
    #[error("make {} owner-only: {source}", path.display())]
    Permissions {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    /// SQLite or the driver failed.
    #[error("database: {0}")]
    Sqlx(#[from] sqlx::Error),
    /// A migration failed or the applied ones do not match this build.
    #[error("database migration: {0}")]
    Migrate(#[from] sqlx::migrate::MigrateError),
    /// A setting's value could not be encoded, or the stored JSON does not fit the type asked.
    #[error("setting {key}: {source}")]
    Json {
        key: String,
        #[source]
        source: serde_json::Error,
    },
    /// A table or column name that is not a plain SQL identifier.
    #[error("not a plain SQL identifier: {name:?}")]
    BadIdentifier { name: String },
    /// The settings file could not be written, or the one that is there does not read.
    #[error("settings {}: {source}", path.display())]
    SettingsFile {
        path: PathBuf,
        source: std::io::Error,
    },
    /// A table's file could not be written, or the one that is there does not read.
    #[error("table {}: {source}", path.display())]
    TableFile { path: PathBuf, source: io::Error },
    /// A value that could not be turned into the text of its file, or read back out of it.
    #[error("json: {0}")]
    Serde(#[from] serde_json::Error),
    /// A name another row of the table has. A JSON file has no unique index to fail on, so the
    /// write checks first and answers this: what [`DbError::is_unique_violation`] reports, and
    /// what the engine turns into its `NameTaken`.
    #[error("the name {name} is taken")]
    NameTaken { name: String },
    /// A value a table's file refuses where its old column had a `CHECK`: the table, the field
    /// and the text that did not fit. A JSON file has no constraints to fail on, so each table's
    /// module keeps the ones its migration wrote.
    #[error("{table}.{field} refuses {value}")]
    BadRow {
        table: &'static str,
        field: &'static str,
        value: String,
    },
    /// There is no database file to copy: a database in memory has none.
    #[error("a database in memory has no file to copy")]
    NoDatabaseFile,
    /// Portable mode could not move the data: the folder, the target or the copy's own check. The
    /// detail is what failed, never the database's content.
    #[error("cannot copy the data to {}: {detail}", path.display())]
    Copy { path: PathBuf, detail: String },
    /// The vault's row is missing where a vault was expected.
    #[error("no vault exists in this database")]
    NoVault,
    /// A secret write under a key whose salt is no longer the vault's: another process changed
    /// the master password (or removed and re-created the vault) since this one unlocked.
    #[error("the vault's master password was changed since this key was derived")]
    VaultChanged,
}

impl DbError {
    /// Whether a write failed on a unique constraint: a name another row has, which the JSON
    /// store reports as [`DbError::NameTaken`] and SQLite as a constraint violation.
    #[must_use]
    pub fn is_unique_violation(&self) -> bool {
        match self {
            Self::NameTaken { .. } => true,
            Self::Sqlx(sqlx::Error::Database(error)) => error.is_unique_violation(),
            _ => false,
        }
    }
}
