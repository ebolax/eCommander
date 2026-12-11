//! The file operations in windows of their own (RC-080-23, stage 2; owner 2026-10-19): the
//! dialogs of F5, F6 and Shift+F5 (`Transfer`), F7 and Shift+F4 (`NewItem`), F8 and Shift+F8
//! (`Delete`), a job's conflict and error questions (`Conflict`, `JobError`) and the progress
//! window (`Progress`). Job questions are modal and replace the visible progress window.
//! A modal job question hides the progress window until answered; the job and its progress
//! stay tracked throughout. The foreground progress window returns when the operation resumes.
//! What each window draws is `file_ops/window.rs`.
//!
//! The keys: a file operation's window has them before the other dialogs while no other modal
//! dialog's window has the keyboard ([`App::file_ops_first`]); of its windows the question has
//! them but while the dialog's or the progress window has the keyboard
//! ([`App::job_question_has_keys`]). So Escape, F10 and the title bar's X do what Escape does in
//! that window: in the question's they cancel the question, in the dialog's they close the
//! dialog, in the progress window they send the job to the background.

use rc_engine::Question;

use super::{DialogWindow, own::is_input};
use crate::app::{App, Message, file_ops::dialog_window};

impl App {
    /// The file operations' windows the state shows while `appearance.dialog_windows` is on, the
    /// question first: a job's conflict or error, the open dialog, the progress window of the job
    /// in the foreground - an archive's password is a small question's window over it
    /// (`questions.rs`).
    pub(super) fn file_ops_windows(&self) -> Vec<DialogWindow> {
        if !self.dialog_windows.own {
            return Vec::new();
        }
        let ops = &self.file_ops;
        let mut open: Vec<DialogWindow> = self.question_window().into_iter().collect();
        open.extend(
            ops.dialog
                .as_ref()
                .and_then(|dialog| dialog_window(dialog.kind)),
        );
        // Only the question's own progress window makes way; other operations stay visible.
        let asking_progress = self
            .question_window()
            .and_then(|_| ops.jobs.asking())
            .filter(|job| job.foreground)
            .map(|job| job.progress_id);
        open.extend(
            ops.jobs
                .foreground_jobs()
                .filter(|job| Some(job.progress_id) != asking_progress)
                .map(|job| DialogWindow::Progress(job.progress_id)),
        );
        open
    }

    /// The window of the question a job asks, while the file operations have windows of their
    /// own; an archive's password is a small question's (`questions.rs`).
    pub(in crate::app) fn question_window(&self) -> Option<DialogWindow> {
        if !self.dialog_windows.own {
            return None;
        }
        match self.file_ops.jobs.asking()?.snapshot.question.as_ref()? {
            Question::Conflict { .. } => Some(DialogWindow::Conflict),
            Question::Error(_) => Some(DialogWindow::JobError),
            Question::Password { .. } => None,
        }
    }

    /// Whether keyboard input belongs to a file-operation window or its in-window card.
    pub(in crate::app) fn file_ops_have_keys(&self) -> bool {
        !self.dialog_windows.own
            || self
                .dialog_windows
                .focused_kind()
                .is_some_and(DialogWindow::file_ops)
    }

    /// A modeless progress window does not block new commands in the main panels.
    pub(in crate::app) fn file_ops_blocks_panel(&self) -> bool {
        self.file_ops.dialog.is_some()
            || self.file_ops.jobs.asking().is_some()
            || (!self.dialog_windows.own && self.file_ops.jobs.foreground().is_some())
    }

    /// Keyboard actions always address the operation belonging to the focused window.
    pub(in crate::app) fn progress_job_with_keys(&self) -> Option<rc_engine::JobId> {
        if !self.dialog_windows.own {
            return self.file_ops.jobs.foreground().map(|job| job.id());
        }
        let DialogWindow::Progress(id) = self.dialog_windows.focused_kind()? else {
            return None;
        };
        self.file_ops.jobs.progress_job(id).map(|job| job.id())
    }

    /// A file-operation window takes input first only while the user has focused it.
    pub(in crate::app) fn file_ops_first(&self, message: &Message) -> bool {
        is_input(message) && self.dialog_windows.own && self.file_ops_have_keys()
    }

    /// Job questions take keys only in their focused window, or as the main window's card.
    pub(in crate::app) fn job_question_has_keys(&self) -> bool {
        self.question_window()
            .is_none_or(|kind| self.dialog_windows.has_focus(kind))
    }
}
