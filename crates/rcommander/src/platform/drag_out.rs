//! Native file dragging (RC-080-01). AppKit owns the session, drag images and cancellation;
//! drops back into our window still go through the app's existing operations queue.

use std::path::PathBuf;

use iced::{Task, window};

mod native;

pub const AVAILABLE: bool = true;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DragOutcome {
    /// The session finished or was cancelled; refresh in case the destination changed files.
    Ended,
    /// The button was released before the session could start.
    NotHeld,
    /// AppKit could not start the session.
    Failed,
}

/// Position in the content view, normalized from the top left, independent of Retina scale.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pointer {
    pub across: f32,
    pub down: f32,
    pub shift: bool,
}

/// Start on Iced's event-loop thread and await AppKit's completion without blocking that thread.
pub fn start(paths: Vec<PathBuf>) -> Option<Task<DragOutcome>> {
    Some(window::oldest().then(move |id| {
        let Some(id) = id else {
            return Task::done(DragOutcome::Failed);
        };
        let paths = paths.clone();
        window::run(id, move |window| native::start(window, paths)).then(|started| match started {
            Ok(ended) => Task::perform(ended, |result| result.unwrap_or(DragOutcome::Failed)),
            Err(outcome) => Task::done(outcome),
        })
    }))
}

/// Read the native pointer because Iced does not receive cursor motion during an AppKit drag.
pub fn pointer() -> Task<Option<Pointer>> {
    window::oldest().then(|id| match id {
        Some(id) => window::run(id, native::pointer),
        None => Task::done(None),
    })
}
