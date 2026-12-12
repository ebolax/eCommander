//! Publishing completed local files, including a cancellable exFAT fallback.
use crate::runner::{Runner, Step};
use rc_vfs::{CopyWatch, VfsError};
use std::{path::Path, sync::Arc, time::Duration};

impl Runner {
    pub(crate) async fn publish_part(&mut self, part: &Path, dest: &Path) -> Result<(), Step> {
        self.checkpoint().await?;
        match self.dst.rename_no_replace(part, dest).await {
            Ok(()) => return Ok(()),
            Err(VfsError::Unsupported { .. }) => {}
            Err(error) => return Err(self.target_refused(error, dest)),
        }
        let watch = Arc::new(CopyWatch::new());
        let dst = Arc::clone(&self.dst);
        let publication =
            dst.publish_no_replace(part, dest, Arc::clone(&watch), self.options.verify);
        tokio::pin!(publication);
        let mut look = tokio::time::interval(Duration::from_millis(50));
        look.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            tokio::select! {
                biased;
                done = &mut publication => return done.map_err(|error| self.target_refused(error, dest)),
                _ = look.tick() => {
                    if self.job.control.is_paused() || self.job.control.is_cancelled() {
                        watch.set_paused(true);
                        let held = self.checkpoint().await;
                        watch.set_paused(false);
                        if let Err(stop) = held {
                            watch.cancel();
                            let _ = (&mut publication).await;
                            return Err(stop.into());
                        }
                    }
                }
            }
        }
    }
}

impl Runner {
    /// A volume without exclusive rename cannot atomically publish a new stage. Stream once
    /// into an exclusively created destination instead of rewriting the entire stage at 100%.
    pub(crate) async fn copy_direct_if_needed(
        &mut self,
        item: &crate::walk::Item,
        placement: &crate::resume::Placement,
    ) -> Result<Option<crate::copy::Moved>, Step> {
        use crate::{OpsError, copy::Moved, staging::remove_leftover, temp_name::writing};
        use rc_vfs::{BackendId, EntryKind, WriteMode};
        if self.src_id != BackendId::Local
            || self.dst_id != Some(BackendId::Local)
            || !matches!(placement.mode, WriteMode::CreateNew | WriteMode::Truncate)
            || placement.resume
            || !matches!(item.entry.kind, EntryKind::File)
            || self.dst.atomic_publish_supported(&placement.dest).await?
        {
            return Ok(None);
        }
        self.checkpoint().await?;
        // An overwrite still stages its new contents and preserves the old file until settle.
        let staged = placement.mode == WriteMode::Truncate;
        let output = if staged {
            self.free_stage(item, &placement.dest).await?
        } else {
            placement.dest.clone()
        };
        let _writing = writing(BackendId::Local, &output);
        let start = self.progress.bytes_done;
        let copied = match self.run_native_copy(item, &output, true).await {
            Ok(bytes) => bytes,
            Err(Step::Fail(OpsError::Vfs(
                VfsError::Unsupported { .. } | VfsError::PermissionDenied { .. },
            ))) => {
                // The stream path can request privileged source access when native open cannot.
                self.progress.restart_file(start);
                return Ok(None);
            }
            Err(Step::Fail(OpsError::Vfs(VfsError::AlreadyExists { .. }))) => {
                return Ok(Some(Moved::Taken));
            }
            Err(Step::Fail(OpsError::Vfs(error))) => {
                return Err(self.target_refused(error, &placement.dest));
            }
            Err(step) => return Err(step),
        };
        let id = if staged {
            self.stage_id(&output).await?
        } else {
            None
        };
        let checked = if staged {
            match self.checkpoint().await {
                Ok(()) => self.check_copy_size(item, &output, copied).await,
                Err(stop) => Err(stop.into()),
            }
        } else {
            self.check_copy_size(item, &output, copied).await
        };
        self.ensure_stage(&output, id).await?;
        if let Err(step) = checked {
            if staged {
                remove_leftover(self.dst.as_ref(), &output).await;
            }
            return Err(step);
        }
        if staged {
            if let Err(unsettled) = self.settle(&output, &placement.dest, placement.mode).await {
                if !unsettled.keep_part && self.owns_stage(&output, id).await {
                    remove_leftover(self.dst.as_ref(), &output).await;
                }
                return Err(unsettled.step);
            }
        }
        self.keep_zone(item, &placement.dest).await;
        self.preserve(&item.entry, &placement.dest).await;
        Ok(Some(Moved::Copied))
    }
}
