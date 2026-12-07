//! Where an archive entry lands: a path built below the target from names that were each
//! checked, so it cannot leave the target whatever the archive stored.
//!
//! The archive backend hands out cleaned names already (no `..`, no root, no drive); here every
//! part must also be one plain name Windows can hold ([`crate::check_name`]): no separator, no
//! `:` (an NTFS stream), no device name, no trailing dot or space that Windows would strip into
//! another name. On Windows the archive backend has renamed such a part already (`C:` to `C_`,
//! RC-110-92); elsewhere it is skipped here. The joined path is held against the target once more
//! at the end.

use std::path::{Component, Path, PathBuf};

use crate::{OpsError, check_name};

/// The path of the entry `parts` below `root`, or why it is refused.
pub(crate) fn below(root: &Path, parts: &[&str]) -> Result<PathBuf, &'static str> {
    if parts.is_empty() {
        return Err("an empty name");
    }
    let mut path = root.to_path_buf();
    for part in parts {
        match check_name(part) {
            Ok(()) => path.push(part),
            Err(OpsError::InvalidName { reason, .. }) => return Err(reason),
            Err(_) => return Err("a name the target cannot hold"),
        }
    }
    let depth = |path: &Path| path.components().count();
    let normal = path
        .components()
        .skip(depth(root))
        .all(|component| matches!(component, Component::Normal(_)));
    if !path.starts_with(root) || depth(&path) != depth(root) + parts.len() || !normal {
        return Err("a path outside the target");
    }
    Ok(path)
}

/// The parts of `rel` as text; `None` when one is not UTF-8 or not a plain name.
pub(crate) fn parts(rel: &Path) -> Option<Vec<&str>> {
    rel.components()
        .map(|component| match component {
            Component::Normal(part) => part.to_str(),
            _ => None,
        })
        .collect()
}

/// The folder an archive unpacks into with `own_folder`: its name without the archive endings
/// (`site.tar.gz` gives `site`).
pub(crate) fn folder_name(file: &str) -> String {
    let logical = rc_vfs::archive_logical_path(Path::new(file));
    let file = logical
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or(file);
    const ENDINGS: &[&str] = &[
        ".gz", ".xz", ".bz2", ".zst", ".tgz", ".txz", ".tbz2", ".tzst", ".tar", ".zip", ".7z",
        ".rar",
    ];
    let mut name = file;
    while let Some(stem) = ENDINGS.iter().find_map(|ending| {
        let cut = name.len().checked_sub(ending.len())?;
        let (stem, tail) = (name.get(..cut)?, name.get(cut..)?);
        tail.eq_ignore_ascii_case(ending).then_some(stem)
    }) {
        if stem.is_empty() {
            break;
        }
        name = stem;
    }
    name.to_owned()
}

#[cfg(test)]
#[path = "target_path_tests.rs"]
mod tests;
