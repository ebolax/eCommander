//! A file transfer holds its destination through conflict checks, publication and source removal.
use super::*;

impl Runner {
    /// One file: the conflict, the copy, and when moving the source's removal.
    pub(super) async fn transfer_file(
        &mut self,
        item: &Item,
        target: &VfsPath,
        moving: bool,
    ) -> Result<(), Stop> {
        let source = self.src_path(&item.path);
        let size = item.entry.size;
        self.progress.begin_file(source.clone(), size);
        let mut target = target.clone();
        let mut lease = Some(self.claim_target(&target, false).await?);
        let mut asked_again = false;
        let (moved, landed) = loop {
            let resolved = attempt!(
                self,
                &target,
                self.resolve(item, &source, &mut target, &mut lease).await
            );
            let placement = match resolved {
                Some(Resolved::Write(placement)) => placement,
                Some(Resolved::Skip) => {
                    self.count_skipped(size);
                    return Ok(());
                }
                // A restored job's file is there already: a move still owes its source's removal.
                Some(Resolved::Complete) if moving => {
                    let dest = target.path.clone();
                    if self.sync_target(&dest).await? {
                        self.remove_source(item, &source).await?;
                    }
                    self.count_done(1, size);
                    return Ok(());
                }
                Some(Resolved::Complete) => {
                    self.count_skipped(size);
                    return Ok(());
                }
                None => {
                    self.count_done(1, size);
                    return Ok(());
                }
            };
            let start = self.progress.bytes_done;
            let moved = attempt!(self, &source, {
                self.progress.restart_file(start);
                // Judged again right before it is opened, a restored job's file too (RC-080-42).
                match self.admit(&item.path).await {
                    Err(refused) => Err(refused.into()),
                    Ok(()) if self.resumable => self.copy_resuming(item, &placement).await,
                    Ok(()) => self.copy_one(item, &placement.dest, placement.mode).await,
                }
            });
            self.progress.bytes_done = start;
            match moved {
                // A file took the free name since the conflict check: asked about again, once.
                Some(Moved::Taken) if !asked_again => asked_again = true,
                Some(Moved::Taken) => {
                    let taken = OpsError::Vfs(VfsError::AlreadyExists {
                        path: placement.dest.clone(),
                    });
                    let failure = Failure::new(&source, &taken);
                    self.job.update(|snapshot| snapshot.failures.push(failure));
                    break (None, None);
                }
                moved => break (moved, Some(placement.dest)),
            }
        };
        if moved == Some(Moved::Renamed) {
            // Renamed in place: nothing streamed, and the file is whole at its target.
            self.progress.file_bytes_done = size;
        }
        if moving
            && moved == Some(Moved::Copied)
            && let Some(dest) = landed
            && self.sync_target(&dest).await?
        {
            self.remove_source(item, &source).await?;
        }
        self.count_done(1, size);
        Ok(())
    }
}
