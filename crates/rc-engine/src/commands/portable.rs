//! `app.make_portable` (RC-100-95): this copy keeps its data beside the program from the next
//! start on. The folder and the installation are checked first (`rc_update::portable_mode`);
//! then a checked copy of the database, its settings and its table files goes to
//! `<program>/data/` (`rc_db::Db::copy_data_to`), the installed plugins follow into `data/plugins/`, and the marker
//! `rcommander.portable` is written last - a copy stopped before it changes nothing at the next
//! start. A database already in `data/` is never overwritten. `GuiOnly`: it carries the vault's
//! ciphertext and the connections in plain text onto what may be a stranger's drive.

use std::{io, path::Path};

use crate::installation::{kind as install_kind, portable as portable_mode};
use rc_db::{DataCopy, Db};

use crate::{Engine, EngineError, Outcome, recover::LogPanic as _};

impl Engine {
    /// `app.make_portable`: what moved into `data` beside the program: the database, its settings
    /// and its table files.
    pub(crate) async fn make_portable(&self) -> Result<Outcome, EngineError> {
        if rc_db::is_portable() {
            return Err(refused(
                "update.portable_already",
                "this copy keeps its data beside the program already",
            ));
        }
        let not_found = |detail: String| refused("update.portable_not_writable", detail);
        let executable = std::env::current_exe().map_err(|error| not_found(error.to_string()))?;
        let installation = tokio::task::spawn_blocking(move || install_kind::detect(&executable))
            .await
            .log_panic("engine.make_portable")
            .map_err(|error| not_found(error.to_string()))?;
        let data = portable_mode::check(&installation)
            .map_err(|code| refused(code, "this copy cannot keep its data beside the program"))?;
        let report = make_portable_at(self.db()?, &installation.install_dir, &data).await?;
        Ok(Outcome::DataCopied(report))
    }
}

/// The copy into `data` and the marker beside the program in `program`. What it wrote goes again
/// when a step fails, and the marker is the last step.
pub(crate) async fn make_portable_at(
    db: &Db,
    program: &Path,
    data: &Path,
) -> Result<DataCopy, EngineError> {
    let database = data.join(rc_db::DB_FILE);
    if tokio::fs::symlink_metadata(&database).await.is_ok() {
        return Err(refused(
            "update.portable_database_exists",
            format!(
                "{} exists already; it is never overwritten",
                database.display()
            ),
        ));
    }
    let made_data = tokio::fs::symlink_metadata(data).await.is_err();
    let written = write_portable(db, program, data).await;
    if written.is_err() && made_data {
        // Nothing half done stays: the next try finds the folder as it was.
        let _ = tokio::fs::remove_dir_all(data).await;
    }
    written
}

async fn write_portable(db: &Db, program: &Path, data: &Path) -> Result<DataCopy, EngineError> {
    // The folder and its owner-only modes are the copy's own doing (`create_private_dir`).
    let report = db.copy_data_to(data).await?;
    let marker = program.join(portable_mode::MARKER);
    tokio::fs::write(&marker, portable_mode::MARKER_TEXT)
        .await
        .map_err(|source| unwritable(&marker, source))?;
    Ok(report)
}

fn refused(code: &'static str, detail: impl Into<String>) -> EngineError {
    EngineError::PortableRefused {
        code,
        detail: detail.into(),
    }
}

/// A folder or a file of the copy that cannot be written: refused with the code the dialog shows,
/// since a portable switch is the person's own request and never an agent's.
fn unwritable(path: &Path, source: io::Error) -> EngineError {
    refused(
        "update.portable_not_writable",
        format!("{}: {source}", path.display()),
    )
}
