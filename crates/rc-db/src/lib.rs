//! eCommander's SQLite database (`ecommander.db`): the migrations, the settings, the connection
//! tree and each connection's SSH session settings (`session_prefs.rs`), the SSH host keys a
//! person trusted (`known_hosts`) and those a `known_hosts` file revoked
//! (`revoked_host_keys.rs`), the error log, the multi-rename undo log (`rename_log`), the
//! vault's metadata and its encrypted columns (`secrets.rs`), the login scripts
//! (`login_scripts.rs`), the panels' folder tabs with their history (`tabs.rs`), the directory
//! hotlist (`hotlist.rs`), the FTPS certificates a person trusted (`tls_certificates.rs`), the
//! transfer jobs that have not ended, to resume after a restart (`transfer_jobs.rs`), the
//! transfer lists a person saved (`saved_queues.rs`), the own colour themes (`themes.rs`), the
//! workspaces (`workspaces.rs`), the column sets of the file list (`column_sets.rs`), the own
//! commands with the Start menu (`user_commands.rs`, `start_menu.rs`) and the button bars
//! (`button_bars.rs`).
//!
//! Writes are serialized: one dedicated connection behind a mutex does every write, and a small
//! pool serves reads. SQLite allows one writer at a time anyway; taking turns in the process
//! instead of in the file means a write waits on the mutex rather than failing with
//! `SQLITE_BUSY`, and a multi-statement write later holds the lock for its whole transaction.
//! `busy_timeout` still covers a second process on the same file (the GUI and a headless
//! `rcommander mcp`). In WAL mode readers never wait for the writer.
//!
//! Queries are runtime queries (`sqlx::query`), never the `query!` macros. Migrations live in
//! `migrations/` and never change once applied: `migrations.sha384` pins every file, and
//! `tests/migration_checksums.rs` fails when one changes or arrives without a pin
//! (`scripts/migration-pin.sh`).
//!
//! Two stores, decided per table (the owner's decision of 2026-12-03, in `AGENTS.md`): the tables
//! a person makes and edits, and the ones the program rewrites while it runs, are JSON files
//! beside the database ([`JsonStore`], one file each; `json_store/file.rs` is the format);
//! everything relational, secret-bearing or written in bulk - the connections with their
//! credentials, the queues, the logs - stays here in SQLite. `migrate::Tables` is that list and
//! `migrate::is_file_backed` asks it, so no reader guesses which side a table is on.
//!
//! The file holds durable state only (RC-010-11). A table that grows with use is listed in
//! [`RETAINED_TABLES`] and kept within a row and an age limit by [`Db::prune`]; every other
//! table is in [`DURABLE_TABLES`] with its reason. The file is opened with
//! `auto_vacuum = INCREMENTAL`, so what the sweep deletes goes back to the file system. Both
//! lists still name the tables that crossed over, because the migrations still create them for an
//! older folder to read back from; `retention_tests` holds the lists against the migrations.
//!
//! Every connection runs with `secure_delete`: what a write replaces or deletes is overwritten
//! with zeros in the file, not only unlinked - above all the ciphertexts, salt and verifier a
//! change of the master password replaces (RC-080-11), which with the old password would still
//! open.
//!
//! The backup and restore feature was removed (the owner's decision of 2026-12-03), so the only
//! copy this crate makes is [`Db::copy_data_to`]: portable mode moving a person's data beside the
//! program. What a file is written with - a temporary name beside the target, owner-only, flushed
//! before it takes its name - is [`write_private_file`], which the settings store, a table's file
//! and an export use too.

mod button_bars;
mod column_sets;
pub mod connections;
mod copy;
mod database_file;
mod diagnostics;
mod dir_frequent;
mod error;
mod error_log;
mod hotlist;
mod json_store;
mod known_hosts;
mod location;
pub mod login_scripts;
mod migrate;
mod private_dir;
mod private_file;
mod recover;
pub mod redact;
mod rename_log;
mod retention;
mod revoked_host_keys;
mod saved_queues;
mod secrets;
mod session_prefs;
mod settings;
mod start_menu;
mod tabs;
mod themes;
mod timestamp;
mod tls_certificates;
mod transfer_jobs;
mod user_commands;
mod vault;
mod workspaces;

