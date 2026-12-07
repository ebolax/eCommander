//! Resolve the configured RAR executable for each new pack job.

use crate::{
    Engine, EngineError,
    settings::{RAR_COMMAND_KEY, stored_setting},
};
use std::{os::unix::fs::PermissionsExt as _, path::PathBuf};

impl Engine {
    pub(super) async fn rar_command(
        &self,
        format: rc_ops::PackFormat,
    ) -> Result<Option<PathBuf>, EngineError> {
        if format != rc_ops::PackFormat::Rar {
            return Ok(None);
        }
        let stored = match self.db() {
            Ok(db) => stored_setting(db, RAR_COMMAND_KEY).await,
            Err(_) => None,
        };
        let path = stored
            .as_ref()
            .and_then(serde_json::Value::as_str)
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .ok_or(rc_ops::OpsError::RarCommandMissing)?;
        let path = PathBuf::from(path);
        let valid = path.is_absolute()
            && tokio::fs::metadata(&path)
                .await
                .is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0);
        if !valid {
            return Err(rc_ops::OpsError::RarCommandInvalid { path }.into());
        }
        Ok(Some(path))
    }
}

#[cfg(test)]
#[path = "rar_command_tests.rs"]
mod tests;
