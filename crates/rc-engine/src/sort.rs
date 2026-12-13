//! Panel ordering: directories first, then the selected key and name tie-breaker.
//!
//! The default case-insensitive order groups symbols before digits before letters and
//! includes hyphens and apostrophes as ordinary punctuation. Legacy Total Commander order
//! considers those two characters only when the names otherwise tie. Both fold accents to
//! base letters and sharp s to ss before accent/raw tie-breaking (`sort/fold.rs`). ASCII
//! comparisons use precomputed tables (`sort/ascii.rs`).
//!
//! Alphabetical compares letters before case, with Turkish case pairs and alphabetic
//! positions after NFC normalization (`sort/alphabetical.rs`). Byte order
//! and By target retain their existing behavior; macOS and remote targets use byte order.
//! `sort.numbers_by_value` independently controls natural digit ordering in every mode.
//! The engine applies these process-wide preferences through [`set_names`].

use std::{
    cmp::Ordering,
    collections::BTreeMap,
    sync::Arc,
    sync::atomic::{AtomicBool, AtomicU8, Ordering as Atomic},
};

use crate::DirSize;
use fold::{Cursor, Read};
use rc_rename::split_name;
use rc_vfs::{BackendId, Entry, EntryKind, VfsPath};
use serde::{Deserialize, Serialize};

mod alphabetical;
mod ascii;
mod fold;

#[cfg(test)]
#[path = "sort_tests.rs"]
mod tests;

/// What a panel sorts by.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SortKey {
    #[default]
    #[serde(alias = "comment")] // Preserve older saved sort orders without comment support.
    Name,
    Ext,
    Size,
    Date,
    /// The creation time (a column set's `created`, RC-100-90).
    Created,
    /// The last access (a column set's `accessed`).
    Accessed,
}

impl SortKey {
    /// Whether the key starts out descending: the largest and the newest first, as in Total
    /// Commander; names and extensions start from A.
    #[must_use]
    pub fn descending_first(self) -> bool {
        matches!(
            self,
            Self::Size | Self::Date | Self::Created | Self::Accessed
        )
    }
}

/// A key and its direction.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SortOrder {
    pub key: SortKey,
    pub descending: bool,
}

impl SortOrder {
    /// The order after choosing `key`, as a click on a column header or Ctrl+F3 to F6 does: the
    /// same key again turns the direction around, another key starts in its first direction.
    #[must_use]
    pub fn choose(self, key: SortKey) -> Self {
        let descending = if key == self.key {
            !self.descending
        } else {
            key.descending_first()
        };
        Self { key, descending }
    }
}

/// Which order names follow (`sort.names`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum NameOrder {
    /// Windows' word sort, as Total Commander shows it.
    Windows,
    /// Case-insensitive word sort including hyphens and apostrophes as punctuation.
    #[default]
    WithPunctuation,
    /// Letter-first alphabetical order with Turkish case pairs and case tie-breaking.
    Alphabetical,
    /// The byte order of `ls` in the C locale.
    Linux,
    /// Resolve byte order for macOS volumes and remote backends.
    ByTarget,
}

impl NameOrder {
    /// Preserve explicit legacy choices; absent or invalid values use the new default.
    #[must_use]
    pub fn from_setting(value: &str) -> Self {
        match value {
            "windows" => Self::Windows,
            "with_punctuation" => Self::WithPunctuation,
            "alphabetical" => Self::Alphabetical,
            "linux" => Self::Linux,
            "by_target" => Self::ByTarget,
            _ => Self::default(),
        }
    }
}

/// How names compare in one panel: [`NameOrder`] resolved for its target.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Names {
    /// The concrete order, with ByTarget resolved before comparison.
    order: NameOrder,
    /// Runs of digits by their value.
    pub numbers: bool,
}

impl Names {
    /// Legacy Total Commander order, retained for the public natural comparator.
    pub const WINDOWS: Self = Self {
        order: NameOrder::Windows,
        numbers: true,
    };
}

static ORDER: AtomicU8 = AtomicU8::new(3);
static NUMBERS: AtomicBool = AtomicBool::new(true);

