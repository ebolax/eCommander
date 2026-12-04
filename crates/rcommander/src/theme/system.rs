//! The system's accent colour.
//!
//! macOS: the accent chosen in System Settings (`AppleAccentColor`) while the Mac's look is on.
//! Windows kept a palette of eight shades of the user's accent in the registry and drew with the
//! first darker and the second lighter one; that half went with the platform support, so a value
//! missing or malformed falls back to [`DEFAULT_ACCENT`]. The light or dark mode itself comes from
//! iced ([`iced::system::theme`]).

use iced::Color;

use super::hex;

/// The accent for each look.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Accent {
    pub light: Color,
    pub dark: Color,
}

/// The accent of a system that names none: the blue of #0078D4.
pub const DEFAULT_ACCENT: Accent = Accent {
    light: hex(0x005FB8, 1.0),
    dark: hex(0x60CDFF, 1.0),
};

/// This user's accent; read once at the start. With the Mac's look the one chosen in System
/// Settings; without it the default (RC-100-49).
pub fn accent() -> Accent {
    if super::mac_look() {
        return mac_accent();
    }
    DEFAULT_ACCENT
}

/// The accent chosen in System Settings, Appearance (`AppleAccentColor` in the global
/// domain; missing = multicolour, which draws blue), as `controlAccentColor` is for a light and a
/// dark background.
fn mac_accent() -> Accent {
    // console-window: allow (macOS opens no console window for a spawned program)
    let chosen = std::process::Command::new("/usr/bin/defaults")
        .args(["read", "-g", "AppleAccentColor"])
        .output()
        .ok()
        .and_then(|out| String::from_utf8(out.stdout).ok())
        .and_then(|text| text.trim().parse::<i32>().ok());
    let (light, dark) = match chosen {
        Some(-1) => (0x8C8C8C, 0x989898), // graphite
        Some(0) => (0xE0383E, 0xFF5257),  // red
        Some(1) => (0xF7821B, 0xF7821B),  // orange
        Some(2) => (0xFCB827, 0xFFC600),  // yellow
        Some(3) => (0x62BA46, 0x62BA46),  // green
        Some(5) => (0x953D96, 0xA550A7),  // purple
        Some(6) => (0xF74F9E, 0xF74F9E),  // pink
        _ => (0x007AFF, 0x0A84FF),        // blue
    };
    Accent {
        light: hex(light, 1.0),
        dark: hex(dark, 1.0),
    }
}
