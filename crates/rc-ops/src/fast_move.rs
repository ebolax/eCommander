//! Rename local entries before building a recursive transfer plan.

use std::path::Path;

use rc_vfs::{BackendId, EntryKind, VfsError, VfsPath, WriteMode};

use crate::{
    JobState, check_target,
    runner::{Runner, Step, Stop, attempt},
    staging::Resolved,
    walk::Item,
};

impl Runner {
    /// A failed in-place rename must leave the source intact, even on volumes
    /// without exclusive rename support. Never enter the transfer planner.
    pub(crate) async fn rename_in_place(
        &mut self,
        source: &VfsPath,
        target: &VfsPath,
    ) -> Result<(), Stop> {
        self.progress.files_total = 1;
        self.progress.current = Some(source.clone());
        match attempt!(self, source, self.rename_one(source, target).await) {
            Some(false) => self.count_skipped(0),
            _ => self.count_done(1, 0),
        }
        Ok(())
    }

    /// Only a regular file meeting another regular file may offer overwrite.
    /// Keep the target lease through the question and the final rename.
    async fn rename_one(&mut self, source: &VfsPath, target: &VfsPath) -> Result<bool, Step> {
        if self.read_guard.is_some()
            || source.backend != BackendId::Local
            || target.backend != source.backend
            || source.path.parent() != target.path.parent()
        {
            return Err(VfsError::Unsupported {
                path: source.path.clone(),
                operation: "in-place rename",
            }
            .into());
        }
        let mut lease = Some(self.claim_target(target, true).await?);
        match self.src.rename_no_replace(&source.path, &target.path).await {
            Ok(()) => return Ok(true),
            Err(VfsError::AlreadyExists { .. }) => {}
            Err(error) => return Err(error.into()),
        }
        let entry = self.src.stat(&source.path).await?;
        if entry.kind != EntryKind::File {
            return Err(VfsError::AlreadyExists {
                path: target.path.clone(),
            }
            .into());
        }
        let item = Item {
            path: source.path.clone(),
            rel: entry.name.clone().into(),
            entry,
        };
        let mut destination = target.clone();
        let Resolved::Write(placement) = self
            .resolve(&item, source, &mut destination, &mut lease)
            .await?
        else {
            return Ok(false);
        };
        if placement.mode == WriteMode::Truncate {
            self.src
                .rename_replacing(&source.path, &placement.dest)
                .await?;
        } else {
            self.src
                .rename_no_replace(&source.path, &placement.dest)
                .await?;
        }
        Ok(true)
    }

    /// A free destination on the same volume needs no transfer plan. All other cases
    /// retain the normal walk, including merges, cross-volume copies and guarded jobs.
    pub(crate) async fn fast_move_entry(
        &mut self,
        source: &VfsPath,
        target: &VfsPath,
        name: Option<&Path>,
    ) -> Result<bool, Stop> {
        if !self.rename_ok
            || self.src_id != BackendId::Local
            || self.read_guard.is_some()
            || self.transfer_mask.is_some()
        {
            return Ok(false);
        }
        let Ok(entry) = self.src.stat(&source.path).await else {
            return Ok(false);
        };
        if !matches!(entry.kind, EntryKind::Dir | EntryKind::File) {
            return Ok(false);
        }
        let Some(name) = name.or_else(|| source.path.file_name().map(Path::new)) else {
            return Ok(false);
        };
        if check_target(name, false).is_err() {
            return Ok(false);
        }
        let to = target.path.join(name);
        // Existing directories merge file by file; do not hold their entire subtree back.
        if !matches!(self.dst.stat(&to).await, Err(VfsError::NotFound { .. })) {
            return Ok(false);
        }
        let _lease = self
            .claim_target(&target.join(name), entry.kind == EntryKind::Dir)
            .await?;
        if !matches!(self.dst.stat(&to).await, Err(VfsError::NotFound { .. })) {
            return Ok(false);
        }
        // A concurrent destination or a different device needs the normal
        // conflict/transfer path. Other errors cannot be fixed by a tree walk.
        let src = self.src.clone();
        let renamed = attempt!(self, source, {
            match src.rename_no_replace(&source.path, &to).await {
                Err(VfsError::AlreadyExists { .. }) => return Ok(false),
                Err(error) if crate::copy::falls_back(&self.src_id, &error) => return Ok(false),
                result => result.map_err(Step::from),
            }
        });
        if renamed.is_none() {
            return Ok(true);
        }
        self.job
            .update(|snapshot| snapshot.state = JobState::Running);
        let bytes = if entry.kind == EntryKind::File {
            entry.size
        } else {
            0
        };
        self.progress.files_total = 1;
        self.progress.bytes_total = bytes;
        self.progress.current = Some(source.clone());
        self.count_done(1, bytes);
        Ok(true)
    }
}

#[cfg(test)]
#[path = "fast_move_tests.rs"]
mod tests;
