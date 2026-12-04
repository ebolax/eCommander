//! The one line the app types into a shell: a `cd` to the panel's folder (RC-040-04).
//!
//! A folder name is data, never code: whatever it holds (quotes, `;`, `&`, `|`, `$(...)`,
//! backticks, `%VAR%`) must reach the shell as the name and run nothing. A shell that offers no
//! safe quoting - fish, an unknown shell - is never typed into.

use serde::{Deserialize, Serialize};

/// How a shell reads its command line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShellSyntax {
    /// `sh`, `bash`, `zsh`, `dash`, `ksh`: single quotes, nothing inside is special.
    Posix,
}

impl ShellSyntax {
    /// The syntax of a shell profile's id; `None` for a shell the app does not type into (fish,
    /// unknown shells).
    #[must_use]
    pub fn of(shell: &str) -> Option<Self> {
        match shell {
            "sh" | "bash" | "zsh" | "dash" | "ksh" => Some(Self::Posix),
            _ => None,
        }
    }
}

/// The line that moves the shell to `path`, Enter included, or `None` when `path` cannot be
/// quoted safely. It starts with a space, which keeps it out of a history that ignores such
/// lines (bash's `ignorespace`, zsh's `HIST_IGNORE_SPACE`).
#[must_use]
pub fn cd_line(syntax: ShellSyntax, path: &str) -> Option<String> {
    if path.is_empty() || path.chars().any(char::is_control) {
        return None;
    }
    let line = match syntax {
        ShellSyntax::Posix => format!(" cd -- '{}'", path.replace('\'', r"'\''")),
    };
    Some(line + "\r")
}

#[cfg(test)]
#[path = "quote_tests.rs"]
mod tests;
