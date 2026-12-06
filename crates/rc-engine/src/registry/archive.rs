//! Archives in a panel: list entries (RC-030-02). One opens as a folder does: `panel.open_entry`
//! (Ctrl+PageDown, whatever its name), `file.open` (Enter) and `panel.navigate`.

use super::{CommandClass, CommandSpec};

/// This group's rows, sorted by id.
pub(super) const COMMANDS: &[CommandSpec] = &[CommandSpec {
    id: "archive.list",
    class: CommandClass::Read,
    summary: "The entries of a directory inside an archive, with packed size, encrypted and unsafe-name marks",
}];

/// This group's [`super::Command`] variants, each after its id: `command.rs` gathers the
/// groups' lists into the enum, its serde names and [`super::Command::id`].
macro_rules! commands {
    ($next:ident, $rest:tt, { $($done:tt)* }) => {
        $next! { $rest, { $($done)*
            "archive.list" => ArchiveList {
                #[serde(default)]
                panel: Option<PanelId>,
                /// The archive file, absolute or relative to the panel's directory; `None` is the
                /// archive the panel shows.
                #[serde(default)]
                path: Option<String>,
                /// The directory inside the archive (`/` is its root); `None` is the root, or the
                /// panel's directory when the panel is inside that archive.
                #[serde(default)]
                dir: Option<String>,
            },
        } }
    };
}
pub(super) use commands;
