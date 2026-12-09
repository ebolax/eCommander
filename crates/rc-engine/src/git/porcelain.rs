//! Read NUL-delimited `git status --porcelain=v2` change records. Paths are relative to the
//! repository root; a directory named whole ends in `/`. Unsupported records are skipped,
//! including branch headers and ignored entries, which the status call does not request.

use super::GitMark;

/// What a record says of its path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    /// A mark the file list shows.
    Mark(GitMark),
    /// Deleted: gone from the folder, only counted.
    Deleted,
}

/// One path git reports.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    /// Relative to the repository's root, `/`-separated; a folder named whole ends with `/`.
    pub path: String,
    pub change: Change,
}

/// What one run of `git status` said.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Status {
    pub items: Vec<Item>,
}

/// Why an answer could not be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum PorcelainError {
    /// The answer does not end with a NUL: it was cut off.
    #[error("the answer ends inside a record")]
    Truncated,
    /// Two NULs in a row, or a record without its type.
    #[error("an empty record")]
    Empty,
    /// A record lacks a field, or a field is not what its place says.
    #[error("a record of type {kind:?} is malformed")]
    Malformed { kind: char },
    /// A rename record is not followed by the path it came from.
    #[error("a rename record lacks the path it came from")]
    NoOrigin,
}

/// The answer `bytes` read; an empty answer is a clean folder on an unborn branch.
///
/// # Errors
///
/// The answer is cut off or a record is malformed ([`PorcelainError`]).
pub fn parse(bytes: &[u8]) -> Result<Status, PorcelainError> {
    let mut status = Status::default();
    if bytes.is_empty() {
        return Ok(status);
    }
    let body = bytes.strip_suffix(&[0]).ok_or(PorcelainError::Truncated)?;
    let mut records = body.split(|byte| *byte == 0);
    while let Some(record) = records.next() {
        let text = String::from_utf8_lossy(record);
        let mut chars = text.chars();
        let (Some(kind), Some(' ')) = (chars.next(), chars.next()) else {
            return Err(PorcelainError::Empty);
        };
        let rest = chars.as_str();
        match kind {
            '1' => {
                let fields = fields(rest, 8, kind)?;
                status
                    .items
                    .push(item(fields[7], changed(fields[0], kind)?)?);
            }
            '2' => {
                let fields = fields(rest, 9, kind)?;
                // The path it came from follows as a record of its own; only the new path shows.
                records.next().ok_or(PorcelainError::NoOrigin)?;
                status
                    .items
                    .push(item(fields[8], changed(fields[0], kind)?)?);
            }
            'u' => {
                let fields = fields(rest, 10, kind)?;
                status
                    .items
                    .push(item(fields[9], Change::Mark(GitMark::Conflict))?);
            }
            '?' => status
                .items
                .push(item(rest, Change::Mark(GitMark::Untracked))?),
            _ => {}
        }
    }
    Ok(status)
}

/// The `count` space-separated fields of a record's `rest`, the last one taking the remainder
/// (a path may hold spaces).
fn fields(rest: &str, count: usize, kind: char) -> Result<Vec<&str>, PorcelainError> {
    let fields: Vec<&str> = rest.splitn(count, ' ').collect();
    if fields.len() == count {
        Ok(fields)
    } else {
        Err(PorcelainError::Malformed { kind })
    }
}

fn item(path: &str, change: Change) -> Result<Item, PorcelainError> {
    if path.is_empty() {
        return Err(PorcelainError::Empty);
    }
    Ok(Item {
        path: path.to_owned(),
        change,
    })
}

/// The change of a `1` or `2` record from its `XY`: the index's state, then the folder's. A file
/// deleted in either is gone from the folder; otherwise the more important of the two marks.
fn changed(xy: &str, kind: char) -> Result<Change, PorcelainError> {
    let mut chars = xy.chars();
    let (Some(index), Some(tree), None) = (chars.next(), chars.next(), chars.next()) else {
        return Err(PorcelainError::Malformed { kind });
    };
    if tree == 'D' || (index == 'D' && tree == '.') {
        return Ok(Change::Deleted);
    }
    let staged = match index {
        'M' | 'T' => Some(GitMark::Modified),
        'A' | 'C' => Some(GitMark::Added),
        'R' => Some(GitMark::Renamed),
        'U' => Some(GitMark::Conflict),
        _ => None,
    };
    let unstaged = match tree {
        'M' | 'T' => Some(GitMark::Modified),
        'A' => Some(GitMark::Added),
        'U' => Some(GitMark::Conflict),
        _ => None,
    };
    Ok(Change::Mark(
        staged.max(unstaged).unwrap_or(GitMark::Modified),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn change_records_keep_marks_paths_and_deletions() {
        let status = parse(include_bytes!(
            "../../tests/fixtures/git_porcelain/changes.bin"
        ))
        .unwrap();
        assert_eq!(status.items.len(), 9);
        assert_eq!(status.items[0].change, Change::Mark(GitMark::Modified));
        assert_eq!(status.items[1].change, Change::Mark(GitMark::Added));
        assert_eq!(status.items[1].path, "src/new file.rs");
        assert_eq!(status.items[2].change, Change::Mark(GitMark::Renamed));
        assert_eq!(status.items[2].path, "docs/neu name.md");
        assert_eq!(status.items[3].change, Change::Mark(GitMark::Conflict));
        assert_eq!(status.items[4].change, Change::Deleted);
        assert_eq!(status.items[5].change, Change::Deleted);
        assert_eq!(status.items[6].path, "src/\u{c4}nderung.txt");
        assert_eq!(status.items[7].change, Change::Mark(GitMark::Untracked));
        assert_eq!(status.items[8].change, Change::Mark(GitMark::Untracked));
    }
}
