//! Volume discovery uses the same backend as the selected file, never the host filesystem.

use std::{
    collections::BTreeMap,
    hash::{Hash, Hasher},
    io::{self, Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    time::SystemTime,
};

use super::source::{ReadSeek, SeekReader, Source};
use crate::{EntryKind, Result, VfsError};

pub(crate) const MAX_PARTS: usize = 10_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Raw,
    Zip,
    Rar,
}

#[derive(Clone)]
pub(crate) struct Part {
    pub path: PathBuf,
    pub size: u64,
    pub modified: Option<SystemTime>,
}

pub(crate) struct Set {
    pub kind: Kind,
    pub parts: Vec<Part>,
}

#[derive(PartialEq, Eq)]
enum Style {
    Raw,
    Zip,
    RarNew,
    RarOld,
}

struct Name {
    style: Style,
    base: String,
    first: String,
    index: usize,
}

fn name(value: &str) -> Option<Name> {
    let lower = value.to_ascii_lowercase();
    if lower.ends_with(".rar")
        && let Some(at) = lower.rfind(".part")
    {
        let digits = &value[at + 5..value.len() - 4];
        if !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()) {
            return Some(Name {
                style: Style::RarNew,
                base: format!("{}.rar", &value[..at]),
                first: format!(
                    "{}.part{:0width$}.rar",
                    &value[..at],
                    1,
                    width = digits.len()
                ),
                index: digits.parse().ok()?,
            });
        }
    }
    let (base, suffix) = value.rsplit_once('.')?;
    let suffix_lower = suffix.to_ascii_lowercase();
    if suffix.len() >= 3 && suffix.bytes().all(|b| b.is_ascii_digit()) && archive_suffix(base) {
        return Some(Name {
            style: Style::Raw,
            base: base.into(),
            first: format!("{base}.{:0width$}", 1, width = suffix.len()),
            index: suffix.parse().ok()?,
        });
    }
    if let Some(digits) = suffix_lower.strip_prefix('z')
        && digits.len() >= 2
        && digits.bytes().all(|b| b.is_ascii_digit())
    {
        return Some(Name {
            style: Style::Zip,
            base: format!("{base}.zip"),
            first: format!("{base}.zip"),
            index: digits.parse().ok()?,
        });
    }
    if suffix_lower.len() == 3
        && (b'r'..=b'z').contains(&suffix_lower.as_bytes()[0])
        && suffix_lower.as_bytes()[1..].iter().all(u8::is_ascii_digit)
    {
        let index = 1
            + usize::from(suffix_lower.as_bytes()[0] - b'r') * 100
            + suffix_lower[1..].parse::<usize>().ok()?;
        return Some(Name {
            style: Style::RarOld,
            base: format!("{base}.rar"),
            first: format!("{base}.rar"),
            index,
        });
    }
    match suffix_lower.as_str() {
        "zip" => Some(Name {
            style: Style::Zip,
            base: value.into(),
            first: value.into(),
            index: usize::MAX,
        }),
        "rar" => Some(Name {
            style: Style::RarOld,
            base: value.into(),
            first: value.into(),
            index: 0,
        }),
        _ => None,
    }
}

fn archive_suffix(value: &str) -> bool {
    value.rsplit_once('.').is_some_and(|(_, suffix)| {
        matches!(
            suffix.to_ascii_lowercase().as_str(),
            "zip"
                | "7z"
                | "rar"
                | "tar"
                | "gz"
                | "gzip"
                | "bz2"
                | "xz"
                | "zst"
                | "tgz"
                | "tbz2"
                | "txz"
                | "tzst"
        )
    })
}

/// The conventional first/openable member of a volume set, or the path itself for a plain archive.
#[must_use]
pub fn first_volume(path: &Path) -> PathBuf {
    path.file_name()
        .and_then(|value| value.to_str())
        .and_then(name)
        .map_or_else(
            || path.to_path_buf(),
            |parsed| path.with_file_name(parsed.first),
        )
}

/// The archive's logical name without a numeric volume suffix (also for RAR/ZIP disk names).
#[must_use]
pub fn logical_path(path: &Path) -> PathBuf {
    path.file_name()
        .and_then(|value| value.to_str())
        .and_then(name)
        .map_or_else(
            || path.to_path_buf(),
            |parsed| path.with_file_name(parsed.base),
        )
}