/// The order names follow from now on, for the whole process.
pub fn set_names(order: NameOrder, numbers: bool) {
    let order = match order {
        NameOrder::Windows => 0,
        NameOrder::Linux => 1,
        NameOrder::ByTarget => 2,
        NameOrder::WithPunctuation => 3,
        NameOrder::Alphabetical => 4,
    };
    ORDER.store(order, Atomic::Relaxed);
    NUMBERS.store(numbers, Atomic::Relaxed);
}

/// How names compare in a panel showing `path`.
#[must_use]
pub fn names_for(path: &VfsPath) -> Names {
    let order = match ORDER.load(Atomic::Relaxed) {
        0 => NameOrder::Windows,
        1 => NameOrder::Linux,
        2 => NameOrder::ByTarget,
        4 => NameOrder::Alphabetical,
        _ => NameOrder::WithPunctuation,
    };
    Names::resolve(order, path, NUMBERS.load(Atomic::Relaxed))
}

impl Names {
    fn resolve(order: NameOrder, path: &VfsPath, numbers: bool) -> Self {
        let order = if order == NameOrder::ByTarget {
            if linux_target(path) {
                NameOrder::Linux
            } else {
                NameOrder::Windows
            }
        } else {
            order
        };
        Self { order, numbers }
    }
}

/// Whether `path` lies on a system that counts natural order the Linux way: a server, or this
/// machine, which is a Unix; an archive goes by where its file lies.
fn linux_target(path: &VfsPath) -> bool {
    match &path.backend {
        BackendId::Sftp { .. } | BackendId::Ftp { .. } => true,
        BackendId::Archive { outer, .. } => linux_target(outer),
        _ => true,
    }
}

/// What follows the last dot of a file's name - never of a directory, and not the leading dot of
/// a hidden file such as `.bashrc`. In a flat view the name carries its folders
/// (`sub.d\file`); only the last part counts.
#[must_use]
pub fn extension(entry: &Entry) -> &str {
    if entry.is_dir_like() || entry.kind == EntryKind::Other {
        return "";
    }
    let start = entry
        .name
        .rfind(std::path::is_separator)
        .map_or(0, |separator| separator + 1);
    split_name(&entry.name[start..]).1
}

/// `a` against `b` ignoring case, runs of digits compared by their value: `file2` < `File10`;
/// hyphens and apostrophes decide only between names equal without them, as in Windows.
#[must_use]
pub fn natural_cmp(a: &str, b: &str) -> Ordering {
    compare_names(a, b, Names::WINDOWS)
}

/// Compare with the panel's selected order and independent numeric-comparison preference.
#[must_use]
pub fn compare_names(a: &str, b: &str, names: Names) -> Ordering {
    match names.order {
        NameOrder::Alphabetical => alphabetical::compare(a, b, names.numbers),
        NameOrder::Linux | NameOrder::ByTarget => {
            if names.numbers {
                byte_cmp(a, b)
            } else {
                a.cmp(b)
            }
        }
        _ if a == b => Ordering::Equal,
        order => {
            let punctuation = order == NameOrder::WithPunctuation;
            ascii::compare(a, b, names.numbers, punctuation)
                .unwrap_or_else(|| word_order(a, b, names.numbers, punctuation))
        }
    }
}

/// `a` against `b` in Windows' word sort: its passes, each deciding only where the one before
/// found a tie ([`Read`]).
fn word_order(a: &str, b: &str, numbers: bool, punctuation: bool) -> Ordering {
    word_cmp(a, b, Read::Base, numbers, punctuation)
        .then_with(|| word_cmp(a, b, Read::Accents, numbers, punctuation))
        .then_with(|| word_cmp(a, b, Read::Raw, numbers, punctuation))
}

/// `a` against `b` by their characters' codes - UTF-8's byte order -, runs of digits by value.
fn byte_cmp(a: &str, b: &str) -> Ordering {
    let (mut a, mut b) = (a, b);
    loop {
        let (Some(x), Some(y)) = (a.chars().next(), b.chars().next()) else {
            return a.is_empty().cmp(&b.is_empty()).reverse();
        };
        if x.is_ascii_digit() && y.is_ascii_digit() {
            let (order, x_rest, y_rest) = digits_cmp(a, b);
            if order != Ordering::Equal {
                return order;
            }
            (a, b) = (x_rest, y_rest);
        } else {
            let order = x.cmp(&y);
            if order != Ordering::Equal {
                return order;
            }
            (a, b) = (&a[x.len_utf8()..], &b[y.len_utf8()..]);
        }
    }
}

