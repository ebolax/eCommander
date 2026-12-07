//! Pack passwords travel only in the running task's setup, never in a job or snapshot.

use super::*;

impl Queue {
    /// Submit with a password for built-in ZIP/7z writers; external RAR uses `submit_with_pack_tools`.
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
        self.submit_with_pack_tools(spec, journal, list, password, None)
    }

    /// Submit a pack with task-only native tool configuration and an optional password.
    /// Executable paths are never persisted inside job specifications.
    ///
    /// # Errors
    /// As [`Queue::submit_with_pack_password`].
    pub fn submit_with_pack_tools(
        &self,
        spec: JobSpec,
        journal: Option<Arc<dyn StepJournal>>,
        list: QueueListId,
        password: Option<secrecy::SecretString>,
        rar_command: Option<std::path::PathBuf>,
    ) -> Result<JobSnapshot, OpsError> {
        if rar_command.is_none()
            && matches!(&spec.kind, JobKind::Pack { settings, .. } if settings.format == crate::PackFormat::Rar)
        {
            return Err(OpsError::RarCommandMissing);
        }
        if password.is_some()
            && !matches!(&spec.kind, JobKind::Pack { settings, .. }
            if settings.format.supports_password())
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
        if let JobKind::Pack { settings, .. } = &spec.kind
            && let Some(password) = &password
        {
            use secrecy::ExposeSecret as _;
            if !settings.format.valid_password(password.expose_secret()) {
                return Err(OpsError::RarPasswordInvalid);
            }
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
        setup.rar_command = rar_command;
        tokio::spawn(run(job, spec.kind, lane, setup));
        Ok(snapshot)
    }
}
