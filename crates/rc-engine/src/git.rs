//! Git change marks for local file lists: letters beside changed files and dots on folders.
//!
//! Git runs only when `panels.git_status` is enabled, only inside a repository, with bounded
//! output and execution time and with fsmonitor and filter drivers disabled. Branch metadata
//! and ignored entries are not requested. `panel.git_status` reports cached marks.

mod discover;
mod follow;
mod marks;
mod porcelain;
mod run;

use std::collections::BTreeMap;

use rc_vfs::VfsPath;
use serde::{Deserialize, Serialize};

pub(crate) use follow::GitDesk;
pub use porcelain::{Change, Item, PorcelainError, Status, parse as parse_porcelain};
pub use run::{MIN_VERSION, Version};

/// What git says of an entry, from the least to the most important: a folder's dot takes the
/// colour of its most important child (conflict, modified, added, renamed, untracked).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GitMark {
    /// Not tracked yet (`U`).
    Untracked,
    /// Renamed in the index (`R`).
    Renamed,
    /// Added to the index, or copied (`A`).
    Added,
    /// Changed in the index or in the folder (`M`).
    Modified,
    /// Unmerged: a conflict to resolve (`C`).
    Conflict,
}

/// A folder's git marks, as a panel showing it keeps them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GitView {
    /// The folder the marks are for.
    pub folder: VfsPath,
    /// Each entry's mark by name (in lower case where names ignore case): a file's own, a
    /// folder's own when git names it whole, else the most important of what lies below it.
    pub marks: BTreeMap<String, GitMark>,
    /// The mark of every entry when git names the folder itself whole (an untracked folder).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub whole: Option<GitMark>,
    /// Files deleted from the folder: not listed, only counted.
    #[serde(default)]
    pub deleted: usize,
    /// Names compared without their case (Windows and macOS).
    #[serde(skip)]
    pub(crate) fold_case: bool,
}

impl GitView {
    /// The mark of the entry named `name`.
    #[must_use]
    pub fn mark(&self, name: &str) -> Option<GitMark> {
        let own = if self.fold_case {
            self.marks.get(&name.to_lowercase())
        } else {
            self.marks.get(name)
        };
        own.copied().or(self.whole)
    }
}

/// Where `panels.git_status` lets git run (owner 2026-11-07: off by default).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum GitScope {
    /// Nowhere.
    #[default]
    Off,
    /// Local fixed and removable volumes.
    Local,
    /// Network drives and shares too.
    LocalNetwork,
}

impl GitScope {
    /// The scope a setting's value names; off for anything else.
    #[must_use]
    pub fn from_setting(value: &str) -> Self {
        match value {
            "local" => Self::Local,
            "local_network" => Self::LocalNetwork,
            _ => Self::Off,
        }
    }
}
