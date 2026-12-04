//! A start as administrator (RC-100-86): the command line's `*<line>`, an own command or a Start
//! menu entry whose `elevated` is set.
//!
//! Windows asked its shell (`ShellExecuteExW` with the verb `runas`), whose UAC question is the
//! confirmation. macOS gives no program of ours that prompt: `pkexec` and `sudo` would need a
//! terminal or a polkit agent and a password outside the vault, so an elevated start is refused
//! with `run_as_admin_unsupported` and nothing starts. The flag stays in the data a person
//! imports from Total Commander, so the refusal is what they see rather than a silent drop.

use crate::{Engine, EngineError, UserCommandError};

impl Engine {
    /// The command line's `*<line>`: refused, since there is no elevation prompt to ask.
    ///
    /// # Errors
    ///
    /// Always [`UserCommandError::RunAsAdminUnsupported`].
    pub(crate) async fn run_elevated_line(
        &self,
        line: &str,
        folder: &std::path::Path,
        keep_open: bool,
    ) -> Result<(), EngineError> {
        let _ = (line, folder, keep_open);
        Err(UserCommandError::RunAsAdminUnsupported.into())
    }
}
