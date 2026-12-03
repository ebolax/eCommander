//! The copy of a person's data that portable mode asks for (RC-100-95).
//!
//! Switching a copy of the program to portable mode moves its data beside the program: the
//! database, `ecommander.json` and every table file the data folder holds. That is a data move,
//! not a backup - and the backup and restore feature was removed (the owner's decision of
//! 2026-12-03), so this module is the only thing left that copies the database from one name to
//! another.
//!
//! The database goes through `VACUUM INTO`, which is the one way to read a consistent database
//! out of a running program: it takes a single snapshot of a file that is in WAL mode, with
//! uncommitted write-ahead log rows still to be folded in. It cannot read the open writer
//! connection, so it reads through the reader pool, which is what the program's own reads use.

use std::path::{Path, PathBuf};

use sqlx::Connection as _;

use crate::{Db, DbError, Result, SETTINGS_FILE, private_file::PartFile, settings_path_for};

/// What [`Db::copy_data_to`] moved.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct DataCopy {
    /// The database file that was written.
    pub database: PathBuf,
    /// How many files were copied, the database among them.
    pub files: usize,
    /// The bytes of the copied database.
    pub size: u64,
}

impl Db {
    /// Copies this database, its settings and its table files into `dir`, which is created with
    /// the owner-only modes of a data folder. Nothing there is overwritten: a folder that already
    /// holds an `ecommander.db` is refused, since a half-copied portable folder is worse than a
    /// refused switch.
    ///
    /// # Errors
    ///
    /// [`DbError::NoDatabaseFile`] for a database in memory, [`DbError::Copy`] for a folder that
    /// cannot be written, a target that exists, a copy that fails or does not pass SQLite's
    /// integrity check. A copy that fails leaves nothing at its target name.
    pub async fn copy_data_to(&self, dir: &Path) -> Result<DataCopy> {
        if self.path().is_none() {
            return Err(DbError::NoDatabaseFile);
        }
        crate::private_dir::create_private_dir(dir, None, crate::private_dir::Modes::Enforced)
            .await
            .map_err(|source| DbError::Copy {
                path: dir.to_path_buf(),
                detail: source.to_string(),
            })?;
        let database = dir.join(crate::DB_FILE);
        let files = self.copy_database(&database).await?;
        let settings = self.copy_settings(&database)?;
        let tables = self.copy_table_files(dir)?;
        let size = std::fs::metadata(&database)
            .map(|meta| meta.len())
            .unwrap_or(0);
        Ok(DataCopy {
            database,
            files: files + settings + tables,
            size,
        })
    }

    /// `VACUUM INTO` a temporary name in the target folder, checked, flushed and named: the
    /// database's whole content under one snapshot.
    async fn copy_database(&self, target: &Path) -> Result<usize> {
        if std::fs::symlink_metadata(target).is_ok() {
            return Err(DbError::Copy {
                path: target.to_path_buf(),
                detail: "a database exists there already; it is never overwritten".to_owned(),
            });
        }
        let part = PartFile::create(target).map_err(|error| DbError::Copy {
            path: target.to_path_buf(),
            detail: error.to_string(),
        })?;
        let into = part.path.to_str().ok_or_else(|| DbError::Copy {
            path: target.to_path_buf(),
            detail: "the path is not valid Unicode".to_owned(),
        })?;
        let mut reader = self.readers().acquire().await?;
        let copied = sqlx::query("VACUUM INTO ?")
            .bind(into)
            .persistent(false)
            .execute(&mut *reader)
            .await;
        std::mem::drop(reader);
        copied.map_err(|error| DbError::Copy {
            path: target.to_path_buf(),
            detail: error.to_string(),
        })?;
        crate::private_file::flush(&part.path)
            .await
            .map_err(|error| DbError::Copy {
                path: target.to_path_buf(),
                detail: error.to_string(),
            })?;
        self.check_copy(&part.path, target).await?;
        crate::private_file::publish(&part.path, target, false).map_err(|error| DbError::Copy {
            path: target.to_path_buf(),
            detail: error.to_string(),
        })?;
        Ok(1)
    }

    /// Reads the finished copy back with SQLite, so a copy that would not open at the other end
    /// is refused here rather than after the switch; the file is then removed with the temporary
    /// name it still carries.
    async fn check_copy(&self, file: &Path, target: &Path) -> Result<()> {
        let failed = |detail: String| DbError::Copy {
            path: target.to_path_buf(),
            detail,
        };
        let options = sqlx::sqlite::SqliteConnectOptions::new()
            .filename(file)
            .read_only(true);
        let mut connection = sqlx::SqliteConnection::connect_with(&options)
            .await
            .map_err(|error| failed(error.to_string()))?;
        let checked: String = sqlx::query_scalar("PRAGMA integrity_check")
            .fetch_one(&mut connection)
            .await
            .map_err(|error| failed(error.to_string()))?;
        let _ = connection.close().await;
        if checked == "ok" {
            return Ok(());
        }
        Err(failed(format!(
            "the copy failed SQLite's integrity check: {checked}"
        )))
    }

    /// The settings' text as it stands now, written beside the copy under the name the settings
    /// store looks for there.
    fn copy_settings(&self, database: &Path) -> Result<usize> {
        let text = self.settings().snapshot();
        if text.is_empty() {
            return Ok(0);
        }
        let path = settings_path_for(database);
        crate::write_private_file(&path, &text, false).map_err(|error| DbError::Copy {
            path,
            detail: error.to_string(),
        })?;
        Ok(1)
    }

    /// Every table file of the source folder (`themes.json`, `workspaces.json`, ...), copied as
    /// bytes. The settings' file is not among them: it is written from memory above, so the copy
    /// carries what this run holds rather than what was last flushed.
    fn copy_table_files(&self, dir: &Path) -> Result<usize> {
        let Some(source) = self.json_store().dir() else {
            return Ok(0);
        };
        let Ok(entries) = std::fs::read_dir(source) else {
            return Ok(0);
        };
        let mut copied = 0;
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name == SETTINGS_FILE || !name.ends_with(".json") {
                continue;
            }
            let Ok(text) = std::fs::read(entry.path()) else {
                continue;
            };
            let target = dir.join(&name);
            crate::write_private_file(&target, &text, false).map_err(|error| DbError::Copy {
                path: target,
                detail: error.to_string(),
            })?;
            copied += 1;
        }
        Ok(copied)
    }
}
