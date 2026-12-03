//! The one-time move of a table from the SQLite database to its JSON file.
//!
//! The tables cross over one at a time, each keeping the same calls so nothing above `rc-db` has
//! to change with it. A folder that was last written by a build whose data was all in
//! `ecommander.db` still has its rows there: the first read by this build copies them out into
//! the table's file and never touches the database's copy again. A folder that already has the
//! file is left alone, so an edit by hand survives a start, and the old row stays as it was for
//! anyone who goes back to an older build.
//!
//! The split is settled (the owner's decision of 2026-12-03, in `AGENTS.md`): the tables a person
//! makes and edits are files, and the relational, secret-bearing and bulk-written ones -
//! connections with their credentials, the queues, the logs - stay in the database. This module is
//! therefore not a way out of SQLite; it is the list of what crossed over.
//!
//! [`is_file_backed`] tells the rest of the crate which tables to read from a file and which from
//! the database - the retention sweep deletes from one or the other, and gets it wrong nowhere.

use sqlx::{AssertSqlSafe, SqliteConnection};

use crate::{
    JsonStore, Result, button_bars, column_sets, dir_frequent, hotlist, known_hosts,
    revoked_host_keys, start_menu, tabs, themes, tls_certificates, user_commands, workspaces,
};

/// Finishes the move of each table that crossed over: its rows go to its file first, then the
/// table it came from is dropped. The order is the whole point - after the drop there is nothing
/// left to copy - so the two halves are one call, made once per open.
///
/// A table that already has a file keeps it: an edit by hand is the person's, not the database's
/// ([`JsonStore::adopt`]).
pub(crate) async fn cross_over(writer: &mut SqliteConnection, store: &JsonStore) -> Result<()> {
    let present = moved_tables_in_database(writer).await?;
    for table in Tables::ALL {
        // A table the database no longer has was moved by an earlier open: its file is the
        // person's, and asking the database for it would only fail.
        if table
            .names()
            .iter()
            .any(|name| present.iter().any(|held| held == name))
        {
            table.adopt(writer, store).await?;
        }
    }
    drop_tables(writer, store, &present).await
}

/// The names of the moved tables that this database still holds.
async fn moved_tables_in_database(writer: &mut SqliteConnection) -> Result<Vec<String>> {
    Ok(sqlx::query_scalar(
        "SELECT name FROM sqlite_master WHERE type = 'table' AND name IN \
         ('themes', 'button_bars', 'column_sets', 'workspaces', 'tabs', 'dir_history', \
          'dir_frequent', 'hotlist', 'known_hosts', 'revoked_host_keys', 'tls_certificates', \
          'user_commands', 'start_menu_items') ORDER BY name",
    )
    .fetch_all(&mut *writer)
    .await?)
}

/// The tables that are files now, dropped one per statement. Each name is a literal, and a child
/// comes before the table it names: `dir_history.tab_id` pointed at `tabs`, and `hotlist` and
/// `start_menu_items` point at themselves, which SQLite only lets go with the rows.
const DROPS: &[&str] = &[
    "DROP TABLE IF EXISTS dir_history",
    "DROP TABLE IF EXISTS tabs",
    "DROP TABLE IF EXISTS themes",
    "DROP TABLE IF EXISTS button_bars",
    "DROP TABLE IF EXISTS column_sets",
    "DROP TABLE IF EXISTS workspaces",
    "DROP TABLE IF EXISTS dir_frequent",
    "DROP TABLE IF EXISTS hotlist",
    "DROP TABLE IF EXISTS known_hosts",
    "DROP TABLE IF EXISTS revoked_host_keys",
    "DROP TABLE IF EXISTS tls_certificates",
    "DROP TABLE IF EXISTS user_commands",
    "DROP TABLE IF EXISTS start_menu_items",
];

/// Drops the tables that crossed over, once: a folder where nothing is left asks no write at all.
///
/// This is not a migration on purpose. The migrations still make these tables, because a folder an
/// older build wrote has them and their rows, and because a first start is seeded through one (the
/// bar "Default" of 0033): the rows have to exist while `adopt` reads them. A migration that
/// dropped them would run before that read and lose an upgrading person's data.
///
/// What it costs is written down in `docs/PROJECT_STATE.md`: from the open that drops them on, an
/// older build can no longer read the folder.
async fn drop_tables(
    writer: &mut SqliteConnection,
    store: &JsonStore,
    present: &[String],
) -> Result<()> {
    if present.is_empty() {
        return Ok(());
    }
    for statement in DROPS {
        // Each statement is a literal of this module, never text a person or a file wrote.
        sqlx::query(AssertSqlSafe(*statement))
            .execute(&mut *writer)
            .await?;
    }
    tracing::info!(
        tables = present.len() as u64,
        folder = ?store.dir(),
        "the tables that moved to their JSON files are dropped from the database"
    );
    Ok(())
}

