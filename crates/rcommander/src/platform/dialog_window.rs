//! A dialog in a window of its own (RC-080-15): shown after it is placed, closed or hidden, and
//! the window to the front given the keyboard it had.
//!
//! The window opens invisible, then shows and takes the keyboard. macOS keeps a window's own
//! place and its Alt-Tab entry without help: there is no owner to attach it to (what Windows'
//! `windows/dialog_window.rs` did for stacking and for a modal lock) and no hint to write (what
//! `x11_dialog.rs` did under X11, RC-080-73). Both went with the platform support.
//!
//! When it closes or hides, the window the app names takes the keyboard (`front`, chosen by
//! `app/dialog_windows/front.rs`): left to itself, the system gives it to whichever window it
//! likes, often another program's (RC-080-73).

use iced::{
    Task,
    window::{self, Mode},
};

/// Shows the dialog window `id`, opened invisible.
pub fn show<T: Send + 'static>(
    id: window::Id,
    _owner: Option<window::Id>,
    _modal: bool,
) -> Task<T> {
    shown(id)
}

/// Reveal a progress window without taking the keyboard from a pending job question.
pub fn show_unfocused<T: Send + 'static>(id: window::Id) -> Task<T> {
    window::set_mode(id, Mode::Windowed)
}

/// Closes the dialog window `id`; `front` takes the keyboard.
pub fn close<T: Send + 'static>(
    _id: window::Id,
    _owner: Option<window::Id>,
    _modal: bool,
    front: Option<window::Id>,
) -> Task<T> {
    window::close(_id).chain(focused(front))
}

/// Hides the dialog window `id` for its dialog's next opening (RC-080-23); `front` takes the
/// keyboard.
pub fn hide<T: Send + 'static>(
    id: window::Id,
    _owner: Option<window::Id>,
    _modal: bool,
    front: Option<window::Id>,
) -> Task<T> {
    window::set_mode(id, Mode::Hidden).chain(focused(front))
}

/// The window `front` takes the keyboard; nothing without one.
fn focused<T: Send + 'static>(front: Option<window::Id>) -> Task<T> {
    front.map_or_else(Task::none, window::gain_focus)
}

fn shown<T: Send + 'static>(id: window::Id) -> Task<T> {
    window::set_mode(id, Mode::Windowed).chain(window::gain_focus(id))
}

/// Whether a dialog's window can be hidden for its next opening ([`hide`]): macOS keeps a hidden
/// window off the screen, so it can.
#[must_use]
pub fn hides() -> bool {
    true
}
