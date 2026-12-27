//! Theme file I/O runs off the UI thread. Imports are bounded by `MAX_FILE_BYTES`.
//! Built-in exports preserve the colours shown in the app.

#[cfg(test)]
#[path = "file_tests.rs"]
mod tests;

use std::{collections::BTreeMap, path::PathBuf};

use rc_engine::settings::themes::{
    ImportedTheme, MAX_FILE_BYTES, Theme, ThemeAccent, parse_file, write_file,
};
use tokio::io::AsyncReadExt as _;

use crate::theme::{
    self,
    themes::{flatten, hex_of},
};

/// NSSavePanel adds the allowed extension to this stem.
pub fn suggested_stem(theme: &Theme) -> String {
    let name = super::actions::shown_name(theme).replace(['/', ':'], "-");
    let mode = if theme.dark { "Dark" } else { "Light" };
    format!("{} {mode}", name.trim_start_matches('.'))
}

/// The theme in the file at `path`, checked whole; the code of why not otherwise.
pub async fn read(path: PathBuf) -> Result<ImportedTheme, &'static str> {
    let file = tokio::fs::File::open(&path)
        .await
        .map_err(|_| "theme_file_unreadable")?;
    let cap = u64::try_from(MAX_FILE_BYTES).unwrap_or(u64::MAX);
    let mut bytes = Vec::new();
    file.take(cap + 1)
        .read_to_end(&mut bytes)
        .await
        .map_err(|_| "theme_file_unreadable")?;
    parse_file(&bytes).map_err(|error| error.code())
}

/// `bytes` written to `path`; the path written, or the code of why not.
pub async fn write(path: PathBuf, bytes: Vec<u8>) -> Result<String, &'static str> {
    tokio::fs::write(&path, bytes)
        .await
        .map_err(|_| "theme_file_unwritable")?;
    Ok(path.to_string_lossy().into_owned())
}

/// The accent and the tokens of `theme` as an own theme keeps them: an own theme's as they are, a
/// built-in one's colours as they are seen - all but those made of the system's accent, where it
/// follows it. What Duplicate and Export write.
pub fn own_colours(theme: &Theme) -> (ThemeAccent, BTreeMap<String, String>) {
    if !theme.builtin {
        return (theme.accent.clone(), theme.tokens.clone());
    }
    let look = theme::themes::look(theme);
    let follows = theme::builtin::follows_system_accent(&theme.id);
    let accent = if follows {
        ThemeAccent::System
    } else {
        ThemeAccent::Colour(hex_of(look.accent))
    };
    (accent, flatten(look, follows))
}

/// `theme` as a file holds it; a built-in one under its catalogue name.
pub fn exported(theme: &Theme) -> Vec<u8> {
    let (accent, tokens) = own_colours(theme);
    let name = super::actions::shown_name(theme).to_owned();
    write_file(&Theme {
        name,
        accent,
        tokens,
        builtin: false,
        ..theme.clone()
    })
}
