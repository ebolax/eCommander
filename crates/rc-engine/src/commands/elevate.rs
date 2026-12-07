//! The command line's `*<line>` shares Program actions' macOS authorization flow.
//! This entry point explicitly requests shell syntax; Program parameters remain literal.

use crate::{
    Engine, EngineError, EngineEvent,
    user_commands::launch::{Launch, Started, start},
};

impl Engine {
    pub(crate) async fn run_elevated_line(
        &self,
        line: &str,
        folder: &std::path::Path,
        _keep_open: bool,
    ) -> Result<(), EngineError> {
        let started = start(
            Launch {
                program: "/bin/sh".into(),
                args: vec!["-c".into(), line.into()],
                folder: Some(folder.to_path_buf()),
                show: crate::user_commands::Show::Normal,
                elevated: true,
                values: Vec::new(),
            },
            self,
        )
        .await?;
        if started == Started::Cancelled {
            self.publish(EngineEvent::RunAsAdminCancelled);
        }
        Ok(())
    }
}
