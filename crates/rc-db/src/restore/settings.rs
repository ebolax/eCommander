//! The settings part of a staged restore (RC-080-68).
//!
//! A backup made by this build carries its settings beside its database file, under the same
//! stem and as `.json` ([`super::super::settings_backup_for`]). Restoring such a backup brings
//! the settings back with it: [`stage`] copies the file to a name of its own and stores its
//! BLAKE3 digest inside the current database, and [`apply_staged`] - run before the database is
//! opened at the next start - installs it once it answers to that digest.
//!
//! The digest lives in a database row for the same reason as the database's own: a program that
//! can write files beside the database cannot write a row into it, so it cannot forge the
//! settings a restore installs.

use std::{io, path::Path, path::PathBuf};

use sqlx::{Connection, SqliteConnection, sqlite::SqliteConnectOptions};

use crate::{Db, read_row, settings_path_for, write_private_file};

/// The digest of the settings a staged restore carries, kept inside the database.
pub const DIGEST_KEY: &str = "db.restore_settings_digest";

/// The name the settings of a staged restore wait under: the settings' file with `.restore`.
#[must_use]
pub fn staged_path(database: &Path) -> PathBuf {
    let path = settings_path_for(database);
    let name = format!("{}.restore", file_name_of(&path));
    path.with_file_name(name)
}

/// The last part of a path, as an owned string; empty when it has none.
fn file_name_of(path: &Path) -> String {
    path.file_name()
        .map_or_else(String::new, |name| name.to_string_lossy().into_owned())
}

/// Stages the settings that belong to the backup at `source`, for the database at `database`.
///
/// A backup made before settings lived in a file has none beside it: nothing is staged then, and
/// a staging left by an earlier run of another file is dropped, since it matches nothing now.
///
/// # Errors
///
/// [`super::BackupError::Target`] when the file cannot be read or written.
pub(super) async fn stage(
    db: &Db,
    source: &Path,
    database: &Path,
) -> Result<(), super::BackupError> {
    use super::BackupError;
    let staged = staged_path(database);
    let beside = super::settings_backup_for(source);
    if !beside.is_file() {
        if staged.exists() {
            let _ = std::fs::remove_file(&staged);
            let _ = db.forget_internal_row(DIGEST_KEY).await;
        }
        return Ok(());
    }
    let bytes = std::fs::read(&beside).map_err(|source| BackupError::Target {
        path: beside.clone(),
        source,
    })?;
    let digest = blake3::hash(&bytes);
    write_private_file(&staged, &bytes, true).map_err(|error| BackupError::Target {
        path: staged.clone(),
        source: io::Error::other(error.to_string()),
    })?;
    // The row comes last: settings that wait unguarded would be installed by a later run of a
    // file that was never checked.
    db.set_internal_row(DIGEST_KEY, digest.to_hex().as_str())
        .await
        .map_err(|error| BackupError::Target {
            path: staged,
            source: io::Error::other(error.to_string()),
        })
}

/// The staged settings' digest as it waits inside the database; `None` when there is none.
///
/// Read before the database is swapped: the row lives in the database the restore replaces.
pub(super) async fn stored_digest(database: &Path) -> Option<String> {
    let options = SqliteConnectOptions::new().filename(database);
    let mut connection = SqliteConnection::connect_with(&options).await.ok()?;
    let stored = read_row(&mut connection, DIGEST_KEY).await.ok()?;
    // A failed close loses nothing: the connection only read.
    let _ = connection.close().await;
    serde_json::from_str(&stored?).ok()
}

/// Installs the staged settings over the settings' file once they answer to `expected`, the
/// digest read before the database went. Nothing happens when no settings were staged: a backup
/// taken before settings lived in a file restores the database alone.
///
/// A file that does not match its digest is removed, never installed: the settings that are
/// there stay.
pub(super) async fn apply_staged(database: &Path, expected: Option<String>) -> std::io::Result<()> {
    let staged = staged_path(database);
    match std::fs::symlink_metadata(&staged) {
        Ok(meta) if meta.file_type().is_file() => {}
        _ => return Ok(()),
    }
    let bytes = std::fs::read(&staged)?;
    let keep = expected.is_some_and(|want| {
        let found = blake3::hash(&bytes);
        // Compared as the hex strings the database holds, in the spirit of the database's digest.
        found.to_hex().to_string() == want
    });
    if !keep {
        tracing::error!(
            staged = %staged.display(),
            "a staged settings file matches no digest; it is dropped and the settings stay"
        );
        let _ = std::fs::remove_file(&staged);
        return Ok(());
    }
    // The digest's row went with the database it guarded: nothing to clear after the swap.
    std::fs::rename(&staged, settings_path_for(database))
}
