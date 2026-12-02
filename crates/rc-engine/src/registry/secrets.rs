//! Stored secrets of the connections (RC-050-03): the private key file taken into the vault.
//!
//! The sources a secret could be taken from instead of the vault (RC-100-34) and the reason a PAM
//! system lent one for (RC-100-38) went with the plugin system: on macOS a source was always a
//! plugin's, so nothing but the vault and what a person types is left.

use serde::{Deserialize, Serialize};

use super::{CommandClass, CommandSpec};
use crate::{ConnectionId, SecretParam};

/// The parameters of `secrets.import_key`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportKeyRequest {
    pub connection_id: ConnectionId,
    /// The private key file; its content is stored, the file is left as it is.
    pub path: String,
    /// Needed for an encrypted key (`key_passphrase_needed`, `key_passphrase_wrong`).
    #[serde(default)]
    pub passphrase: Option<SecretParam>,
}

/// This group's rows, sorted by id.
pub(super) const COMMANDS: &[CommandSpec] = &[
    CommandSpec {
        id: "secrets.import_key",
        class: CommandClass::GuiOnly,
        summary: "Take a private key file (OpenSSH, PEM, PKCS#8, PuTTY ppk) and its passphrase into the vault",
    },
];

/// This group's [`super::Command`] variants, each after its id: `command.rs` gathers the
/// groups' lists into the enum, its serde names and [`super::Command::id`].
macro_rules! commands {
    ($next:ident, $rest:tt, { $($done:tt)* }) => {
        $next! { $rest, { $($done)*
            "secrets.import_key" => ImportKey(ImportKeyRequest),
        } }
    };
}
pub(super) use commands;