/// The leading runs of digits of `a` and `b` by their value, and what follows each.
fn digits_cmp<'a, 'b>(a: &'a str, b: &'b str) -> (Ordering, &'a str, &'b str) {
    let (x_digits, x_rest) = split_digits(a);
    let (y_digits, y_rest) = split_digits(b);
    let x_value = x_digits.trim_start_matches('0');
    let y_value = y_digits.trim_start_matches('0');
    let order = x_value
        .len()
        .cmp(&y_value.len())
        .then_with(|| x_value.cmp(y_value));
    (order, x_rest, y_rest)
}

/// The characters Windows' word sort passes over: they decide only a tie.
fn ignored(c: char) -> bool {
    matches!(c, '-' | '\'')
}

/// `a` against `b` in one pass of Windows' word sort ([`Read`]), runs of digits by their value
/// with `numbers`.
fn word_cmp(a: &str, b: &str, read: Read, numbers: bool, punctuation: bool) -> Ordering {
    let (mut a, mut b) = (Cursor::new(a, read), Cursor::new(b, read));
    loop {
        match read {
            Read::Base => {
                let skip = |c: char| (!punctuation && ignored(c)) || fold::mark(c);
                a.skip(skip);
                b.skip(skip);
            }
            Read::Accents => {
                if !punctuation {
                    a.skip(ignored);
                    b.skip(ignored);
                }
            }
            Read::Raw => {}
        }
        if numbers && a.at_digit() && b.at_digit() {
            let (order, x_rest, y_rest) = digits_cmp(a.rest, b.rest);
            if order != Ordering::Equal {
                return order;
            }
            (a.rest, b.rest) = (x_rest, y_rest);
            continue;
        }
        let (x, y) = (a.next_char(), b.next_char());
        let (Some(x), Some(y)) = (x, y) else {
            // The shorter name first; equal when both ended.
            return x.is_none().cmp(&y.is_none()).reverse();
        };
        let order = class(x, punctuation)
            .cmp(&class(y, punctuation))
            .then_with(|| symbol_rank(x, punctuation).cmp(&symbol_rank(y, punctuation)))
            .then_with(|| caseless_cmp(x, y));
        if order != Ordering::Equal {
            return order;
        }
    }
}

/// `x` against `y` without regard to case; ASCII without the Unicode tables.
fn caseless_cmp(x: char, y: char) -> Ordering {
    if x.is_ascii() && y.is_ascii() {
        x.to_ascii_lowercase().cmp(&y.to_ascii_lowercase())
    } else {
        x.to_lowercase().cmp(y.to_lowercase())
    }
}

/// Where a character stands in Windows' order: symbols and punctuation, then digits, then
/// letters (any script); a hyphen or an apostrophe, deciding a tie, after all of them, and an
/// accent ([`fold::mark`]) last, so a name without it comes first.
fn class(c: char, punctuation: bool) -> u8 {
    if !punctuation && ignored(c) {
        3
    } else if c.is_ascii_digit() {
        1
    } else if fold::mark(c) {
        4
    } else if c.is_alphanumeric() {
        2
    } else {
        0
    }
}

/// The ASCII symbols in the order Windows sorts them; other symbols follow by code point.
const SYMBOLS: &str = " !\"#$%&()*,./:;?@[\\]^_`{|}~+<=>";

/// Include the two legacy tie-break characters in the ordinary punctuation group.
const PUNCTUATION_SYMBOLS: &str = " !\"#$%&'()*,-./:;?@[\\]^_`{|}~+<=>";

/// A symbol's place among the symbols; letters and digits all rank alike here.
fn symbol_rank(c: char, punctuation: bool) -> u32 {
    if class(c, punctuation) != 0 {
        return 0;
    }
    let symbols = if punctuation {
        PUNCTUATION_SYMBOLS
    } else {
        SYMBOLS
    };
    symbols.find(c).map_or(u32::from(c) + 128, |at| {
        u32::try_from(at).unwrap_or(u32::MAX)
    })
}

