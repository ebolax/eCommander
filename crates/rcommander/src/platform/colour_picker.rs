//! The system's colour dialog for the Colours tab (RC-100-43).
//!
//! Windows had its own "Color" dialog (`ChooseColorW`); macOS has `NSColorPanel`, which this app
//! does not open, so there is no button and a colour is typed as `#rrggbb`. [`AVAILABLE`] is what
//! every caller tests, so a panel added later changes only this module.

use iced::Task;

/// Whether this platform has the dialog.
pub const AVAILABLE: bool = false;

/// The dialog on `initial`; none here, so nothing is chosen.
pub fn pick(initial: Option<[u8; 3]>) -> Task<Option<[u8; 3]>> {
    let _ = initial;
    Task::done(None)
}
