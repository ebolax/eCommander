//! The window's size and position across restarts: followed in memory while the window moves,
//! stored after changes settle and again when it closes, read before it opens.
//!
//! Only a window that is neither maximized nor minimized is measured, so a maximized window
//! that is restored comes back to the size it had before; the maximized state itself is kept
//! as a flag. Invalid sizes and off-screen sentinel coordinates are never stored.

use std::time::{Duration, Instant};

use iced::{
    Point, Size,
    window::{self, Position},
};
use rc_db::Db;
use serde::{Deserialize, Serialize};

/// The settings key.
pub const GEOMETRY_KEY: &str = "window.geometry";

/// The size of a first start.
const DEFAULT_SIZE: Size = Size::new(1280.0, 800.0);

/// The smallest window that still shows two panels and their columns.
const MIN_SIZE: Size = Size::new(640.0, 400.0);

/// Coordinates, and sizes, beyond this are no screen's.
const FAR: f32 = 16_000.0;

const SAVE_DELAY: Duration = Duration::from_millis(500);

/// What is stored: the inner size, the position of the window's corner when known, and
/// whether it was maximized.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Geometry {
    pub width: f32,
    pub height: f32,
    #[serde(default)]
    pub position: Option<(f32, f32)>,
    #[serde(default)]
    pub maximized: bool,
}

impl Default for Geometry {
    fn default() -> Self {
        Self {
            width: DEFAULT_SIZE.width,
            height: DEFAULT_SIZE.height,
            position: None,
            maximized: false,
        }
    }
}

impl Geometry {
    /// A stored value made safe to open: at least the smallest size and no larger than a screen
    /// can be (RC-080-44), a position only where a screen can be. `None` for a size that is no
    /// number.
    #[must_use]
    pub fn sanitized(self) -> Option<Self> {
        self.sanitized_for(MIN_SIZE)
    }

    /// Dialogs use their own content limits instead of the main window's two-panel minimum.
    pub(super) fn sanitized_for(self, minimum: Size) -> Option<Self> {
        if !self.width.is_finite() || !self.height.is_finite() {
            return None;
        }
        Some(Self {
            width: self.width.clamp(minimum.width, FAR),
            height: self.height.clamp(minimum.height, FAR),
            position: self.position.filter(|&(x, y)| on_screen(x, y)),
            maximized: self.maximized,
        })
    }

    /// The window's settings for this geometry; centred when there is no position.
    pub fn window_settings(self) -> window::Settings {
        window::Settings {
            size: Size::new(self.width, self.height),
            position: self.position.map_or(Position::Centered, |(x, y)| {
                Position::Specific(Point::new(x, y))
            }),
            maximized: self.maximized,
            min_size: Some(MIN_SIZE),
            ..window::Settings::default()
        }
    }
}

fn on_screen(x: f32, y: f32) -> bool {
    x.is_finite() && y.is_finite() && x.abs() < FAR && y.abs() < FAR
}

/// A report of the window.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum WindowChange {
    Moved(Point),
    Resized(Size),
}

/// The geometry as the window last reported it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WindowState {
    geometry: Geometry,
    save_deadline: Option<Instant>,
}

impl WindowState {
    /// Starts from what was stored, or from the first-start size.
    pub fn new(stored: Option<Geometry>) -> Self {
        Self {
            geometry: stored.and_then(Geometry::sanitized).unwrap_or_default(),
            save_deadline: None,
        }
    }

    /// Track a dialog without enlarging it to the main window's minimum size.
    pub(super) fn for_dialog(geometry: Geometry, minimum: Size) -> Self {
        Self {
            geometry: geometry.sanitized_for(minimum).unwrap_or_default(),
            save_deadline: None,
        }
    }

    /// The window moved or changed size; `maximized` is its state at that moment.
    pub fn observe(&mut self, change: WindowChange, maximized: bool) {
        self.observe_at(change, maximized, Instant::now());
    }

    fn observe_at(&mut self, change: WindowChange, maximized: bool, now: Instant) {
        let previous = self.geometry;
        self.geometry.maximized = maximized;
        if !maximized {
            match change {
                WindowChange::Moved(at) if on_screen(at.x, at.y) => {
                    self.geometry.position = Some((at.x, at.y));
                }
                // A minimized window reports a size of nothing.
                WindowChange::Resized(size)
                    if size.width.is_finite()
                        && size.height.is_finite()
                        && size.width >= 1.0
                        && size.height >= 1.0 =>
                {
                    self.geometry.width = size.width;
                    self.geometry.height = size.height;
                }
                WindowChange::Moved(_) | WindowChange::Resized(_) => {}
            }
        }
        if self.geometry != previous {
            let deadline = now + SAVE_DELAY;
            // The deadline also identifies the subscription and rejects stale callbacks.
            // Consecutive clock reads can share a tick; still give each change a new key.
            self.save_deadline = Some(
                self.save_deadline
                    .map_or(deadline, |old| deadline.max(old + Duration::from_nanos(1))),
            );
        }
    }

    fn take_save(&mut self, deadline: Instant) -> Option<Geometry> {
        if self.save_deadline != Some(deadline) {
            return None;
        }
        self.save_deadline = None;
        Some(self.geometry)
    }

    pub fn geometry(&self) -> Geometry {
        self.geometry
    }
}

/// The stored geometry; `None` when there is none or it does not read.
pub async fn load(db: &Db) -> Option<Geometry> {
    db.get::<Geometry>(GEOMETRY_KEY).await.ok().flatten()
}

/// Stores `geometry`.
///
/// # Errors
///
/// The database write fails.
pub async fn save(db: &Db, geometry: Geometry) -> rc_db::Result<()> {
    db.set(GEOMETRY_KEY, &geometry).await
}

impl super::App {
    pub(super) fn window_geometry_subscription(&self) -> iced::Subscription<super::Message> {
        let Some(deadline) = self.window.save_deadline.filter(|_| self.db.is_some()) else {
            return iced::Subscription::none();
        };
        iced::Subscription::run_with(deadline, |deadline| {
            let deadline = *deadline;
            iced::futures::stream::once(async move {
                tokio::time::sleep_until(deadline.into()).await;
                super::Message::SaveWindowGeometry(deadline)
            })
        })
    }

    pub(super) fn save_window_geometry(&mut self, deadline: Instant) -> Vec<super::Effect> {
        let Some(geometry) = self.window.take_save(deadline) else {
            return Vec::new();
        };
        let Some(db) = self.db.clone() else {
            return Vec::new();
        };
        vec![super::Effect::Task(
            iced::Task::future(async move {
                if let Err(error) = save(&db, geometry).await {
                    tracing::warn!(%error, "the window's geometry was not stored");
                }
            })
            .discard(),
        )]
    }
}

#[cfg(test)]
#[path = "window_state_tests.rs"]
mod tests;
