//! Which panels are watched, and how (RC-110-02): only the two shown panels, each while it
//! shows a plain file list on this machine's file system - no flat view (Ctrl+B, find results),
//! no archive, server or portable device, not while it shows its terminal (the other panel
//! still is). Folders on network drives and shares are watched only with `panels.watch_network`.

use rc_vfs::{BackendId, VfsPath, network_path};

use crate::{DriveKind, PanelState, PanelView};

/// How a panel's folder is watched.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mode {
    /// By the system's notices (`native.rs`).
    Native,
    /// By its modification time, once a second (`poll.rs`).
    Poll,
}

/// The watcher's settings, as read last.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct WatchSettings {
    /// `panels.watch`.
    pub on: bool,
    /// `panels.watch_changes`.
    pub changes: bool,
    /// `panels.watch_network`.
    pub network: bool,
    /// `panels.watch_background`.
    pub background: bool,
}

impl Default for WatchSettings {
    /// The schema's defaults: off as in Total Commander, read in the background.
    fn default() -> Self {
        Self {
            on: false,
            changes: false,
            network: false,
            background: true,
        }
    }
}

/// What the choice looks at in a panel.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Shown<'a> {
    pub path: &'a VfsPath,
    /// The file list, not the terminal.
    pub files: bool,
    /// A plain folder, no flat view.
    pub plain: bool,
}

impl<'a> From<&'a PanelState> for Shown<'a> {
    fn from(state: &'a PanelState) -> Self {
        Self {
            path: &state.path,
            files: state.view == PanelView::Files,
            plain: state.flat.is_none(),
        }
    }
}

/// Whether the panel shows a plain file list of this machine: what a shell back at its prompt
/// reads again, watched or not.
pub(crate) fn local_list(shown: Shown<'_>) -> bool {
    shown.files && shown.plain && shown.path.backend == BackendId::Local
}

/// How the panel `shown` is watched, `None` for not at all; `network` when its folder lies on
/// another machine ([`on_network`]).
pub(crate) fn mode(shown: Shown<'_>, network: bool, settings: &WatchSettings) -> Option<Mode> {
    let watched = settings.on && local_list(shown) && (settings.network || !network);
    watched.then_some(Mode::Native)
}

/// Whether `path` lies on another machine: a share by its form (a mounted Linux volume's is this
/// machine's) or a network drive of the drive bar, `drive` being its drive's kind.
pub(crate) fn on_network(path: &VfsPath, drive: Option<DriveKind>) -> bool {
    path.backend == BackendId::Local
        && (network_path(&path.path.to_string_lossy()).is_some()
            || drive == Some(DriveKind::Network))
}