use std::{
    path::Path,
    path::PathBuf,
    str::FromStr,
    sync::{Arc, Mutex as SyncMutex},
    time::Duration,
};

use sqlx::{
    Connection, SqliteConnection, SqlitePool,
    migrate::Migrator,
    sqlite::{
        SqliteAutoVacuum, SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions,
        SqliteSynchronous,
    },
};
use tokio::sync::{Mutex, MutexGuard};

use private_dir::Modes;

pub use button_bars::{
    ButtonBarStoreError, DEFAULT_BUTTON_BAR_ROWS, MAX_BUTTON_BAR_NAME, MAX_BUTTON_BAR_SPEC,
    MAX_BUTTON_BARS, StoredButtonBar,
};
pub use column_sets::StoredColumnSet;
pub use copy::DataCopy;
pub use database_file::looks_like_rcommander_database;
pub use diagnostics::{SWEEP_INTERVAL, install_diagnostics, install_diagnostics_with};
pub use dir_frequent::{FREQUENT_HALF_LIFE_SECS, FrequentDir, decayed as frequent_decayed};
pub use error::{DbError, Result};
pub use error_log::{ERROR_LOG_MAX_PAGE, ERROR_LOG_PAGE, ErrorLogEntry, ErrorLogQuery, LogLevel};
pub use hotlist::{
    HOTLIST_MAX_DEPTH, HOTLIST_MAX_NAME, HotlistError, HotlistItem, HotlistPatch, NewHotlistItem,
};
pub use json_store::JsonStore;
pub use known_hosts::{HASHED_PREFIX, KnownHost, KnownHostSource, KnownHostsImport, NewKnownHost};
pub use location::{DataLocation, LocationCell, data_dir, is_portable, location, set_location};
pub use private_file::{PrivateFileError, write_private_file};
pub use rename_log::{LoggedStep, RenameRun};
pub use retention::{
    CheckedLimits, DURABLE_TABLES, PRUNE_BATCH, PruneReport, RETAINED_TABLES, RetainedTable,
    RetentionError, RetentionLimits, RetentionSettings, RetentionStatus, retained_table,
};
pub use revoked_host_keys::{NewRevokedHostKey, RevokedHostKey};
pub use saved_queues::SavedQueue;
pub use secrets::{
    CREDENTIALS_TABLE, CertificateValidity, KeyCertificate, SECRETS_ROW_ID, SECRETS_TABLE,
    SecretFlags, SecretKind, SecretOwner, StoredKey,
};
pub use session_prefs::StoredSessionPrefs;
pub use settings::{SETTINGS_FILE, SharedStore, Store, settings_path_for};
pub use start_menu::{
    MAX_START_MENU_ITEMS, START_MENU_MAX_DEPTH, StartMenuRecord, StoredStartMenuItem,
};
pub use tabs::{StoredTab, StoredVisit};
pub use themes::StoredTheme;
pub use tls_certificates::{NewTrustedCertificate, TrustedCertificate};
pub use transfer_jobs::StoredTransfer;
pub use user_commands::{
    CommandFields, MAX_USER_COMMAND_FIELD, MAX_USER_COMMANDS, StoredUserCommand, UserCommandRecord,
    UserCommandStoreError,
};
pub use vault::{RekeyError, SECRET_COLUMNS, SecretColumn, VaultMeta, VaultRemoval};
pub use workspaces::{StoredWorkspace, WorkspacePatch};

/// The database file name inside the data directory.
pub const DB_FILE: &str = "ecommander.db";

/// How long a statement waits for another process's lock before it fails.
const BUSY_TIMEOUT: Duration = Duration::from_secs(5);

/// Connections that serve reads.
const READERS: u32 = 4;

/// `PRAGMA auto_vacuum` of a file that gives freed pages back on `incremental_vacuum`.
const AUTO_VACUUM_INCREMENTAL: i64 = 2;

/// The migrations this build carries, compiled in from `migrations/`.
static MIGRATOR: Migrator = sqlx::migrate!();

