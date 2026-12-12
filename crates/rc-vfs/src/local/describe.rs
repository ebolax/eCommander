//! Turning file-system metadata into [`Entry`] values.

use std::{
    fs::{self, Metadata},
    io,
    ops::ControlFlow,
    path::Path,
};

use super::platform::{self, Owners};
use crate::{Details, Entry, EntryKind, Result, TargetKind, VfsError};

pub(super) fn list_named(dir: &Path) -> Result<Vec<(std::ffi::OsString, Entry)>> {
    let mut owners = Owners::new();
    let mut entries = Vec::new();
    walk_each(
        dir,
        true,
        |name, real, meta| describe(name, real, meta, &mut owners),
        |pair| {
            entries.push(pair);
            ControlFlow::Continue(())
        },
    )?;
    Ok(entries)
}

/// The entries of `dir`.
pub(super) fn list(dir: &Path) -> Result<Vec<Entry>> {
    let mut owners = Owners::new();
    walk(dir, |name, real, meta| {
        describe(name, real, meta, &mut owners)
    })
}

/// The entries of `dir` as [`list`] has them, each handed to `take` as it is read; the reading
/// stops at the entry `take` breaks at (RC-110-66).
pub(super) fn list_each(dir: &Path, mut take: impl FnMut(Entry) -> ControlFlow<()>) -> Result<()> {
    let mut owners = Owners::new();
    walk_each(
        dir,
        false,
        |name, real, meta| describe(name, real, meta, &mut owners),
        |(_, entry)| take(entry),
    )
}

/// [`list`] with each entry's [`Details`] from the same metadata.
pub(super) fn list_details(dir: &Path) -> Result<Vec<(Entry, Details)>> {
    let mut owners = Owners::new();
    walk(dir, |name, real, meta| {
        (
            describe(name, real, meta, &mut owners),
            platform::details(meta),
        )
    })
}

/// The details of the entry at `path`, a link's own.
pub(super) fn details(path: &Path) -> Result<Details> {
    let meta = fs::symlink_metadata(path).map_err(|error| VfsError::from_io(error, path))?;
    Ok(platform::details(&meta))
}

/// One item per entry of `dir`, made by `make` from its name, path and not-followed metadata.
fn walk<T>(dir: &Path, make: impl FnMut(String, &Path, &Metadata) -> T) -> Result<Vec<T>> {
    let mut entries = Vec::new();
    walk_each(dir, false, make, |(_, item)| {
        entries.push(item);
        ControlFlow::Continue(())
    })?;
    Ok(entries)
}

/// [`walk`] with each item handed to `take` as it is made, until `take` breaks.
fn walk_each<T>(
    dir: &Path,
    native: bool,
    mut make: impl FnMut(String, &Path, &Metadata) -> T,
    mut take: impl FnMut((std::ffi::OsString, T)) -> ControlFlow<()>,
) -> Result<()> {
    let read = fs::read_dir(dir).map_err(|error| VfsError::from_io(error, dir))?;
    for item in read {
        let item = item.map_err(|error| VfsError::from_io(error, dir))?;
        let raw = item.file_name();
        if !native && raw.to_str().is_none() {
            return Err(VfsError::InvalidPath {
                path: dir.into(),
                reason: "non-UTF-8 entry requires a native path",
            });
        }
        let name = raw.to_string_lossy().into_owned();
        // Not followed: a link is described as a link.
        let meta = match item.metadata() {
            Ok(meta) => meta,
            // Removed between the listing and the look: it is gone, so it is not listed.
            Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
            Err(error) => return Err(VfsError::from_io(error, dir.join(&name))),
        };
        if take((raw, make(name, &item.path(), &meta))).is_break() {
            break;
        }
    }
    Ok(())
}

/// The entry at `path`, a link described as the link.
pub(super) fn stat(path: &Path) -> Result<Entry> {
    let meta = fs::symlink_metadata(path).map_err(|error| VfsError::from_io(error, path))?;
    let name = path.file_name().map_or_else(
        || path.to_string_lossy().into_owned(),
        |name| name.to_string_lossy().into_owned(),
    );
    Ok(describe(name, path, &meta, &mut Owners::new()))
}

/// One entry from its not-followed metadata. A link's size, times and attributes are its
/// target's when the target exists; its owner is the link's own, as `ls -l` shows it.
fn describe(name: String, real: &Path, meta: &Metadata, owners: &mut Owners) -> Entry {
    let (kind, shown) = if meta.file_type().is_symlink() {
        let target = fs::read_link(real).unwrap_or_default();
        let followed = fs::metadata(real);
        match followed {
            Ok(followed) => (
                EntryKind::Symlink {
                    target,
                    target_kind: Some(target_kind(&followed)),
                },
                followed,
            ),
            Err(_) => (
                EntryKind::Symlink {
                    target,
                    target_kind: None,
                },
                meta.clone(),
            ),
        }
    } else if meta.is_dir() {
        (EntryKind::Dir, meta.clone())
    } else if meta.is_file() {
        (EntryKind::File, meta.clone())
    } else {
        (EntryKind::Other, meta.clone())
    };
    let hidden = platform::hidden(&name);
    Entry {
        size: if shown.is_file() { shown.len() } else { 0 },
        modified: shown.modified().ok(),
        created: shown.created().ok(),
        accessed: shown.accessed().ok(),
        attributes: platform::attributes(&shown),
        hidden,
        kind,
        name,
        owner: owners.of(meta),
    }
}

fn target_kind(followed: &Metadata) -> TargetKind {
    if followed.is_dir() {
        TargetKind::Dir
    } else if followed.is_file() {
        TargetKind::File
    } else {
        TargetKind::Other
    }
}
