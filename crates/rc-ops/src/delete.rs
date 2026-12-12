//! Delete and mkdir.
//!
//! Into the recycle bin, each source goes in one call - the bin takes a folder whole, and it
//! can be restored whole. Permanently, the plan is walked backwards: files first, each
//! directory once it is empty; a directory still holding a skipped entry is left standing
//! without a further question. Links are removed, never followed.

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::Arc,
};

use rc_vfs::{BackendId, EntryKind, Vfs, VfsError, VfsPath};

use crate::{
    DeleteMode, Failure, JobState, OpsError,
    runner::{Runner, Step, Stop, attempt},
    walk::Item,
};

/// Creates the directory `path`, refusing one that exists.
async fn make_dir(vfs: &dyn Vfs, path: &Path) -> Result<(), Step> {
    match vfs.stat(path).await {
        Ok(_) => Err(VfsError::AlreadyExists {
            path: path.to_path_buf(),
        }
        .into()),
        Err(VfsError::NotFound { .. }) => Ok(vfs.mkdir(path, true).await?),
        Err(error) => Err(error.into()),
    }
}

/// Only regular sidecars discovered inside a selected tree qualify. The key
/// identifies the corresponding sibling without constructing a path to delete.
pub(crate) fn sidecar_owner(item: &Item) -> Option<(&Path, &std::ffi::OsStr)> {
    use std::os::unix::ffi::OsStrExt;
    let name = std::ffi::OsStr::from_bytes(item.path.file_name()?.as_bytes().strip_prefix(b"._")?);
    if name.is_empty() || item.entry.kind != EntryKind::File || item.rel.components().count() < 2 {
        return None;
    }
    Some((item.path.parent()?, name))
}

impl Runner {
    pub(crate) async fn delete(
        &mut self,
        sources: &[VfsPath],
        mode: DeleteMode,
    ) -> Result<(), Stop> {
        let src = Arc::clone(&self.src);
        match (mode, self.trash.clone()) {
            (DeleteMode::Trash, Some(trash)) => {
                // Trash accepts each source whole; enumerating descendants only delays it.
                self.job
                    .update(|snapshot| snapshot.state = JobState::Running);
                self.progress.files_total = sources.len() as u64;
                for path in sources {
                    self.checkpoint().await?;
                    self.progress.current = Some(path.clone());
                    let _trashed = attempt!(
                        self,
                        path,
                        trash.trash(&path.path).await.map_err(Step::from)
                    );
                    // Count selected entries, including directories, rather than their contents.
                    self.count_done(1, 0);
                }
            }
            (DeleteMode::Trash, None) => {
                // Refused at submit; kept for a backend registered again without a bin.
                if let Some(source) = sources.first() {
                    let error = OpsError::TrashUnavailable {
                        path: source.path.clone(),
                    };
                    return Err(Stop::Failed(Failure::new(source, &error)));
                }
            }
            (DeleteMode::Permanent, _) => {
                let items = self.plan(sources).await?;
                // macOS may unlink an AppleDouble file together with its owner on
                // exFAT. Remember only owners with a sidecar in this local plan.
                let mut owners = HashMap::new();
                if self.src_id == BackendId::Local {
                    owners.extend(
                        items
                            .iter()
                            .filter_map(sidecar_owner)
                            .map(|key| (key, false)),
                    );
                }
                // Entries (and their ancestors) that stay because something was skipped.
                let mut kept: Vec<PathBuf> = Vec::new();
                for item in items.iter().rev() {
                    self.checkpoint().await?;
                    let at = self.src_path(&item.path);
                    let removed = if item.entry.kind == EntryKind::Dir {
                        if kept.iter().any(|rel| rel.starts_with(&item.rel)) {
                            continue;
                        }
                        attempt!(
                            self,
                            &at,
                            src.remove_dir(&item.path, false).await.map_err(Step::from)
                        )
                    } else {
                        self.progress.current = Some(at.clone());
                        let owner_removed = sidecar_owner(item)
                            .and_then(|key| owners.get(&key))
                            .copied()
                            .unwrap_or(false);
                        // Still unlink sidecars that remain. Only a missing companion
                        // of a successfully removed sibling is already gone as intended.
                        let result = attempt!(self, &at, {
                            match src.remove_file(&item.path).await {
                                Err(VfsError::NotFound { .. }) if owner_removed => Ok(()),
                                result => result.map_err(Step::from),
                            }
                        });
                        self.count_done(1, item.entry.size);
                        result
                    };
                    if removed.is_none() {
                        kept.push(item.rel.clone());
                    } else if !owners.is_empty()
                        && let Some(parent) = item.path.parent()
                        && let Some(name) = item.path.file_name()
                        && let Some(done) = owners.get_mut(&(parent, name))
                    {
                        *done = true;
                    }
                }
            }
        }
        Ok(())
    }

    pub(crate) async fn mkdir(&mut self, path: &VfsPath) -> Result<(), Stop> {
        self.job
            .update(|snapshot| snapshot.state = JobState::Running);
        self.progress.files_total = 1;
        self.progress.current = Some(path.clone());
        let vfs = Arc::clone(&self.dst);
        let _made = attempt!(self, path, make_dir(vfs.as_ref(), &path.path).await);
        self.count_done(1, 0);
        Ok(())
    }
}

#[cfg(test)]
#[path = "delete_tests.rs"]
mod tests;
