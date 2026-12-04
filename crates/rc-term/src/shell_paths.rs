//! How a shell names its folders, and the way between its paths and a panel's (RC-040-04).
//!
//! macOS has one kind of shell path: an absolute Unix path. What a shell reports (OSC 7, OSC
//! 9;9) is therefore a panel folder as it stands, and a panel folder is what the `cd` line takes.
//! A name that is not absolute or not Unicode has no panel folder, so nothing is typed.

use std::path::{Path, PathBuf};

/// The panel folder of `reported`, a folder as the shell names it; `None` when it has none in a
/// panel: a relative name, or one that is not a path at all.
#[must_use]
pub fn shell_to_panel_path(reported: &str) -> Option<PathBuf> {
    reported.starts_with('/').then(|| PathBuf::from(reported))
}

/// The panel folder `folder` as the shell names it, for its `cd`; `None` when the name is not
/// Unicode and so cannot be given to a shell safely.
#[must_use]
pub fn panel_to_shell_path(folder: &Path) -> Option<String> {
    folder.to_str().map(str::to_owned)
}

#[cfg(test)]
#[path = "shell_paths_tests.rs"]
mod tests;