/// The database: a reader pool and the one writer connection. Cheap to clone; clones share both.
#[derive(Clone)]
pub struct Db {
    readers: SqlitePool,
    writer: Arc<Mutex<SqliteConnection>>,
    /// The file; `None` in memory.
    path: Option<Arc<Path>>,
    /// The settings, in `ecommander.json` beside the database file: one store, shared by every
    /// clone.
    settings: SharedStore,
    /// The tables that change while the program runs, one JSON file each, in the folder beside
    /// the database file: one store, shared by every clone (RC-100-25).
    json_store: Arc<JsonStore>,
    /// The salt of the vault key this process holds, while it holds one: every write of a
    /// secret column checks it against `vault_meta` in its transaction (`vault.rs`).
    vault_key: Arc<SyncMutex<Option<Vec<u8>>>>,
}

impl Db {
    /// Opens (or creates) the database file at `path`, creating its directory - owner-only on
    /// Unix, and the platform's data folder made so when it is there already (RC-080-42) - and
    /// applies every pending migration. On Unix the file and SQLite's files beside it are
    /// owner-only too (`0600`, RC-080-68). In a portable copy's folder the modes are only tried:
    /// a file system without them is a warning in the error log, not a failure (RC-100-95).
    ///
    /// # Errors
    ///
    /// The directory cannot be created, the file cannot be made owner-only or opened, or a
    /// migration fails.
    pub async fn open(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref();
        let location = location().ok();
        let data_dir = location.as_ref().map(DataLocation::dir);
        // A portable copy's folder may be on a stick whose file system keeps no Unix modes
        // (RC-100-95): there they are tried, and a failure is a warning in the error log.
        let modes = match &location {
            Some(DataLocation::Portable(dir)) if path.parent() == Some(dir.as_path()) => {
                Modes::BestEffort
            }
            _ => Modes::Enforced,
        };
        let mut kept = true;
        if let Some(parent) = path
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
        {
            kept = private_dir::create_private_dir(parent, data_dir, modes)
                .await
                .map_err(|source| DbError::CreateDir {
                    path: parent.to_path_buf(),
                    source,
                })?;
        }
        kept &= private_dir::secure_database_files(path, modes)
            .await
            .map_err(|source| DbError::Permissions {
                path: path.to_path_buf(),
                source,
            })?;
        let options = SqliteConnectOptions::new()
            .filename(path)
            .create_if_missing(true)
            .journal_mode(SqliteJournalMode::Wal)
            .synchronous(SqliteSynchronous::Normal);
        let db = Self::connect(options, Some(path.into()), true).await?;
        if !kept {
            db.warn_modes_not_kept().await;
        }
        Ok(db)
    }

    /// A private database in memory, migrated like a file: for tests and a headless run that
    /// must not touch the user's data.
    ///
    /// # Errors
    ///
    /// A migration fails.
    pub async fn open_in_memory() -> Result<Self> {
        // Every `:memory:` parse names a new shared-cache database, so the writer and the
        // readers see the same one; it lives as long as the writer connection.
        Self::connect(
            SqliteConnectOptions::from_str("sqlite::memory:")?,
            None,
            true,
        )
        .await
    }

    /// A folder as an older build left it: the migrations applied, the moved tables still in the
    /// database and their rows not copied out yet. Only a test makes one - every real open moves
    /// them out and drops the tables ([`migrate::cross_over`]) - so an adoption test can seed a
    /// table the way the build before the move wrote it.
    ///
    /// # Errors
    ///
    /// As [`Db::open`].
    #[cfg(test)]
    pub(crate) async fn open_an_older_folder(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref();
        let options = SqliteConnectOptions::new()
            .filename(path)
            .create_if_missing(true)
            .journal_mode(SqliteJournalMode::Wal)
            .synchronous(SqliteSynchronous::Normal);
        Self::connect(options, Some(path.to_path_buf().into()), false).await
    }

    /// `ecommander.db` in the process's data folder ([`location`]): the platform's (on Windows
    /// `%APPDATA%\degoya\rCommander\data`), or a portable copy's `data/` (RC-100-95).
    ///
    /// # Errors
    ///
    /// [`DbError::NoDataDir`] when the platform reports no home directory.
    pub fn default_path() -> Result<PathBuf> {
        location().map(|location| location.database())
    }

