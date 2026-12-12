//! Recheck after a queue wait, before creating targets or staging an archive update.
use crate::{
    Failure, JobKind, OpsError,
    runner::{Runner, Stop},
};
use rc_vfs::{BackendId, VfsError};

impl Runner {
    /// The archive and its entries use different backends. Compare the outer
    /// file with the actual destination, including aliases on mounted disks.
    pub(crate) async fn protect_archive(
        &self,
        target: &rc_vfs::VfsPath,
    ) -> Result<(), crate::runner::Step> {
        let BackendId::Archive { outer, .. } = &self.src_id else {
            return Ok(());
        };
        if outer.backend != target.backend {
            return Ok(());
        }
        let same = || OpsError::SameLocation {
            path: target.path.clone(),
        };
        if outer.path == target.path {
            return Err(same().into());
        }
        if target.backend == BackendId::Local {
            use std::os::unix::fs::MetadataExt;
            let dest = match tokio::fs::metadata(&target.path).await {
                Ok(m) => m,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
                Err(e) => return Err(OpsError::from_io(e, &target.path).into()),
            };
            let src = tokio::fs::metadata(&outer.path)
                .await
                .map_err(|e| OpsError::from_io(e, &outer.path))?;
            if (src.dev(), src.ino()) == (dest.dev(), dest.ino()) {
                return Err(same().into());
            }
        } else {
            let case = self.dst.capabilities().case_sensitive;
            if crate::queue::fold(&outer.path, case) == crate::queue::fold(&target.path, case) {
                return Err(same().into());
            }
        }
        Ok(())
    }

    pub(crate) async fn check_archive_copy(&self, kind: &JobKind) -> Result<(), Stop> {
        let BackendId::Archive { outer, .. } = &self.src_id else {
            return Ok(());
        };
        let moving = match kind {
            JobKind::Move { .. } | JobKind::MoveAs { .. } => true,
            JobKind::ArchiveUpdate { settings, .. } => settings.delete_sources,
            _ => false,
        };
        let error = if moving {
            OpsError::Vfs(VfsError::Unsupported {
                path: outer.path.clone(),
                operation: "moving out of an archive",
            })
        } else {
            match self.src.archive_copy_allowed().await {
                Ok(true) => return Ok(()),
                Ok(false) => OpsError::ArchiveCopyRestricted,
                Err(error) => error.into(),
            }
        };
        Err(Stop::Failed(Failure::new(outer, &error)))
    }
}

#[cfg(test)]
#[path = "archive_copy_tests.rs"]
mod tests;
