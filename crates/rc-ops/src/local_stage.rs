//! Disk-only stages. Existing files are never claimed by name alone.
use crate::{
    OpsError,
    persist::FileMark,
    recover::LockOrRecover as _,
    runner::{Runner, Step},
    temp_name::local_part_path,
    walk::Item,
};
use rc_vfs::{FileId, VfsError};
use std::path::{Path, PathBuf};

impl Runner {
    /// Creation is still exclusive. A competing creator keeps its file.
    pub(crate) async fn free_stage(&self, item: &Item, dest: &Path) -> Result<PathBuf, Step> {
        let preferred = local_part_path(dest);
        let mut candidate = preferred.clone();
        for n in 0..128 {
            match self.dst.stat(&candidate).await {
                Err(VfsError::NotFound { .. }) => return Ok(candidate),
                Err(error) => return Err(error.into()),
                Ok(entry)
                    if n == 0
                        && entry.kind == rc_vfs::EntryKind::File
                        && candidate != item.path =>
                {
                    let saved = self
                        .targets
                        .interrupted
                        .lock_or_recover("interrupted_parts")
                        .remove(&(item.path.clone(), dest.to_owned()));
                    if let Some(id) = saved
                        && self.owns_stage(&candidate, Some(id)).await
                    {
                        self.dst.remove_file(&candidate).await?;
                        return Ok(candidate);
                    }
                }
                Ok(_) => {}
            }
            candidate = dest.with_file_name(format!(".ec-{}-{n}.local.ecpart", self.job.id));
        }
        Err(VfsError::AlreadyExists { path: preferred }.into())
    }

    pub(crate) async fn stage_id(&self, path: &Path) -> Result<Option<FileId>, Step> {
        Ok(self.dst.local_stamp(path).await?.map(|s| s.id))
    }

    pub(crate) async fn remember_stage(
        &self,
        item: &Item,
        dest: &Path,
        path: &Path,
    ) -> Result<Option<FileId>, Step> {
        let id = self.stage_id(path).await?;
        if let (Some(store), Some(record), Some(_)) = (&self.store, self.record, id)
            && path == local_part_path(dest)
            && item.entry.size >= crate::MARK_MIN_BYTES
        {
            let mut mark = FileMark::new(&item.path, &item.entry, dest, false);
            mark.local_part_id = id;
            store.mark(record, &mark).await;
        }
        Ok(id)
    }

    pub(crate) async fn owns_stage(&self, path: &Path, id: Option<FileId>) -> bool {
        id.is_none() || self.stage_id(path).await.is_ok_and(|now| now == id)
    }

    pub(crate) async fn ensure_stage(&self, path: &Path, id: Option<FileId>) -> Result<(), Step> {
        if self.owns_stage(path, id).await {
            Ok(())
        } else {
            Err(OpsError::VerifyFailed {
                path: path.to_owned(),
            }
            .into())
        }
    }
}
