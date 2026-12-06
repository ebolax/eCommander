//! Launch Services opens a local folder with the configured terminal application.
//! Pass paths as arguments, never as shell source, so panel names cannot execute commands.

use std::{path::Path, process::Command as Process};

use rc_vfs::BackendId;

use crate::{
    Engine, EngineError, Outcome, PanelId,
    recover::LogPanic as _,
    settings::{DEFAULT_EXTERNAL_TERMINAL, EXTERNAL_TERMINAL_KEY, stored_setting},
};

impl Engine {
    pub(crate) async fn external_terminal(
        &self,
        panel: Option<PanelId>,
    ) -> Result<Outcome, EngineError> {
        self.external_terminal_using(panel, launch).await
    }

    async fn external_terminal_using(
        &self,
        panel: Option<PanelId>,
        launcher: impl FnOnce(&Path, &Path) -> std::io::Result<()> + Send + 'static,
    ) -> Result<Outcome, EngineError> {
        let id = self.resolve(panel);
        let folder = self.snapshot(Some(id)).path;
        if folder.backend != BackendId::Local {
            return Err(EngineError::ExternalTerminalLocalOnly);
        }
        // Read on every invocation: supported settings edits apply without a restart or cache.
        let stored = match self.db() {
            Ok(db) => stored_setting(db, EXTERNAL_TERMINAL_KEY).await,
            Err(_) => None,
        };
        let app = stored
            .as_ref()
            .and_then(serde_json::Value::as_str)
            .filter(|app| !app.is_empty())
            .unwrap_or(DEFAULT_EXTERNAL_TERMINAL);
        let app = std::path::PathBuf::from(app);
        let name = app.display().to_string();
        let result = tokio::task::spawn_blocking(move || launcher(&app, &folder.path))
            .await
            .log_panic("engine.external_terminal");
        let result = result
            .map_err(std::io::Error::other)
            .and_then(|result| result);
        result.map_err(|source| EngineError::ExternalTerminalFailed { name, source })?;
        Ok(Outcome::Panel(self.snapshot(Some(id))))
    }
}

fn launch(app: &Path, folder: &Path) -> std::io::Result<()> {
    let output = launch_command(app, folder).output()?;
    if output.status.success() {
        Ok(())
    } else {
        Err(std::io::Error::other(
            String::from_utf8_lossy(&output.stderr).into_owned(),
        ))
    }
}

fn launch_command(app: &Path, folder: &Path) -> Process {
    let mut command = Process::new("/usr/bin/open");
    command
        .arg("-a")
        .arg(app)
        .arg("--")
        .arg(folder)
        .current_dir(folder);
    command
}

#[cfg(test)]
#[path = "external_terminal_tests.rs"]
mod tests;
