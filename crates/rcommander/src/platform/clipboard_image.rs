//! The clipboard's image as a PNG (RC-040-08), for the terminal, which carries text only: the
//! picture is written to a file and its path is pasted.
//!
//! Windows kept a screenshot as a device-independent bitmap (`CF_DIB`) and this module turned it
//! into a PNG. macOS holds a picture as a TIFF or a file URL on the pasteboard, which the app
//! does not read - only file lists come off the pasteboard here
//! ([`clipboard_files`](super::clipboard_files)) - so [`read_png`] has no reader and the dialog
//! says so.

use iced::Task;

/// The PNG of the image on the clipboard; `None`, since there is nothing to read here. The
/// terminal's "paste image" says so instead of placing a file.
pub fn read_png() -> Option<Task<Option<Vec<u8>>>> {
    None
}
