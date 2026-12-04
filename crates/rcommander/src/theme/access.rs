//! The accessibility settings the window follows (RC-110-79): a high-contrast look, whose system
//! colours replace every look while it is on ([`contrast_look`], the built-in High contrast theme
//! with them laid over it), and a text size that scales the whole interface ([`text_scale`,
//! iced's scale factor]).
//!
//! Windows kept both in the registry and told the app when they changed, so the start read them
//! before the window opened ([`super::init`]) and [`read`] was polled from then on. macOS exposes
//! neither to a program that does not use AppKit: iced reports the system's light or dark theme,
//! and the person's text size is a setting of this app (`appearance.text_zoom`). [`read`]
//! therefore answers the neutral one and nothing is polled; the machinery stays because a
//! macOS reader of `AXContrast`/`AXLargeText` would fill exactly these calls in.

use std::sync::{
    Mutex, RwLock,
    atomic::{AtomicU32, Ordering},
};

use super::{Tokens, builtin};
use crate::recover::{LockOrRecover as _, RwLockOrRecover as _};

/// The text sizes the interface scales by, 100 to 225 %.
const MIN_SCALE: f32 = 1.0;
const MAX_SCALE: f32 = 2.25;

/// The colours of Windows' high-contrast theme (`GetSysColor`), each `0xRRGGBB`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SystemColours {
    /// `COLOR_WINDOW`: every background.
    pub window: u32,
    /// `COLOR_WINDOWTEXT`: the text and the lines.
    pub window_text: u32,
    /// `COLOR_HIGHLIGHT`: the active panel's cursor row.
    pub highlight: u32,
    /// `COLOR_HIGHLIGHTTEXT`: the text of a cursor row.
    pub highlight_text: u32,
    /// `COLOR_HOTLIGHT`, a link's colour: the accent and a marked name.
    pub hot_light: u32,
    /// `COLOR_GRAYTEXT`: the inactive panel's cursor row.
    pub gray_text: u32,
}

/// What the system asks of the window.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Access {
    /// The high-contrast theme's colours while one is on.
    pub contrast: Option<SystemColours>,
    /// The text size as a factor, 1 to 2.25.
    pub text_scale: f32,
}

/// The settings as the system has them now.
///
/// Windows kept a high-contrast palette and a `TextScaleFactor` in the registry; macOS' contrast
/// comes through iced's own theme and its text size through the fonts, so there is nothing to
/// read here and the app's own settings stand.
#[must_use]
pub fn read() -> Access {
    Access {
        contrast: None,
        text_scale: MIN_SCALE,
    }
}

/// The scale in force, as `f32` bits; 1 until [`apply`] stores another.
static SCALE: AtomicU32 = AtomicU32::new(MIN_SCALE.to_bits());
/// The high-contrast colours in force and their look.
static CONTRAST: RwLock<Option<(SystemColours, &'static Tokens)>> = RwLock::new(None);
/// Every high-contrast look made in this run: a theme switched back to takes the one made then.
static MADE: Mutex<Vec<(SystemColours, &'static Tokens)>> = Mutex::new(Vec::new());

/// `access` from now on; whether anything changed.
pub fn apply(access: Access) -> bool {
    let scale = access.text_scale.clamp(MIN_SCALE, MAX_SCALE);
    let scaled = SCALE.swap(scale.to_bits(), Ordering::Relaxed) != scale.to_bits();
    let mut current = CONTRAST.write_or_recover("access.contrast");
    let was = current.as_ref().map(|(colours, _)| *colours);
    if was == access.contrast {
        return scaled;
    }
    *current = access.contrast.map(|colours| (colours, look(colours)));
    true
}

/// The look of the high-contrast `colours`: the one made before for them, or a new one kept for
/// the rest of the run.
fn look(colours: SystemColours) -> &'static Tokens {
    let mut made = MADE.lock_or_recover("access.made");
    if let Some((_, tokens)) = made.iter().find(|(was, _)| *was == colours) {
        return tokens;
    }
    let tokens: &'static Tokens = Box::leak(Box::new(builtin::system_high_contrast(&colours)));
    made.push((colours, tokens));
    tokens
}

/// The scale the interface draws with.
#[must_use]
pub fn text_scale() -> f32 {
    f32::from_bits(SCALE.load(Ordering::Relaxed))
}

/// The look every part of the window draws with while a high-contrast look is on; `None`
/// while it is off.
#[must_use]
pub fn contrast_look() -> Option<&'static Tokens> {
    CONTRAST
        .read_or_recover("access.contrast")
        .as_ref()
        .map(|(_, tokens)| *tokens)
}


