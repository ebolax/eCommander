//! The recycle bin.
//!
//! [`Vfs`](rc_vfs::Vfs) has no recycle bin - archives and servers have none - so the queue holds
//! one per backend beside it ([`crate::Backend::trash`]); a backend without one deletes only
//! permanently, after the caller has asked the person (`trash_unavailable`).
//!
//! **Decision (RC-010-06): the `trash` crate, not a call of our own.** On macOS it moves an entry
//! to the Trash through `NSFileManager` (`trash/macos.rs`, RC-100-44): one call per top-level
//! entry, the system recurses a folder itself, and a folder of 100 000 files is one call the
//! queue watches. What the system refuses - an entry on a mounted server's volume, which has no
//! Trash of this Mac - comes back as `trash_unavailable` for that entry, and the caller can
//! delete it permanently. Windows' `IFileOperation` and its verbatim-path and mapped-drive rules
//! went with the platform support.

use std::{path::Path, sync::Arc};

use async_trait::async_trait;

use crate::{OpsError, recover::LogPanic as _};

mod macos;

/// A recycle bin for the paths of one backend.
#[async_trait]
pub trait Trash: Send + Sync {
    /// Moves the entry at `path`, with its contents, into the recycle bin.
    ///
    /// # Errors
    ///
    /// `trash_unavailable` where this path has no recycle bin, `trash_failed` when the bin
    /// refused, a file-system code when the path cannot be reached.
    async fn trash(&self, path: &Path) -> Result<(), OpsError>;
}

/// The system's recycle bin for the local backend: the Finder's Trash.
#[derive(Debug, Default, Clone, Copy)]
pub struct SystemTrash;

impl SystemTrash {
    /// The recycle bin of this platform.
    #[must_use]
    pub fn for_this_platform() -> Option<Arc<dyn Trash>> {
        Some(Arc::new(Self))
    }
}

#[async_trait]
impl Trash for SystemTrash {
    async fn trash(&self, path: &Path) -> Result<(), OpsError> {
        let path = path.to_path_buf();
        let shown = path.clone();
        let result = tokio::task::spawn_blocking(move || macos::trash(&path))
            .await
            .log_panic("ops.trash")
            .map_err(|join| OpsError::from_io(std::io::Error::other(join), &shown))?;
        if result.is_err() && rc_vfs::privileged::trash_permission_denied(&shown) {
            return rc_vfs::privileged::trash(&shown)
                .await
                .map_err(OpsError::from);
        }
        result
    }
}

#[cfg(test)]
#[path = "trash_tests.rs"]
mod tests;
