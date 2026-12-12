//! Freeze the selected local entries and current rclone settings before submitting one job.

use rc_ops::{
    ErrorPolicy, JobKind, JobOptions, JobSnapshot, JobSpec, OpsError, QueueListId, rclone,
};
use rc_vfs::BackendId;

use super::ops::sources_of;
use crate::{
    Engine, EngineError, Outcome, PanelId,
    settings::{
        RCLONE_CLEAN_METADATA_KEY, RCLONE_COMMAND_KEY, RCLONE_EXCLUDES_KEY, stored_bool,
        stored_setting,
    },
};

/// A validated selection and settings snapshot. Only the engine constructs it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RclonePlan(rclone::Spec);

impl RclonePlan {
    /// Replace only this job's filters, leaving the stored settings untouched.
    ///
    /// # Errors
    /// Invalid exclusion input leaves the reviewed plan unchanged.
    pub fn set_excludes(&mut self, text: &str) -> Result<(), OpsError> {
        self.0.excludes = rclone::checked_excludes(text)?;
        Ok(())
    }

    #[must_use]
    pub fn spec(&self) -> &rclone::Spec {
        &self.0
    }
}

impl Engine {
    pub(crate) async fn rclone_sync(&self, panel: Option<PanelId>) -> Result<Outcome, EngineError> {
        let plan = self.prepare_rclone(self.resolve(panel)).await?;
        let job = self.submit_rclone(plan, self.tool_list().await).await?;
        Ok(Outcome::job(job))
    }

    /// Validate the current paths and executable without submitting any work.
    pub async fn prepare_rclone(&self, id: PanelId) -> Result<RclonePlan, EngineError> {
        let (root, sources, target) = {
            let state = self.state();
            let panel = state.panel(id);
            let other = state.panel(id.other());
            if panel.path.backend != BackendId::Local || other.path.backend != BackendId::Local {
                return Err(OpsError::RcloneLocalOnly.into());
            }
            (
                panel.path.clone(),
                sources_of(panel, &[])?,
                other.path.clone(),
            )
        };
        let db = self.db()?;
        let command = stored_setting(db, RCLONE_COMMAND_KEY)
            .await
            .unwrap_or_default();
        let excludes = stored_setting(db, RCLONE_EXCLUDES_KEY)
            .await
            .unwrap_or_default();
        let clean_metadata = stored_bool(db, RCLONE_CLEAN_METADATA_KEY).await;
        let mut spec = rclone::prepare(
            root,
            sources,
            target,
            command.as_str().unwrap_or_default(),
            excludes.as_str().unwrap_or_default(),
        )
        .await?;
        spec.clean_metadata = clean_metadata;
        Ok(RclonePlan(spec))
    }

    /// Run the reviewed snapshot even if panel selections or saved filters have changed.
    pub async fn submit_rclone(
        &self,
        plan: RclonePlan,
        list: QueueListId,
    ) -> Result<JobSnapshot, EngineError> {
        let spec = plan.0;
        self.open_sources(&spec.sources).await?;
        self.open_sources(std::slice::from_ref(&spec.target))
            .await?;
        let job = self.inner.ops.submit_into(
            JobSpec {
                kind: JobKind::RcloneSync {
                    spec: Box::new(spec),
                },
                options: JobOptions {
                    on_error: ErrorPolicy::Cancel,
                    ..Default::default()
                },
            },
            None,
            list,
        )?;
        Ok(job)
    }
}

#[cfg(test)]
#[path = "rclone_tests.rs"]
mod tests;
