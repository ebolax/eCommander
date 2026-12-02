//! The window's own title band (macOS with the Mac's look).
//!
//! With the Mac's look the system's title bar is hidden and the content reaches the top edge
//! (`startup::boot`), so the band along the top belongs to the app: there is no system title bar
//! left to double-click. This is that double-click - the left button twice on the empty band
//! zooms the window, filling the screen and going back to the size it had, as the system's title
//! bar does for every other program.
//!
//! The band is a part of the window's own column, in the height the view used to leave empty, so
//! nothing moves down and nothing lies over a menu: only the empty strip answers.

use iced::{
    Element, Length,
    widget::{container, mouse_area, space},
    window,
};

use super::{App, Effect, Message};

/// The height the view left free for the hidden title bar.
const TITLE_BAR: f32 = 30.0;
/// The spacing the window's column puts between its parts.
const SPACING: f32 = 8.0;
/// The band's own height: the free title bar's less the column's spacing under it, so the parts
/// below stand exactly where they did when the height was empty padding.
const HEIGHT: f32 = TITLE_BAR - SPACING;

/// The band along the top edge, `None` where the system still draws its own title bar - there
/// the double click is the system's and the app draws no band.
pub(super) fn band<'a>() -> Option<Element<'a, Message>> {
    crate::theme::mac_look().then(|| {
        // `mouse_area` reports only where its content is, so the space carries both sizes.
        let band = mouse_area(space().height(HEIGHT).width(Length::Fill))
            .on_double_click(Message::WindowZoom);
        container(band).width(Length::Fill).into()
    })
}

impl App {
    /// Asks the main window how it stands (`window::is_maximized`), since only it knows whether
    /// a full screen or the system's Window menu changed it; the answer turns it.
    pub(super) fn window_zoom(&mut self) -> Vec<Effect> {
        let Some(id) = self.dialog_windows.main() else {
            return Vec::new();
        };
        vec![Effect::Task(window::is_maximized(id).map(Message::WindowZoomed))]
    }

    /// Maximizes or restores the main window, the other way from how it stands.
    pub(super) fn window_zoomed(&mut self, maximized: bool) -> Vec<Effect> {
        let Some(id) = self.dialog_windows.main() else {
            return Vec::new();
        };
        vec![Effect::Task(window::maximize(id, !maximized))]
    }
}
