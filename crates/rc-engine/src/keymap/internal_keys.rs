//! Bind internal commands without inventing default shortcuts. Standard rows retain their
//! parameters and context; only known, parameterless internal actions use this fallback.

use super::{Binding, Chord, KeyContext};
use crate::{BarKind, Command};

pub(super) fn binding(chord: Chord, name: &str) -> Option<Binding> {
    let name = crate::user_commands::window_rows::canonical(name);
    let command = match name {
        "workspaces.deactivate" => Command::DeactivateWorkspace {},
        "rclone.sync" => Command::RcloneSync { panel: None },
        "files.feed_to_list" => Command::FeedSearchResults {},
        "terminal.external" => Command::ExternalTerminal { panel: None },
        "file.shell_execute" => Command::ShellExecute {
            panel: None,
            path: None,
        },
        "panel.save_selection" => Command::SaveSelection { panel: None },
        "archive.pack_here" => Command::ArchivePackHere {},
        "archive.extract_here" => Command::ArchiveExtractHere {},
        _ if crate::user_commands::window_rows::contains(name) => Command::WindowAction {
            name: name.to_owned(),
        },
        _ => BarKind::of_toggle_row(name)?.toggle_command(),
    };
    Some(Binding {
        chord,
        name: name.to_owned(),
        when: super::Keymap::shared_standard()
            .window()
            .iter()
            .find(|row| row.name == name)
            .map_or(KeyContext::Files, |row| row.when),
        command,
    })
}

#[cfg(test)]
#[path = "internal_keys_tests.rs"]
mod tests;
