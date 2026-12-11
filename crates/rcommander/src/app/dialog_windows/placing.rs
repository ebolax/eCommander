//! Where a dialog's window opens (RC-080-15): the place each was left, read before the main
//! window opens, and the settings of a new window at it - the app's icon, invisible until placed
//! and owned, the dialogs' window class, no file drops.

use iced::{
    Point, Size,
    window::{self, Position},
};
use rc_db::Db;

use super::DialogWindow;
use crate::app::{settings, window_state::Geometry};

/// Where each dialog window was left, read before the main window opens.
pub async fn load(db: &Db) -> Vec<(DialogWindow, Geometry)> {
    let mut stored = Vec::new();
    for kind in DialogWindow::ALL {
        let geometry = db.get::<Geometry>(kind.key()).await.ok().flatten();
        if let Some(mut geometry) = geometry.and_then(|value| value.sanitized_for(kind.min_size()))
        {
            // Recover delete prompts enlarged by the former main-window minimum as well.
            if kind == DialogWindow::Delete && matches!(geometry.height, 240.0 | 400.0) {
                geometry.height = kind.default_size().height;
            }
            if matches!(kind, DialogWindow::Progress(_)) && matches!(geometry.height, 280.0 | 400.0)
            {
                geometry.height = kind.default_size().height;
            }
            stored.push((kind, geometry));
        }
    }
    stored
}

#[cfg(test)]
#[path = "placing_tests.rs"]
mod tests;

/// The window of `kind` at `geometry`: the app's icon, invisible until it is placed
/// (`platform::dialog_window::show`) and closed by the app, not by iced.
pub(super) fn dialog_settings(kind: DialogWindow, geometry: Geometry) -> window::Settings {
    let position = geometry.position.map_or(Position::Centered, |(x, y)| {
        Position::Specific(Point::new(x, y))
    });
    window::Settings {
        size: Size::new(geometry.width, geometry.height),
        position,
        maximized: geometry.maximized,
        min_size: Some(kind.min_size()),
        visible: false,
        icon: settings::window_icon(),
        exit_on_close_request: false,
        ..window::Settings::default()
    }
}
