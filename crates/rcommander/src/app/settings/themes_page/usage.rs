//! Where a theme is used (RC-110-09): the environments the Themes tab's pick lists assign - the
//! window's light and dark mode - as the draft has them, and what using a theme for one of them
//! edits. A theme fits its own mode only, as the pick lists offer it. Pure, tested
//! without a window; the row's tags and the row's context menu (`menu.rs`) read it.

use rc_engine::settings::{
    THEME_DARK_KEY, THEME_LIGHT_KEY,
    themes::{Theme, ThemesState},
};

use crate::{
    app::settings::draft::{Draft, Field},
    i18n::t,
};

/// An environment a theme is assigned to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Environment {
    /// The window's light or dark mode.
    Mode { dark: bool },
}

impl Environment {
    /// The tag of the environment in a theme's row.
    pub fn tag(&self) -> String {
        match self {
            Self::Mode { dark: false } => t!("settings.themes.used_light").to_owned(),
            Self::Mode { dark: true } => t!("settings.themes.used_dark").to_owned(),
        }
    }

    /// The label of the context menu's entry that uses a theme for the environment.
    pub fn use_label(&self) -> String {
        match self {
            Self::Mode { dark: false } => t!("settings.themes.menu.use_light").to_owned(),
            Self::Mode { dark: true } => t!("settings.themes.menu.use_dark").to_owned(),
        }
    }
}

/// The theme the draft names for the light or the `dark` mode; the one in force where it names
/// none (or one that is gone).
pub(super) fn mode_theme<'a>(draft: &'a Draft, state: &'a ThemesState, dark: bool) -> &'a str {
    let key = if dark {
        THEME_DARK_KEY
    } else {
        THEME_LIGHT_KEY
    };
    match draft.field(key) {
        Some(Field::Text(text)) if state.theme(text).is_some() => text.as_str(),
        _ => state.chosen[usize::from(dark)].as_str(),
    }
}

/// The environments `theme` can be used for: its own mode.
pub(super) fn offered(theme: &Theme) -> Vec<Environment> {
    vec![Environment::Mode { dark: theme.dark }]
}

/// Whether the draft uses the theme `id` for `environment`.
pub(super) fn uses(
    environment: &Environment,
    id: &str,
    draft: &Draft,
    state: &ThemesState,
) -> bool {
    match environment {
        Environment::Mode { dark } => mode_theme(draft, state, *dark) == id,
    }
}

/// The environments that use `theme` as the draft stands: its mode, when the mode draws with it.
pub(super) fn used_by(theme: &Theme, draft: &Draft, state: &ThemesState) -> Vec<Environment> {
    let dark = theme.dark;
    let mut used = Vec::new();
    if mode_theme(draft, state, dark) == theme.id {
        used.push(Environment::Mode { dark });
    }
    used
}

/// What using the theme `id` for `environment` edits: the setting's key and its new text, as the
/// environment's pick list writes it.
pub(super) fn assign(environment: &Environment, id: &str) -> (&'static str, String) {
    match environment {
        Environment::Mode { dark: false } => (THEME_LIGHT_KEY, id.to_owned()),
        Environment::Mode { dark: true } => (THEME_DARK_KEY, id.to_owned()),
    }
}
