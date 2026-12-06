//! Commands > Load list file asks for the file, then dispatches to the active panel.

use std::path::PathBuf;

use rc_engine::Command;

use super::PaletteMsg;
use crate::app::{
    App, Effect, Message,
    browse::{BrowseMsg, PathField},
};

/// A menu entry that asks before its command runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListDialog {
    LoadList,
}

/// What the dialogs answer.
#[derive(Debug, Clone)]
pub enum ListsMsg {
    /// A file was chosen for `dialog`.
    Picked(ListDialog, PathBuf),
}

/// The message a chosen `path` sends for `dialog`.
pub fn picked(dialog: ListDialog, path: String) -> Message {
    Message::Palette(PaletteMsg::Lists(ListsMsg::Picked(
        dialog,
        PathBuf::from(path),
    )))
}

/// The command `dialog` runs with the file `path`, for the active panel.
fn command(dialog: ListDialog, path: PathBuf) -> Option<Command> {
    let path = path.into_os_string().into_string().ok()?;
    match dialog {
        ListDialog::LoadList => Some(Command::LoadList { panel: None, path }),
    }
}

impl App {
    /// Open the file dialog for a list-file menu action.
    pub(in crate::app) fn open_list_dialog(&mut self, dialog: ListDialog) -> Vec<Effect> {
        let field = match dialog {
            ListDialog::LoadList => PathField::ListFile,
        };
        self.apply(Message::Browse(BrowseMsg::Open(field, String::new())))
    }

    pub(in crate::app) fn on_lists(&mut self, message: ListsMsg) -> Vec<Effect> {
        let command = match message {
            ListsMsg::Picked(dialog, path) => command(dialog, path),
        };
        command
            .map(|command| Effect::Dispatch(self.active, vec![command]))
            .into_iter()
            .collect()
    }
}