impl Set {
    pub(crate) fn discover(source: &Source) -> Result<Option<Self>> {
        let Some(parsed) = source
            .path()
            .file_name()
            .and_then(|value| value.to_str())
            .and_then(name)
        else {
            return Ok(None);
        };
        let parent = source.path().parent().unwrap_or(Path::new("/"));
        let mut found = BTreeMap::new();
        let case_sensitive = source.case_sensitive();
        // Reading a single ordinary archive must not require directory-listing permission.
        let entries = match source.list(parent) {
            Ok(entries) => entries,
            Err(error)
                if ((parsed.style == Style::Zip && parsed.index == usize::MAX)
                    || (parsed.style == Style::RarOld && parsed.index == 0))
                    && matches!(error.code(), "permission_denied" | "unsupported") =>
            {
                if parsed.style == Style::Zip && super::zip_volumes::expects_other_disks(source)? {
                    return Err(damaged(
                        source.path(),
                        "required ZIP volumes are missing or cannot be listed",
                    ));
                }
                return Ok(None);
            }
            Err(error) => return Err(error),
        };
        for entry in entries {
            let Some(candidate) = name(&entry.name) else {
                continue;
            };
            if candidate.style != parsed.style
                || !(candidate.base == parsed.base
                    || (!case_sensitive && candidate.base.eq_ignore_ascii_case(&parsed.base)))
            {
                continue;
            }
            if entry.kind != EntryKind::File {
                return Err(damaged(
                    source.path(),
                    "an archive volume is not a regular file",
                ));
            }
            if found.len() >= MAX_PARTS {
                return Err(VfsError::ArchiveLimit {
                    path: source.path().into(),
                    limit: "volume count",
                });
            }
            if found
                .insert(
                    candidate.index,
                    Part {
                        path: parent.join(entry.name),
                        size: entry.size,
                        modified: entry.modified,
                    },
                )
                .is_some()
            {
                return Err(damaged(source.path(), "ambiguous archive volume numbers"));
            }
        }
        if found.len() == 1
            && ((parsed.style == Style::Zip && found.contains_key(&usize::MAX))
                || (parsed.style == Style::RarOld && found.contains_key(&0)))
        {
            if parsed.style == Style::Zip && super::zip_volumes::expects_other_disks(source)? {
                return Err(damaged(source.path(), "required ZIP volumes are missing"));
            }
            return Ok(None);
        }
        if parsed.style == Style::Zip && !found.contains_key(&usize::MAX) {
            return Err(damaged(source.path(), "the final .zip volume is missing"));
        }
        let start = if parsed.style == Style::RarOld { 0 } else { 1 };
        for (position, &index) in found.keys().enumerate() {
            if index == usize::MAX && parsed.style == Style::Zip {
                continue;
            }
            if index != start + position {
                return Err(damaged(
                    source.path(),
                    "an archive volume is missing; all parts must be in the same folder",
                ));
            }
        }
        if found.is_empty() {
            return Err(damaged(
                source.path(),
                "the first archive volume is missing",
            ));
        }
        let kind = match parsed.style {
            Style::Raw => Kind::Raw,
            Style::Zip => Kind::Zip,
            _ => Kind::Rar,
        };
        Ok(Some(Self {
            kind,
            parts: found.into_values().collect(),
        }))
    }

    pub(crate) fn revision(&self) -> u64 {
        let mut state = std::collections::hash_map::DefaultHasher::new();
        for part in &self.parts {
            part.path.hash(&mut state);
            part.size.hash(&mut state);
            part.modified.hash(&mut state);
        }
        state.finish()
    }

    pub(crate) fn len(&self) -> Result<u64> {
        self.parts.iter().try_fold(0u64, |size, part| {
            size.checked_add(part.size)
                .ok_or_else(|| damaged(&part.path, "archive volume sizes overflow"))
        })
    }
}

pub(crate) fn damaged(path: &Path, reason: &str) -> VfsError {
    VfsError::ArchiveDamaged {
        path: path.into(),
        reason: reason.into(),
    }
}

/// A seekable, lazy concatenation. Only the current part is open; no archive-sized buffer.
pub(crate) struct Reader {
    source: Source,
    parts: std::sync::Arc<Set>,
    pub offsets: Vec<u64>,
    len: u64,
    pos: u64,
    current: Option<(usize, SeekReader)>,
}

impl Reader {
    pub(crate) fn new(source: Source, set: std::sync::Arc<Set>) -> Result<Self> {
        let len = set.len()?;
        let mut at = 0;
        let offsets = set
            .parts
            .iter()
            .map(|part| {
                let start = at;
                at += part.size;
                start
            })
            .collect();
        Ok(Self {
            source,
            parts: set,
            offsets,
            len,
            pos: 0,
            current: None,
        })
    }
    pub(crate) fn len(&self) -> u64 {
        self.len
    }
}

impl Read for Reader {
    fn read(&mut self, bytes: &mut [u8]) -> io::Result<usize> {
        if bytes.is_empty() || self.pos >= self.len {
            return Ok(0);
        }
        let index = self
            .offsets
            .partition_point(|&offset| offset <= self.pos)
            .saturating_sub(1);
        let offset = self.offsets[index];
        let part = &self.parts.parts[index];
        if !self
            .current
            .as_ref()
            .is_some_and(|(open, _)| *open == index)
        {
            self.current = Some((
                index,
                self.source
                    .part_seekable(&part.path)
                    .map_err(VfsError::into_io)?,
            ));
        }
        let reader = &mut self.current.as_mut().expect("current volume is open").1;
        reader.seek(SeekFrom::Start(self.pos - offset))?;
        let count = bytes
            .len()
            .min(usize::try_from(part.size - (self.pos - offset)).unwrap_or(usize::MAX));
        let read = reader.read(&mut bytes[..count])?;
        if read == 0 {
            return Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "an archive volume is truncated",
            ));
        }
        self.pos += read as u64;
        Ok(read)
    }
}

impl Seek for Reader {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        self.pos = match to {
            SeekFrom::Start(at) => Some(at),
            SeekFrom::End(by) => self.len.checked_add_signed(by),
            SeekFrom::Current(by) => self.pos.checked_add_signed(by),
        }
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "seek before archive start"))?;
        Ok(self.pos)
    }
}

// Assert the reader can move to the blocking archive worker with its VFS source.
impl ReadSeek for Reader {}

#[cfg(test)]
#[path = "volumes_tests.rs"]
mod tests;