    /// The database file; `None` for a database in memory.
    #[must_use]
    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    async fn connect(
        options: SqliteConnectOptions,
        path: Option<Arc<Path>>,
        move_out: bool,
    ) -> Result<Self> {
        // `auto_vacuum` decides the layout of a new file; on an existing one it only names the
        // mode the next `VACUUM` switches to.
        let options = options
            .foreign_keys(true)
            .busy_timeout(BUSY_TIMEOUT)
            .auto_vacuum(SqliteAutoVacuum::Incremental)
            .pragma("secure_delete", "ON");
        let mut writer = SqliteConnection::connect_with(&options).await?;
        switch_to_incremental_vacuum(&mut writer).await;
        MIGRATOR.run(&mut writer).await?;
        let readers = SqlitePoolOptions::new()
            .max_connections(READERS)
            .min_connections(1)
            .connect_with(options)
            .await?;
        // The settings' file stands beside the database; a database in memory keeps them in
        // memory. One opened for the first time by this build still has them in the table of its
        // database: those rows move to the file once.
        let settings = Arc::new(Store::load(
            path.as_ref().map(|file| settings_path_for(file)),
        ));
        if !settings.has_file() {
            let moved: bool = sqlx::query_scalar("SELECT COUNT(*) FROM settings WHERE key = ?")
                .bind(settings::MIGRATED_KEY)
                .fetch_one(&mut writer)
                .await
                .unwrap_or(0)
                > 0;
            let rows: Vec<(String, String)> = sqlx::query_as("SELECT key, value FROM settings")
                .fetch_all(&mut writer)
                .await?;
            if settings.adopt(rows, moved)? {
                tracing::info!("the settings moved from the database to {}", SETTINGS_FILE);
                let _ = settings::write_row(&mut writer, settings::MIGRATED_KEY, "true").await;
            }
        }
        // The tables move to their files one at a time: `migrate` copies a table's rows out of
        // the database the first time this build reads it, and a database in memory keeps them
        // in memory and writes nothing.
        let json_store = Arc::new(
            match path
                .as_ref()
                .and_then(|p| p.parent())
                .filter(|p| !p.as_os_str().is_empty())
            {
                Some(dir) => JsonStore::new(dir)?,
                None => JsonStore::memory(),
            },
        );
        if move_out {
            migrate::cross_over(&mut writer, &json_store).await?;
            button_bars::refresh_default(&json_store)?;
        }
        Ok(Self {
            readers,
            writer: Arc::new(Mutex::new(writer)),
            path,
            settings,
            json_store,
            vault_key: Arc::new(SyncMutex::new(None)),
        })
    }

    /// The pool for reads. Never write through it: writes go through [`Db::writer`].
    pub(crate) fn readers(&self) -> &SqlitePool {
        &self.readers
    }

    /// The store of the tables that live in JSON files beside the database.
    #[must_use]
    pub fn json_store(&self) -> &Arc<JsonStore> {
        &self.json_store
    }

    /// The writer connection, held exclusively until the guard drops. A multi-statement write
    /// begins its transaction on it (`BEGIN IMMEDIATE`) and commits before letting go.
    pub(crate) async fn writer(&self) -> MutexGuard<'_, SqliteConnection> {
        self.writer.lock().await
    }

    /// Closes the readers and, when this is the last clone, the writer; WAL is checkpointed
    /// on that last close.
    pub async fn close(self) {
        self.readers.close().await;
        if let Ok(writer) = Arc::try_unwrap(self.writer) {
            let _ = writer.into_inner().close().await;
        }
    }
}

/// Switches a file created without `auto_vacuum` to the incremental mode, once: `VACUUM` rewrites
/// it in the mode the connection asked for. Whether it did. A failure is reported and the file
/// opens as it is - it only keeps its freed pages, as before.
async fn switch_to_incremental_vacuum(writer: &mut SqliteConnection) -> bool {
    let mode: i64 = match sqlx::query_scalar("PRAGMA auto_vacuum")
        .fetch_one(&mut *writer)
        .await
    {
        Ok(mode) => mode,
        Err(error) => {
            tracing::warn!(%error, "the database's auto_vacuum mode cannot be read");
            return false;
        }
    };
    if mode == AUTO_VACUUM_INCREMENTAL {
        return false;
    }
    match sqlx::query("VACUUM").execute(&mut *writer).await {
        Ok(_) => true,
        Err(error) => {
            tracing::warn!(%error, "the database cannot be switched to incremental vacuum");
            false
        }
    }
}

#[cfg(test)]
#[path = "lib_tests.rs"]
mod tests;