/// The leading ASCII digits of `text` and the rest.
fn split_digits(text: &str) -> (&str, &str) {
    let end = text
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(text.len());
    text.split_at(end)
}

/// Sorts `entries` in panel order: directories (and links to them) first, then by `order`, names
/// as `names` compares them. Directories have no extension and no size of their own, so by those
/// keys they stay in name order; equal keys fall back to the name, so the order is total.
pub fn sort_entries(entries: &mut [Entry], order: SortOrder, names: Names) {
    entries.sort_unstable_by(|a, b| panel_cmp(a, b, order, names));
}

/// Apply panel-local counts only to the folder prefix. Unknown and pending sizes
/// stay together in name order after measured folders, including zero-byte ones.
pub(crate) fn sort_counted_folders(
    entries: &mut Arc<[Entry]>,
    sizes: &BTreeMap<String, DirSize>,
    order: SortOrder,
    names: Names,
) {
    if order.key != SortKey::Size || sizes.is_empty() {
        return;
    }
    let end = entries.partition_point(Entry::is_dir_like);
    let size = |entry: &Entry| match sizes.get(&entry.name) {
        Some(DirSize::Bytes(bytes)) => Some(*bytes),
        _ => None,
    };
    let compare = |a: &Entry, b: &Entry| match (size(a), size(b)) {
        (Some(x), Some(y)) => {
            let cmp = x.cmp(&y).then_with(|| by_names(a, b, names));
            if order.descending { cmp.reverse() } else { cmp }
        }
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => by_names(a, b, names),
    };
    // Most batches leave the order unchanged. Avoid copying the whole listing then.
    if !entries[..end].is_sorted_by(|a, b| !compare(a, b).is_gt()) {
        Arc::make_mut(entries)[..end].sort_unstable_by(compare);
    }
}

/// The panel order of [`sort_entries`] for two entries.
pub(crate) fn panel_cmp(a: &Entry, b: &Entry, order: SortOrder, names: Names) -> Ordering {
    let (a_dir, b_dir) = (a.is_dir_like(), b.is_dir_like());
    b_dir.cmp(&a_dir).then_with(|| {
        let by_name = matches!(order.key, SortKey::Ext | SortKey::Size) && a_dir && b_dir;
        if by_name {
            by_names(a, b, names)
        } else if order.descending {
            compare(a, b, order.key, names).reverse()
        } else {
            compare(a, b, order.key, names)
        }
    })
}

/// `sorted`, in panel order already, with `fresh` sorted in: the merge of the two, so a listing
/// that grows sorts only what is new (RC-080-70). Entries are moved, never cloned.
pub(crate) fn merge_sorted(
    sorted: Vec<Entry>,
    mut fresh: Vec<Entry>,
    order: SortOrder,
    names: Names,
) -> Vec<Entry> {
    if fresh.is_empty() {
        return sorted;
    }
    sort_entries(&mut fresh, order, names);
    if sorted.is_empty() {
        return fresh;
    }
    let mut merged = Vec::with_capacity(sorted.len() + fresh.len());
    let (mut old, mut new) = (sorted.into_iter().peekable(), fresh.into_iter().peekable());
    loop {
        let take_old = match (old.peek(), new.peek()) {
            (Some(a), Some(b)) => panel_cmp(a, b, order, names) != Ordering::Greater,
            (Some(_), None) => true,
            (None, Some(_)) => false,
            (None, None) => return merged,
        };
        let next = if take_old { old.next() } else { new.next() };
        merged.extend(next);
    }
}

fn compare(a: &Entry, b: &Entry, key: SortKey, names: Names) -> Ordering {
    let by_key = match key {
        SortKey::Name => Ordering::Equal,
        SortKey::Ext => compare_names(extension(a), extension(b), names),
        SortKey::Size => a.size.cmp(&b.size),
        SortKey::Date => a.modified.cmp(&b.modified),
        SortKey::Created => a.created.cmp(&b.created),
        SortKey::Accessed => a.accessed.cmp(&b.accessed),
    };
    by_key.then_with(|| by_names(a, b, names))
}

fn by_names(a: &Entry, b: &Entry, names: Names) -> Ordering {
    compare_names(&a.name, &b.name, names).then_with(|| a.name.cmp(&b.name))
}
