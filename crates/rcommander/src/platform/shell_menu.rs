//! A native macOS context menu with eCommander's commands and Finder integrations (RC-080-02).
//! Remote and archive panels, oversized selections and failed native menus keep the drawn menu.

use std::path::{Component, PathBuf};

use iced::{Task, window};

mod native;
mod open_with;
mod quick_look;
mod services;

pub const AVAILABLE: bool = true;
/// Bound synchronous Launch Services discovery on the UI thread, as the previous shell face did.
pub const MAX_NAMES: usize = 500;

#[derive(Debug, Clone, PartialEq)]
pub struct ShellRequest {
    pub folder: PathBuf,
    pub names: Vec<String>,
    /// Preserve command indices even when an entry is shown among Finder actions.
    pub own: Vec<ShellEntry>,
    pub anchor: Anchor,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ShellEntry {
    pub title: String,
    pub key: Option<rc_engine::Chord>,
    pub after_finder_info: bool,
}

impl ShellRequest {
    pub fn too_many(&self) -> bool {
        self.names.len() > MAX_NAMES
    }

    /// Only a local folder and direct entry names become native file URLs.
    fn paths(&self) -> Option<Vec<PathBuf>> {
        if !self.folder.is_absolute() || self.too_many() {
            return None;
        }
        if self.names.is_empty() {
            return Some(vec![self.folder.clone()]);
        }
        self.names
            .iter()
            .map(|name| {
                let mut parts = std::path::Path::new(name).components();
                match (parts.next(), parts.next()) {
                    (Some(Component::Normal(_)), None) if !name.contains('\0') => {
                        Some(self.folder.join(name))
                    }
                    _ => None,
                }
            })
            .collect()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Anchor {
    Pointer,
    Window { x: f32, y: f32 },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShellOutcome {
    Dismissed,
    Run(usize),
    #[allow(
        dead_code,
        reason = "the disabled Windows shell supplied Rename; retained for the app's existing handler"
    )]
    Rename,
    Invoked,
    Failed,
    /// A native action was selected but could not run; do not reopen a menu over its error.
    ActionFailed(String),
}

/// Native actions on the same validated local selection as the context menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShellAction {
    Reveal,
    Info,
    QuickLook,
    Share,
    OpenWith,
    Services,
}

pub fn invoke(request: ShellRequest, action: ShellAction) -> Option<Task<ShellOutcome>> {
    request.paths()?;
    Some(window::oldest().then(move |id| {
        let Some(id) = id else {
            return Task::done(ShellOutcome::Failed);
        };
        let request = request.clone();
        window::run(id, move |window| {
            native::show_action(window, request, Some(action))
        })
        .then(|result| Task::perform(result, |result| result.unwrap_or(ShellOutcome::Failed)))
    }))
}

pub fn show(request: ShellRequest) -> Option<Task<ShellOutcome>> {
    request.paths()?;
    Some(window::oldest().then(move |id| {
        let Some(id) = id else {
            return Task::done(ShellOutcome::Failed);
        };
        let request = request.clone();
        window::run(id, move |window| native::show(window, request))
            .then(|result| Task::perform(result, |result| result.unwrap_or(ShellOutcome::Failed)))
    }))
}

#[cfg(test)]
#[path = "shell_menu_tests.rs"]
mod tests;
