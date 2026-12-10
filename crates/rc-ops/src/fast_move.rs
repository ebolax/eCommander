//! Rename local entries before building a recursive transfer plan.

use std::path::Path;

use rc_vfs::{BackendId, EntryKind, VfsError, VfsPath, WriteMode};

use crate::{JobState, check_target, runner::Runner};

impl Runner {
    /// Local overwrites must stage a replacement to retain the target's birth time without
    /// changing the source's metadata before publication succeeds. Free names still rename.
    pub(crate) fn can_rename_file(&self, mode: WriteMode) -> bool {
        self.rename_ok && !(self.src_id == BackendId::Local && mode == WriteMode::Truncate)
    }

    /// A free destination on the same volume needs no transfer plan. All other cases
    /// retain the normal walk, including merges, cross-volume copies and guarded jobs.
    pub(crate) async fn fast_move_entry(
        &mut self,
        source: &VfsPath,
        target: &VfsPath,
        name: Option<&Path>,
    ) -> bool {
        if !self.rename_ok
            || self.src_id != BackendId::Local
            || self.read_guard.is_some()
            || self.transfer_mask.is_some()
        {
            return false;
        }
        let Ok(entry) = self.src.stat(&source.path).await else {
            return false;
        };
        if !matches!(entry.kind, EntryKind::Dir | EntryKind::File) {
            return false;
        }
        let Some(name) = name.or_else(|| source.path.file_name().map(Path::new)) else {
            return false;
        };
        if check_target(name, false).is_err() {
            return false;
        }
        let to = target.path.join(name);
        if !matches!(self.dst.stat(&to).await, Err(VfsError::NotFound { .. })) {
            return false;
        }
        // No replacement: a destination created since stat falls back to ordinary merging.
        // A failed rename leaves the source intact and the normal path handles errors/retries.
        if self.src.rename_no_replace(&source.path, &to).await.is_err() {
            return false;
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
        true
    }
}

#[cfg(test)]
#[path = "fast_move_tests.rs"]
mod tests;
