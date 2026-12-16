//! Application-modal job questions: background windows keep updating but accept no user input.

use super::{DialogWindow, own::is_input};
use crate::app::{App, Effect, Message};
use iced::{Task, window};
use std::time::Instant;

impl App {
    /// Return a background job's question to Queue even if it originally opened from the
    /// transfer form or main window. Never raise a window that is also being closed.
    pub(super) fn closing_dialog_front(&self, id: window::Id) -> Option<window::Id> {
        let books = &self.dialog_windows;
        let proposed = books.front_after(id)?;
        let front = books
            .kind_of(proposed)
            .filter(|kind| !self.windowed(*kind))
            .map_or(Some(proposed), |_| books.main());
        let modal = front
            .and_then(|id| books.kind_of(id))
            .is_some_and(|kind| kind.modal());
        let background_question = books.asked_job().map_or_else(
            || self.file_ops.jobs.foreground().is_none(),
            |job| {
                self.file_ops
                    .jobs
                    .get(job)
                    .is_none_or(|job| !job.foreground)
            },
        );
        if !modal
            && books.kind_of(id).is_some_and(DialogWindow::asks)
            && background_question
            && self.queue_window.is_some()
            && self.windowed(DialogWindow::Queue)
            && let Some(queue) = books.visible(DialogWindow::Queue)
        {
            return Some(queue);
        }
        front
    }

    /// A small question or a comparison launched by this job question is its modal child.
    pub(in crate::app) fn job_modal_window(&self) -> Option<DialogWindow> {
        let question = self.question_window()?;
        if let Some(small) = self.small_question() {
            return Some(DialogWindow::Question(small));
        }
        if self.compare.question_job == self.file_ops.jobs.asking().map(|job| job.id())
            && self.compare.diff.is_some()
            && self.windowed(DialogWindow::Compare)
        {
            return Some(DialogWindow::Compare);
        }
        Some(question)
    }

    pub(in crate::app) fn job_window_blocked(&self, id: window::Id) -> bool {
        self.job_modal_window()
            .is_some_and(|kind| self.dialog_windows.kind_of(id) != Some(kind))
    }

    pub(in crate::app) fn focus_job_modal(&self) -> Vec<Effect> {
        self.job_modal_window()
            .and_then(|kind| {
                self.dialog_windows
                    .id_of(kind)
                    .map(|id| Effect::Task(window::gain_focus(id).chain(self.opening_focus(kind))))
            })
            .into_iter()
            .collect()
    }

    /// Consume background-window keys before global handlers, recorders or tools see them.
    pub(in crate::app) fn job_modal_input(&self, message: &Message) -> Option<Vec<Effect>> {
        let kind = self.job_modal_window()?;
        let drop = matches!(
            message,
            Message::Drag(
                crate::app::drag::DragMsg::FileDropped(_)
                    | crate::app::drag::DragMsg::Settled(_)
                    | crate::app::drag::DragMsg::Landed { .. }
                    | crate::app::drag::DragMsg::Pasted(..)
            )
        );
        (drop || (is_input(message) && !self.dialog_windows.has_focus(kind)))
            .then(|| self.focus_job_modal())
    }

    pub(super) fn shown_dialog_focus(&mut self, id: window::Id) -> Vec<Effect> {
        if self.job_modal_window().is_some() {
            if self.job_window_blocked(id) {
                return self.focus_job_modal();
            }
        } else if let Some(top) = self.dialog_windows.hand_back(id, Instant::now()) {
            let focus = self
                .dialog_windows
                .kind_of(top)
                .map_or_else(Task::none, |kind| self.opening_focus(kind));
            return vec![Effect::Task(window::gain_focus(top).chain(focus))];
        }
        self.dialog_windows
            .kind_of(id)
            .filter(|kind| kind.asks())
            .map(|kind| Effect::Task(self.file_ops_focus(kind)))
            .into_iter()
            .collect()
    }
}
