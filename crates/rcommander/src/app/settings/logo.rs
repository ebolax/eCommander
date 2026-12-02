//! The window icon, compiled in from `resources/brand/`.

use ::image::{ImageFormat, RgbaImage};
use iced::window::{Icon, icon};

const ICON_PNG: &[u8] = include_bytes!("../../../resources/brand/eCommander-icon.png");

/// The window's icon for the title bar, Alt+Tab and the Dock.
pub fn window_icon() -> Option<Icon> {
    let rgba = decode(ICON_PNG)?;
    let (width, height) = rgba.dimensions();
    icon::from_rgba(rgba.into_raw(), width, height).ok()
}

fn decode(png: &[u8]) -> Option<RgbaImage> {
    ::image::load_from_memory_with_format(png, ImageFormat::Png)
        .ok()
        .map(|picture| picture.into_rgba8())
}
