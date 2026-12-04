//! The character the active keyboard layout prints on a key named by where it sits (RC-100-48):
//! the menus, the palette and the settings would show `Ctrl+[Semicolon]` as Ctrl+O-umlaut on a
//! German layout and as Ctrl+; on a US one.
//!
//! Windows asked the layout of the window's thread (`windows/key_label.rs`), so a layout switched
//! while the program ran showed at the next look. macOS gives no such answer for a key named by
//! its place, so a chord keeps the US character `rc_engine::Chord::label` gives it.

/// What the active layout prints on the key `code` without modifiers - a dead key's accent
/// too.
///
/// Windows answered with `ToUnicodeEx` for a scan code (`windows/key_label.rs`); macOS gives no
/// such answer for a named key, so a key keeps the name winit reported it by.
pub fn character(_code: &str) -> Option<char> {
    None
}

