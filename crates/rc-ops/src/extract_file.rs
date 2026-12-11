//! Extraction owns each destination before conflict resolution and file publication.
use super::*;

impl Runner {
    /// The conflict and the copy of one file; a password asked for where it needs one.
    pub(super) async fn unpack_file(
        &mut self,
        plan: &mut Plan,
        item: &Item,
        at: &VfsPath,
    ) -> Result<(), Stop> {
        let source = self.src_path(&item.path);
        self.progress.begin_file(source.clone(), item.entry.size);
        let mut target = at.clone();
        let mut lease = Some(self.claim_target(&target, false).await?);
        let resolved = attempt!(
            self,
            at,
            self.resolve(item, &source, &mut target, &mut lease).await
        );
        let (dest, mode) = match resolved {
            Some(Resolved::Write(placement)) => (placement.dest, placement.mode),
            // Only a restored job finds a file complete; an unpacking is never restored.
            Some(Resolved::Skip | Resolved::Complete) => {
                // A conflict answer skipped it.
                self.job.update(|snapshot| snapshot.skipped += 1);
                return Ok(());
            }
            None => return Ok(()),
        };
        let start = self.progress.bytes_done;
        loop {
            self.progress.restart_file(start);
            let error = match self.copy_one(item, &dest, mode).await {
                Ok(_) => break,
                Err(Step::Stop(stop)) => return Err(stop),
                Err(Step::Fail(error)) => error,
            };
            if needs_password(&error) && !plan.declined {
                if let Some(typed) = self
                    .ask_password(&plan.archive, plan.password.is_some())
                    .await?
                {
                    plan.fs =
                        self.archive_fs(&plan.outer, &plan.archive, plan.format, Some(&typed));
                    plan.password = Some(typed);
                    self.src = Arc::clone(&plan.fs) as Arc<dyn Vfs>;
                    continue;
                }
                plan.declined = true;
            }
            if needs_password(&error) {
                let failure = Failure::new(&source, &error);
                self.job.update(|snapshot| snapshot.failures.push(failure));
                break;
            }
            if self.failed(&source, error).await? == ErrorChoice::Skip {
                break;
            }
        }
        self.progress.bytes_done = start;
        Ok(())
    }
}
