//! Importing connections from other programs' configuration (RC-050-06). eCommander's own
//! export and import of its settings went on the owner's decision of 2026-12-03, which retired
//! RC-080-19.

use serde::{Deserialize, Serialize};

use super::{CommandClass, CommandSpec};
use crate::FolderId;

/// The parameters of `connections.import_ssh_config`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SshConfigImportRequest {
    /// `~/.ssh/config` (`%USERPROFILE%\.ssh\config`) when `None`; else only that file or one
    /// in `~/.ssh/config.d/`, the user's or a WSL distribution's (`ssh_config_path`).
    #[serde(default)]
    pub path: Option<String>,
    /// Only the preview: what an import would create or update; nothing is written.
    #[serde(default)]
    pub dry_run: bool,
    /// The host aliases to import, ignoring ASCII case; every one when `None`.
    #[serde(default)]
    pub hosts: Option<Vec<String>>,
    /// The folder for new connections; the root's "Imported from ssh config" when `None`.
    #[serde(default)]
    pub folder_id: Option<FolderId>,
}

/// This group's rows, sorted by id.
pub(super) const COMMANDS: &[CommandSpec] = &[
    CommandSpec {
        id: "connections.import_ssh_config",
        class: CommandClass::Write,
        summary: "Import the hosts of an OpenSSH config (~/.ssh/config by default); dry_run only previews; never a secret",
    },
];

/// This group's [`super::Command`] variants, each after its id: `command.rs` gathers the
/// groups' lists into the enum, its serde names and [`super::Command::id`].
macro_rules! commands {
    ($next:ident, $rest:tt, { $($done:tt)* }) => {
        $next! { $rest, { $($done)*
            "connections.import_ssh_config" => ImportSshConfig(SshConfigImportRequest),
        } }
    };
}
pub(super) use commands;
