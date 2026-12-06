//! File filters: Ctrl+F10 shows all files and Ctrl+F12 the files a mask matches.
//! Folders always show. Filters are kept with tabs, or shared within a panel when
//! `tabs.filter_per_tab` is off.

use rc_vfs::Entry;
use serde::{Deserialize, Serialize};

use crate::{EngineError, mask::Mask};

/// Whether each tab keeps its own file filter (Total Commander's `DirTabFilters`); off, the tabs
/// of a panel share one.
pub const FILTER_PER_TAB_KEY: &str = "tabs.filter_per_tab";

/// The longest mask a file filter takes, in characters.
pub const MAX_FILTER_MASK: usize = 1024;

/// What a panel's file filter shows.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", content = "mask", rename_all = "snake_case")]
pub enum FileFilter {
    /// Every file (Ctrl+F10).
    #[default]
    All,
    /// The files a mask line matches (Ctrl+F12): `*.txt;*.md|read*`, as Num+ takes it.
    Mask(String),
}

impl FileFilter {
    /// Whether every file shows.
    #[must_use]
    pub fn is_all(&self) -> bool {
        *self == Self::All
    }

    /// The filter as far as it can be used: a blank mask is no filter; a mask longer than
    /// [`MAX_FILTER_MASK`] characters or holding a control character is refused.
    ///
    /// # Errors
    ///
    /// [`EngineError::FilterInvalid`].
    pub fn checked(self) -> Result<Self, EngineError> {
        let Self::Mask(mask) = self else {
            return Ok(self);
        };
        let mask = mask.trim();
        if mask.is_empty() {
            return Ok(Self::All);
        }
        if mask.chars().count() > MAX_FILTER_MASK {
            return Err(EngineError::FilterInvalid {
                reason: "longer than 1024 characters",
            });
        }
        if mask.chars().any(char::is_control) {
            return Err(EngineError::FilterInvalid {
                reason: "control characters",
            });
        }
        Ok(Self::Mask(mask.to_owned()))
    }

    /// What decides entry by entry; `None` while every file shows.
    pub(crate) fn matcher(&self) -> Option<FileMatcher> {
        match self {
            Self::All => None,
            Self::Mask(mask) => Some(FileMatcher(Mask::parse(mask))),
        }
    }

    /// The filter as stored with a tab: JSON, `"null"` for all files.
    pub(crate) fn stored(&self) -> String {
        if self.is_all() {
            return "null".to_owned();
        }
        serde_json::to_string(self).unwrap_or_else(|_| "null".to_owned())
    }

    /// A stored filter read back as untrusted: one that does not read or does not pass
    /// [`FileFilter::checked`] is no filter.
    pub(crate) fn from_stored(text: &str) -> Self {
        serde_json::from_str::<Option<Self>>(text)
            .ok()
            .flatten()
            .and_then(|filter| filter.checked().ok())
            .unwrap_or_default()
    }
}

/// A file filter ready to judge entries.
#[derive(Debug, Clone)]
pub(crate) struct FileMatcher(Mask);

impl FileMatcher {
    /// Whether `entry` shows: every folder, and the files the filter takes.
    pub(crate) fn shows(&self, entry: &Entry) -> bool {
        if entry.is_dir_like() {
            return true;
        }
        // In a flat view the name carries its folders; match the file's own name.
        self.0.matches(own_name(&entry.name), false)
    }
}

/// The last part of a name that may carry folders (a flat view's `sub\file.txt`).
fn own_name(name: &str) -> &str {
    name.rsplit(['\\', '/']).next().unwrap_or(name)
}

#[cfg(test)]
#[path = "file_filter_tests.rs"]
mod tests;
