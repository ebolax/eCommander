//! The look and its colour themes (RC-100-50): `appearance.theme` - the system's, light or dark -
//! decides which mode is in force; `appearance.theme_light` and `appearance.theme_dark` name the
//! theme of each, a built-in or an own one's id (`settings/themes.rs`). A setting that names no
//! theme of its mode draws with Fluent, with a warning. None is protected: a theme changes what
//! the person sees, never what is worked on.

use super::{SettingKind, SettingPage, SettingSpec, choices};

/// The interface language is read before building the native menus.
pub const LANGUAGE_KEY: &str = "appearance.language";

pub(super) const LANGUAGE: SettingSpec = SettingSpec {
    key: LANGUAGE_KEY,
    page: SettingPage::Appearance,
    kind: SettingKind::Choice {
        choices: choices::LANGUAGES,
        default: "en",
    },
    label: "setting.appearance.language",
    help: "setting.appearance.language.help",
    protected: false,
    restart: true,
};

/// The light and dark look: the system's, light or dark.
pub const THEME_KEY: &str = "appearance.theme";
/// The theme of the light mode.
pub const THEME_LIGHT_KEY: &str = "appearance.theme_light";
/// The theme of the dark mode.
pub const THEME_DARK_KEY: &str = "appearance.theme_dark";

pub(super) const THEME: SettingSpec = SettingSpec {
    key: THEME_KEY,
    page: SettingPage::Appearance,
    kind: SettingKind::Choice {
        choices: choices::THEMES,
        default: "system",
    },
    label: "setting.appearance.theme",
    help: "setting.appearance.theme.help",
    protected: false,
    restart: false,
};

pub(super) const THEME_LIGHT: SettingSpec = SettingSpec {
    key: THEME_LIGHT_KEY,
    page: SettingPage::Appearance,
    kind: SettingKind::Theme {
        default: "fluent-light",
    },
    label: "setting.appearance.theme_light",
    help: "setting.appearance.theme_light.help",
    protected: false,
    restart: false,
};

pub(super) const THEME_DARK: SettingSpec = SettingSpec {
    key: THEME_DARK_KEY,
    page: SettingPage::Appearance,
    kind: SettingKind::Theme {
        default: "fluent-dark",
    },
    label: "setting.appearance.theme_dark",
    help: "setting.appearance.theme_dark.help",
    protected: false,
    restart: false,
};
