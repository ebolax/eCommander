//! Total Commander's smaller panel functions (RC-100-92): the file filters (Ctrl+F10, Ctrl+F11,
//! Ctrl+F12) and the saved ones, the ignore list's switch, the shared selection saved and restored in
//! memory and a list file loaded into a panel.

use super::{CommandClass, CommandSpec};

/// This group's rows, sorted by id.
pub(super) const COMMANDS: &[CommandSpec] = &[
    CommandSpec {
        id: "filters.delete",
        class: CommandClass::Destructive,
        summary: "Delete a saved file filter by its name",
    },
    CommandSpec {
        id: "filters.list",
        class: CommandClass::Read,
        summary: "The saved file filters (Ctrl+F12), each a name and a mask",
    },
    CommandSpec {
        id: "filters.rename",
        class: CommandClass::Write,
        summary: "Give a saved file filter another name",
    },
    CommandSpec {
        id: "filters.save",
        class: CommandClass::Write,
        summary: "Save a file filter's mask under a name, replacing one of the same name",
    },
    CommandSpec {
        id: "panel.file_filter",
        class: CommandClass::Read,
        summary: "Show all files (Ctrl+F10, also lifts the quick filter), only programs (Ctrl+F11) or the files a mask matches (Ctrl+F12); folders always show",
    },
    CommandSpec {
        id: "panel.load_list",
        class: CommandClass::Read,
        summary: "Show the paths of a list file in a panel as a flat view, missing ones skipped and counted",
    },
    CommandSpec {
        id: "panel.save_selection",
        class: CommandClass::Read,
        summary: "Keep selection names in shared memory; panel.restore_selection (Num /) selects matching entries in either panel",
    },
    CommandSpec {
        id: "panel.toggle_ignore_list",
        class: CommandClass::Read,
        summary: "Switch the ignore list on or off: the names and paths it lists never show in the panels, the search and copies",
    },
];

/// This group's [`super::Command`] variants, each after its id: `command.rs` gathers the
/// groups' lists into the enum, its serde names and [`super::Command::id`].
macro_rules! commands {
    ($next:ident, $rest:tt, { $($done:tt)* }) => {
        $next! { $rest, { $($done)*
            /// Ctrl+F10, Ctrl+F11, Ctrl+F12 in Total Commander: what files the panel shows. It
            /// stays when the panel shows another folder and belongs to the tab (or, with
            /// `tabs.filter_per_tab` off, to every tab of the panel). `all` also lifts the quick
            /// filter. From a key without a filter (Ctrl+F12) the window asks.
            "panel.file_filter" => SetFileFilter {
                #[serde(default)]
                panel: Option<PanelId>,
                /// `None` is every file.
                #[serde(default)]
                filter: Option<crate::FileFilter>,
            },
            "filters.list" => ListFileFilters,
            /// A mask under a name: at most 64 characters, the mask at most 1024; one of the same
            /// name (ignoring case) is replaced. At most 50.
            "filters.save" => SaveFileFilter {
                name: String,
                mask: String,
            },
            "filters.rename" => RenameFileFilter {
                name: String,
                new_name: String,
            },
            "filters.delete" => DeleteFileFilter {
                name: String,
            },
            /// `ignore_list.enabled` switched, or set to `enabled`; both panels are read again.
            "panel.toggle_ignore_list" => ToggleIgnoreList {
                #[serde(default)]
                enabled: Option<bool>,
            },
            /// Save selection names in shared memory for either panel to restore with Num /.
            "panel.save_selection" => SaveSelection {
                #[serde(default)]
                panel: Option<PanelId>,
            },
            /// Total Commander's `LOADLIST`: the absolute paths of a list file on this machine,
            /// one per line, shown as a flat view below their common folder.
            "panel.load_list" => LoadList {
                #[serde(default)]
                panel: Option<PanelId>,
                path: String,
            },
        } }
    };
}
pub(super) use commands;
