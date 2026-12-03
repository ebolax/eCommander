//! The read guard for files whose contents should not leave the application: commands that read
//! files by themselves ask the guard before they open them.
//!
//! The guard is a simple name-based judge passed to commands that need it. Where the command
//! runs in the window there is no judge, so a person may read any file.

use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

use rc_vfs::BackendId;

use crate::recover::LogPanic as _;
use crate::{EngineError};

/// Why the file at a path must not be read, or `None` when it may; judged by its name and
/// folders.
pub type ReadJudge = fn(&Path) -> Option<&'static str>;

/// The reason Total Commander's `wcx_ftp.ini` is refused: its passwords are obfuscated with a
/// fixed key stream, as good as clear text. The import from Total Commander reads the file
/// anyway, under exactly this reason - it never answers a value (RC-080-12).
pub const TC_FTP_PASSWORDS: &str = "Total Commander's stored FTP passwords";

/// The reason an export of Remote Desktop Manager (`*.rdm`) is refused: it keeps its passwords
/// merely obfuscated (`SafePassword`). The import from Remote Desktop Manager reads the file
/// anyway, under exactly this reason - it never answers a password (RC-050-11).
pub const RDM_EXPORT_PASSWORDS: &str = "a Remote Desktop Manager export with its stored passwords";

/// The reason a file in `.ssh` is refused: a key, or another file of the folder but `config`,
/// `known_hosts` and public keys. The `~/.ssh/config` import follows an `Include` in `.ssh`
/// under this one reason, as its own key guard is the stricter judge there (RC-080-12).
pub const SSH_PRIVATE_FILE: &str = "an SSH key or another private file of .ssh";

/// The reason a copy of the database under another name is refused.
const DATABASE_CONTENT: &str = "eCommander's own data";

/// The guard of the running dispatch this runs in, for files of `backend`; `None` outside one
/// or without an attached judge.
#[derive(Debug, Clone, Copy)]
pub(crate) struct ReadGuard {
    judge: ReadJudge,
    /// Whether links can be followed on the backend to judge where they really lead.
    local: bool,
}

impl ReadGuard {
    /// The guard of `backend`, judging with `judge`: the read guard the window hands the engine
    /// (`plugins::open`), which is why a caller outside the core builds one.
    #[allow(dead_code)]
    pub(crate) fn new(judge: ReadJudge, backend: &BackendId) -> Self {
        Self {
            judge,
            local: matches!(backend, BackendId::Local),
        }
    }

    /// Why `path` must not be read: judged as it really is on the local backend (links and
    /// junctions followed), then by the name it was reached by; a local copy of eCommander's
    /// database under any other name is known by its content.
    pub(crate) fn refuses(&self, path: &Path) -> Option<&'static str> {
        let real = self
            .local
            .then(|| std::fs::canonicalize(path).ok())
            .flatten();
        real.as_deref()
            .and_then(self.judge)
            .or_else(|| (self.judge)(path))
            .or_else(|| {
                real.as_deref()
                    .is_some_and(rc_db::looks_like_rcommander_database)
                    .then_some(DATABASE_CONTENT)
            })
    }

    /// The guard for paths that are no paths of the machine - the entries of an archive a search
    /// looks into: judged by their names alone, never followed on the disk.
    pub(crate) fn by_name(self) -> Self {
        Self {
            local: false,
            ..self
        }
    }

    /// [`ReadGuard::refuses`] from an async path: on the local backend the links followed and the
    /// database probe touch the file system - a network drive, perhaps - so they run on the
    /// blocking pool, not on a thread of the runtime.
    pub(crate) async fn refuses_off_thread(self, path: &Path) -> Option<&'static str> {
        if !self.local {
            return self.refuses(path);
        }
        let owned = path.to_path_buf();
        match tokio::task::spawn_blocking(move || self.refuses(&owned))
            .await
            .log_panic("engine.read_guard")
        {
            Ok(reason) => reason,
            Err(_) => self.refuses(path),
        }
    }

    /// [`ReadGuard::refuses_off_thread`] as the engine's `sensitive_path` error.
    pub(crate) async fn check(self, path: &Path) -> Result<(), EngineError> {
        match self.refuses_off_thread(path).await {
            Some(reason) => Err(EngineError::SensitivePath {
                path: path.display().to_string(),
                reason,
            }),
            None => Ok(()),
        }
    }

    /// [`ReadGuard::check`] for each of `paths`, in their order, in one go: on the local backend
    /// one task of the blocking pool judges them all, not one task each. The first path refused
    /// is the error.
    pub(crate) async fn check_all(self, paths: Vec<PathBuf>) -> Result<(), EngineError> {
        let refused = if self.local {
            let paths: Arc<[PathBuf]> = paths.into();
            let judged = Arc::clone(&paths);
            match tokio::task::spawn_blocking(move || self.first_refused(&judged))
                .await
                .log_panic("engine.read_guard")
            {
                Ok(refused) => refused,
                Err(_) => self.first_refused(&paths),
            }
        } else {
            self.first_refused(&paths)
        };
        match refused {
            Some((path, reason)) => Err(EngineError::SensitivePath {
                path: path.display().to_string(),
                reason,
            }),
            None => Ok(()),
        }
    }

    fn first_refused(&self, paths: &[PathBuf]) -> Option<(PathBuf, &'static str)> {
        paths
            .iter()
            .find_map(|path| self.refuses(path).map(|reason| (path.clone(), reason)))
    }

    /// The guard as a checksum run takes it ([`rc_checksum::Control::with_guard`]).
    pub(crate) fn for_checksums(self) -> rc_checksum::ReadGuard {
        Arc::new(move |path: &Path| self.refuses(path))
    }
}

/// The guard of the running command, for files of `backend`; `None` outside one or without an
/// attached judge.
pub(crate) fn current(backend: &BackendId) -> Option<ReadGuard> {
    let _ = backend;
    None
}

/// Whether this runs inside an MCP dispatch. Always false now that MCP support is removed.
pub(crate) fn from_mcp() -> bool {
    false
}
