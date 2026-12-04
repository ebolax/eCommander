//! Dark popup menus (RC-080-18, owner's decision 2026-10-18).
//!
//! Windows drew the menus that drop from the menu bar, and the Explorer's context menu, itself -
//! light unless a program asked through uxtheme's undocumented `SetPreferredAppMode` (ordinal 135)
//! and then `FlushMenuThemes` (ordinal 136), which is how Explorer and Windows Terminal get dark
//! menus. Undocumented meant a Windows update could move or drop those ordinals, so the calls were
//! guarded by the build number (`windows/popup_menus.rs`).
//!
//! macOS draws those menus as part of the system's appearance and iced's own popups follow the
//! app's theme, so there is nothing to tell: [`follow`] does nothing and the Windows-side helpers
//! went with the platform support.

use iced::{Task, window};

/// Keeps the popup menus in step with the app's look; nothing to do here.
pub fn follow(_id: window::Id, _dark: bool) -> Task<()> {
    Task::none()
}
