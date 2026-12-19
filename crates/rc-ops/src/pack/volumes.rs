//! Stage a complete numbered output set before publishing it. On a placement error, restore
//! the old set; source deletion remains the pack runner's last step after every part is ready.

use super::{PackFormat, PackSettings};
use crate::{OpsError, control::Control};
use rc_vfs::{LocalFs, Vfs, VfsError, VfsPath};
use std::{
    io,
    path::{Path, PathBuf},
};
use tokio::fs;

use super::volume_writer::{Naming, Ready};

pub(crate) fn is_part(path: &Path, base: &Path, case_sensitive: bool) -> bool {
    let (Some(name), Some(base_name)) = (
        path.file_name().and_then(|s| s.to_str()),
        base.file_name().and_then(|s| s.to_str()),
    ) else {
        return false;
    };
    let equal = |a: &str, b: &str| a == b || (!case_sensitive && a.eq_ignore_ascii_case(b));
    if !equal(
        &path.parent().unwrap_or(Path::new("")).to_string_lossy(),
        &base.parent().unwrap_or(Path::new("")).to_string_lossy(),
    ) {
        return false;
    }
    if base
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("rar"))
        && let Some(stem) = base.file_stem().and_then(|stem| stem.to_str())
    {
        let prefix = format!("{stem}.part");
        if name.len() > prefix.len() + 4
            && name
                .get(..prefix.len())
                .is_some_and(|candidate| equal(candidate, &prefix))
            && name
                .get(name.len() - 4..)
                .is_some_and(|suffix| suffix.eq_ignore_ascii_case(".rar"))
        {
            let digits = &name[prefix.len()..name.len() - 4];
            if digits.bytes().all(|b| b.is_ascii_digit())
                && digits.parse::<u64>().is_ok_and(|n| n > 0)
            {
                return true;
            }
        }
    }
    let Some((prefix, digits)) = name.rsplit_once('.') else {
        return false;
    };
    equal(prefix, base_name) && digits.len() >= 3 && digits.bytes().all(|b| b.is_ascii_digit())
}

pub(crate) fn check(
    sources: &[VfsPath],
    target: &VfsPath,
    settings: &PackSettings,
) -> Result<(), OpsError> {
    if let Some(size) = settings.volume_size {
        if size == 0
            || !matches!(
                settings.format,
                PackFormat::Zip | PackFormat::SevenZ | PackFormat::Rar
            )
        {
            return Err(VfsError::Unsupported {
                path: target.path.clone(),
                operation: "splitting this archive format or using a zero volume size",
            }
            .into());
        }
        if !settings.each_own_archive
            && !target.path.file_name().is_some_and(|name| {
                name.to_string_lossy()
                    .to_ascii_lowercase()
                    .ends_with(&format!(".{}", settings.format.extension()))
            })
        {
            return Err(VfsError::Unsupported { path: target.path.clone(), operation: "creating numbered volumes without the selected .zip, .7z or .rar filename extension" }.into());
        }
        if sources.iter().any(|source| {
            source.backend == target.backend && is_part(&source.path, &target.path, false)
        }) {
            return Err(VfsError::Unsupported {
                path: target.path.clone(),
                operation: "replacing an archive volume with an archive containing itself",
            }
            .into());
        }
    }
    Ok(())
}

fn part_path(base: &Path, index: u64) -> PathBuf {
    let mut name = base.file_name().unwrap_or_default().to_os_string();
    name.push(format!(".{index:03}"));
    base.with_file_name(name)
}

