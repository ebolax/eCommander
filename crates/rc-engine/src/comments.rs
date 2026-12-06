//! Read Total Commander file comments from descript.ion: names with spaces are quoted,
//! and multiline comments use escaped breaks followed by the U+0004 U+00C2 marker.
//! Encoding detection is shared with file-content reading.

use crate::file_content::{TextEncoding, detect_whole, encoding::decode as decode_as};

/// The comment file's name in each folder.
pub const DESCRIPTION_FILE: &str = "descript.ion";
/// A descript.ion at most, in bytes: a larger one is not read.
pub const MAX_FILE: u64 = 1024 * 1024;
const MULTILINE_MARKER: &str = "\u{4}\u{C2}";

/// Existing comments in file order. Duplicate names use their first comment.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Descriptions {
    entries: Vec<(String, String)>,
}

impl Descriptions {
    #[must_use]
    pub fn from_bytes(bytes: &[u8]) -> Self {
        let detected = detect_whole(bytes);
        let skip = usize::try_from(detected.bom_len)
            .unwrap_or(usize::MAX)
            .min(bytes.len());
        let entries = raw_lines(&bytes[skip..], detected.encoding)
            .into_iter()
            .filter_map(|raw| {
                let text = decode_as(raw, detected.encoding);
                let text = text.trim_end_matches(['\r', '\n']);
                if text.trim().is_empty() {
                    return None;
                }
                let (name, stored) = split(text)?;
                Some((name.to_owned(), unescape(stored)))
            })
            .collect();
        Self { entries }
    }

    /// The first comment of a name, compared ignoring case.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<String> {
        self.entries
            .iter()
            .find(|(stored, _)| same_name(stored, name))
            .map(|(_, comment)| comment.clone())
    }

    pub fn entries(&self) -> impl Iterator<Item = (String, String)> + '_ {
        self.entries.iter().cloned()
    }
}

const LINE_FEED: u16 = 0x0A;

/// `bytes` cut after every line feed of `encoding`; what follows the last one is a line too.
fn raw_lines(bytes: &[u8], encoding: TextEncoding) -> Vec<&[u8]> {
    let unit = encoding.unit();
    let mut lines = Vec::new();
    let (mut start, mut at) = (0, 0);
    while at + unit <= bytes.len() {
        let end = at + unit;
        if encoding.unit_value(&bytes[at..end]) == LINE_FEED {
            lines.push(&bytes[start..end]);
            start = end;
        }
        at = end;
    }
    if start < bytes.len() {
        lines.push(&bytes[start..]);
    }
    lines
}

/// A line's name and stored comment.
fn split(line: &str) -> Option<(&str, &str)> {
    if let Some(quoted) = line.strip_prefix('"') {
        let end = quoted.find('"')?;
        let rest = &quoted[end + 1..];
        return Some((
            &quoted[..end],
            rest.strip_prefix([' ', '\t']).unwrap_or(rest),
        ));
    }
    match line.find([' ', '\t']) {
        Some(end) => Some((&line[..end], &line[end + 1..])),
        None => Some((line, "")),
    }
}

fn same_name(a: &str, b: &str) -> bool {
    a == b || a.to_lowercase() == b.to_lowercase()
}

fn unescape(stored: &str) -> String {
    let Some(body) = stored.strip_suffix(MULTILINE_MARKER) else {
        return stored.to_owned();
    };
    let mut text = String::with_capacity(body.len());
    let mut chars = body.chars();
    while let Some(c) = chars.next() {
        match (c, chars.clone().next()) {
            ('\\', Some('n')) => {
                text.push('\n');
                chars.next();
            }
            ('\\', Some('\\')) => {
                text.push('\\');
                chars.next();
            }
            _ => text.push(c),
        }
    }
    text
}

#[cfg(test)]
#[path = "comments_tests.rs"]
mod tests;
