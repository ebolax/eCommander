//! Keep the file-panel Escape preference in step with the supported settings edits.

use iced::Task;
use rc_engine::settings::{ESCAPE_DESELECT_KEY, stored_bool};

use crate::app::{App, Message};

impl App {
    pub(in crate::app) fn escape_selection_task(&self) -> Task<Message> {
        let Some(db) = self.db.clone() else {
            return Task::none();
        };
        Task::perform(
            async move { stored_bool(&db, ESCAPE_DESELECT_KEY).await },
            Message::EscapeDeselectsAll,
        )
    }
}

#[cfg(test)]
#[path = "escape_tests.rs"]
mod tests;
