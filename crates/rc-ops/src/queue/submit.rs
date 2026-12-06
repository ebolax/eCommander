//! Pack passwords travel only in the running task's setup, never in a job or snapshot.

use super::*;

impl Queue {
    /// Submit into a list with an optional password for creating a ZIP or 7z archive.
    /// The password is neither persisted nor published in events and is dropped with the task.
    ///
    /// # Errors
    /// As [`Queue::submit_into`]; passwords for other job kinds/formats are unsupported.
    pub fn submit_with_pack_password(
        &self,
        spec: JobSpec,
        journal: Option<Arc<dyn StepJournal>>,
        list: QueueListId,
        password: Option<secrecy::SecretString>,
    ) -> Result<JobSnapshot, OpsError> {
        if password.is_some()
            && !matches!(&spec.kind, JobKind::Pack { settings, .. }
            if matches!(settings.format, crate::PackFormat::Zip | crate::PackFormat::SevenZ))
        {
            return Err(VfsError::Unsupported {
                path: spec
                    .kind
                    .lane()
                    .map(|target| target.path.clone())
                    .unwrap_or_default(),
                operation: "encrypting this archive format",
            }
            .into());
        }
        let spec = self.marked(spec);
        let (setup_src, setup_dst) = self.check(&spec.kind, spec.options.on_conflict)?;
        let job = self.accept(&spec, list, None)?;
        let snapshot = job.snapshot();
        let lane = self.enter_lane(&job, &spec.kind);
        let resume = Resumption {
            store: self.hooks().store,
            ..Resumption::default()
        };
        let mut setup = self.setup(&job, spec.options, (setup_src, setup_dst), journal, resume);
        setup.pack_password = password;
        tokio::spawn(run(job, spec.kind, lane, setup));
        Ok(snapshot)
    }
}