/// The tables that crossed over, still in the database: only a test asks, to check that a folder
/// was emptied and what it held is in the files.
#[cfg(test)]
pub(crate) async fn any_left(writer: &mut SqliteConnection) -> Result<bool> {
    Ok(!moved_tables_in_database(writer).await?.is_empty())
}

/// Every table that lives in a JSON file now, by name. Only the retention test asks: it holds the
/// two lists against the tables the program actually keeps, and a table that crossed over is
/// bounded from its file rather than from the database.
#[cfg(test)]
pub(crate) fn file_backed() -> Vec<&'static str> {
    Tables::ALL
        .iter()
        .flat_map(|group| group.names())
        .copied()
        .collect()
}

/// Whether `table` is kept in a JSON file now, named after the table itself. A migrated group can
/// cover more than one table - the tabs and their folder history are two files written together -
/// so each name is listed, not derived.
pub(crate) fn is_file_backed(table: &str) -> bool {
    Tables::ALL
        .iter()
        .any(|group| group.names().contains(&table))
}

/// The tables that live in a JSON file now - the whole of the split, so a table cannot be read
/// from the wrong side. Adding one means its own `adopt`, its names here, and the row shape its
/// module reads.
pub(crate) enum Tables {
    Themes,
    ButtonBars,
    ColumnSets,
    Workspaces,
    /// The panels' tabs and their folder history: one save writes both whole, so one move reads
    /// both, and the history's rows keep the tab ids they name themselves by.
    Tabs,
    /// The most visited folders.
    FrequentDirs,
    /// The directory hotlist (Ctrl+D).
    Hotlist,
    /// The SSH host keys a person trusted.
    KnownHosts,
    /// The SSH host keys marked `@revoked`.
    RevokedHostKeys,
    /// The FTPS certificates a person trusted.
    TlsCertificates,
    /// Own commands and the Start menu: two files, two groups, since their rows are unrelated.
    UserCommands,
    StartMenu,
}

impl Tables {
    /// Every table that crossed over.
    const ALL: [Self; 12] = [
        Self::Themes,
        Self::ButtonBars,
        Self::ColumnSets,
        Self::Workspaces,
        Self::Tabs,
        Self::FrequentDirs,
        Self::Hotlist,
        Self::KnownHosts,
        Self::RevokedHostKeys,
        Self::TlsCertificates,
        Self::UserCommands,
        Self::StartMenu,
    ];

    /// The table names this group keeps in files.
    fn names(&self) -> &'static [&'static str] {
        match self {
            Self::Themes => &["themes"],
            Self::ButtonBars => &["button_bars"],
            Self::ColumnSets => &["column_sets"],
            Self::Workspaces => &["workspaces"],
            Self::Tabs => &["tabs", "dir_history"],
            Self::FrequentDirs => &["dir_frequent"],
            Self::Hotlist => &["hotlist"],
            Self::KnownHosts => &["known_hosts"],
            Self::RevokedHostKeys => &["revoked_host_keys"],
            Self::TlsCertificates => &["tls_certificates"],
            Self::UserCommands => &["user_commands"],
            Self::StartMenu => &["start_menu_items"],
        }
    }

    async fn adopt(&self, writer: &mut SqliteConnection, store: &JsonStore) -> Result<()> {
        match self {
            Self::Themes => themes::adopt(writer, store).await,
            Self::ButtonBars => button_bars::adopt(writer, store).await,
            Self::ColumnSets => column_sets::adopt(writer, store).await,
            Self::Workspaces => workspaces::adopt(writer, store).await,
            Self::Tabs => tabs::adopt(writer, store).await,
            Self::FrequentDirs => dir_frequent::adopt(writer, store).await,
            Self::Hotlist => hotlist::adopt(writer, store).await,
            Self::KnownHosts => known_hosts::adopt(writer, store).await,
            Self::RevokedHostKeys => revoked_host_keys::adopt(writer, store).await,
            Self::TlsCertificates => tls_certificates::adopt(writer, store).await,
            Self::UserCommands => user_commands::adopt(writer, store).await,
            Self::StartMenu => start_menu::adopt(writer, store).await,
        }
    }
}

#[cfg(test)]
#[path = "migrate_tests.rs"]
mod tests;