async fn existing(base: &Path, naming: Naming) -> Result<Vec<PathBuf>, OpsError> {
    let parent = base.parent().unwrap_or(Path::new("."));
    let mut dir = fs::read_dir(parent)
        .await
        .map_err(|error| OpsError::from_io(error, parent))?;
    let mut parts = Vec::new();
    if !matches!(naming, Naming::Numbered) {
        match fs::symlink_metadata(base).await {
            Ok(meta) if meta.is_dir() => {
                return Err(OpsError::KindMismatch {
                    path: base.to_path_buf(),
                });
            }
            Ok(_) => parts.push(base.to_path_buf()),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(OpsError::from_io(error, base)),
        }
    }
    while let Some(entry) = dir
        .next_entry()
        .await
        .map_err(|error| OpsError::from_io(error, parent))?
    {
        if is_part(
            &entry.path(),
            base,
            LocalFs::new().capabilities().case_sensitive,
        ) {
            if entry
                .file_type()
                .await
                .map_err(|error| OpsError::from_io(error, &entry.path()))?
                .is_dir()
            {
                return Err(OpsError::KindMismatch { path: entry.path() });
            }
            parts.push(entry.path());
        }
    }
    parts.sort();
    Ok(parts)
}

async fn checkpoint(control: &Control, path: &Path) -> Result<(), OpsError> {
    control
        .checkpoint()
        .await
        .map_err(|_| OpsError::from_io(io::Error::other("the job was cancelled"), path))
}

pub(super) async fn place(
    ready: Ready,
    base: &Path,
    overwrite: bool,
    control: &Control,
) -> Result<(), OpsError> {
    let Ready {
        stage,
        count,
        naming,
    } = ready;
    checkpoint(control, base).await?;
    let old = existing(base, naming).await?;
    if !overwrite && let Some(path) = old.first() {
        return Err(VfsError::AlreadyExists { path: path.clone() }.into());
    }
    let mut backups = Vec::new();
    let mut installed = Vec::new();
    // Commit has no cancellation checkpoints: either the complete set is installed or the
    // already moved files are rolled back. Never replace a file that arrived after discovery.
    let result = async {
        for (index, path) in old.iter().enumerate() {
            let backup = stage.path().join(format!("old-{index}"));
            LocalFs.rename_no_replace(path, &backup).await?;
            backups.push((path.clone(), backup));
        }
        for index in 1..=count {
            let target = match naming {
                Naming::Numbered => part_path(base, index),
                Naming::RarSingle => base.to_path_buf(),
                Naming::RarParts { width } => base.with_file_name(format!(
                    "{}.part{index:0width$}.rar",
                    base.file_stem().unwrap_or_default().to_string_lossy()
                )),
            };
            super::place(&stage.path().join(format!("new-{index}")), &target, false).await?;
            // A later failure must not remove a replacement or an edited part.
            match LocalFs.local_stamp(&target).await {
                Ok(stamp) => installed.push((target, stamp)),
                Err(error) => {
                    installed.push((target, None));
                    return Err(error.into());
                }
            }
        }
        Ok::<(), OpsError>(())
    }
    .await;
    if let Err(error) = result {
        let mut restored = true;
        for (path, stamp) in installed.iter().rev() {
            if let Err(left) = remove_installed(path, *stamp).await {
                restored = false;
                tracing::warn!(path=%path.display(), %left, "cannot roll back a new archive volume");
            }
        }
        for (path, backup) in backups.iter().rev() {
            if let Err(left) = LocalFs.rename_no_replace(backup, path).await {
                restored = false;
                tracing::warn!(path=%path.display(), %left, "cannot restore an old archive volume");
            }
        }
        if !restored {
            let kept = stage.keep();
            return Err(OpsError::from_io(
                io::Error::other(format!(
                    "{error}; recovery files retained in {}",
                    kept.display()
                )),
                base,
            ));
        }
        return Err(error);
    }
    if let Err(error) = stage.close() {
        tracing::warn!(%error, "old archive-volume staging files could not be removed");
    }
    Ok(())
}

async fn remove_installed(
    path: &Path,
    expected: Option<rc_vfs::LocalStamp>,
) -> Result<(), VfsError> {
    match LocalFs.local_stamp(path).await {
        Err(VfsError::NotFound { .. }) => Ok(()),
        Ok(Some(current)) if Some(current) == expected => LocalFs.remove_file(path).await,
        Ok(_) => Err(VfsError::AlreadyExists { path: path.into() }),
        Err(error) => Err(error),
    }
}

#[cfg(test)]
#[path = "volumes_tests.rs"]
mod tests;
