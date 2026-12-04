//! The Mac's own way (RC-100-49): whether eCommander looks like
//! a Mac app - macOS's greys and accent, San Francisco and Menlo, the transparent title bar - or
//! like it does on Windows and Linux. On by default and without effect on other systems.
//! The look is chosen at the start (the colours and the window's title bar are made once).
//! Not protected: it loosens no permission.

use super::{SettingKind, SettingPage, SettingSpec};

/// Whether macOS draws with the Mac's colours, fonts and title bar; off, the Fluent look.
pub const MACOS_LOOK_KEY: &str = "appearance.macos_look";

pub(super) const MACOS_LOOK: SettingSpec = SettingSpec {
    key: MACOS_LOOK_KEY,
    page: SettingPage::Appearance,
    kind: SettingKind::Bool { default: true },
    label: "setting.appearance.macos_look",
    help: "setting.appearance.macos_look.help",
    protected: false,
    restart: true,
};
