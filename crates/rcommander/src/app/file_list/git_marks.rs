//! Git change letters, folder dots, custom-column values and the deleted-file count.

use iced::{Color, Element};
use rc_engine::git::{GitMark, GitView};

use super::rows::cell;
use crate::{
    app::Message,
    i18n::t,
    theme::{self, Tokens},
};

/// The letter of a file's Git mark.
pub(super) fn letter(mark: GitMark) -> &'static str {
    match mark {
        GitMark::Modified => t!("git.letter.modified"),
        GitMark::Added => t!("git.letter.added"),
        GitMark::Untracked => t!("git.letter.untracked"),
        GitMark::Renamed => t!("git.letter.renamed"),
        GitMark::Conflict => t!("git.letter.conflict"),
    }
}

/// The colour of `mark`: a conflict as an error, a change as a warning, something new as a
/// success, a rename in the accent.
pub(super) fn colour(mark: GitMark, tokens: &Tokens) -> Color {
    match mark {
        GitMark::Conflict => tokens.status.danger,
        GitMark::Modified => tokens.status.warning,
        GitMark::Added | GitMark::Untracked => tokens.status.success,
        GitMark::Renamed => tokens.accent,
    }
}

/// What stands at the right edge of an entry's name cell for `mark`: a file's letter, a
/// `folder`'s dot; nothing without a mark.
pub(super) fn badge(
    mark: Option<GitMark>,
    folder: bool,
    tokens: &Tokens,
) -> Option<(&'static str, Color)> {
    let mark = mark?;
    let symbol = if folder {
        t!("git.folder_dot")
    } else {
        letter(mark)
    };
    Some((symbol, colour(mark, tokens)))
}

/// The git status as a column set's `git` column says it; empty without a mark.
pub(super) fn word(mark: Option<GitMark>) -> &'static str {
    match mark {
        None => "",
        Some(GitMark::Modified) => t!("git.modified"),
        Some(GitMark::Added) => t!("git.added"),
        Some(GitMark::Untracked) => t!("git.untracked"),
        Some(GitMark::Renamed) => t!("git.renamed"),
        Some(GitMark::Conflict) => t!("git.conflict"),
    }
}

/// The number of files deleted from the panel's folder, when nonzero.
pub(super) fn status_part<'a>(
    git: Option<&GitView>,
    tokens: &'static Tokens,
) -> Option<Element<'a, Message>> {
    let git = git?;
    if git.deleted == 0 {
        return None;
    }
    let count = crate::format::count(git.deleted as u64);
    Some(
        cell(t!("git.deleted", count = count), theme::UI_FONT)
            .size(theme::STATUS_SIZE)
            .color(tokens.text_secondary)
            .into(),
    )
}
