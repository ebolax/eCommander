//! Selected-entry rclone mirroring. rclone owns comparison/deletion/filter semantics; the
//! queue owns lifecycle and progress. No shell or swiftDialog is involved.

mod process;
mod run;

use std::{os::unix::fs::PermissionsExt as _, path::PathBuf, time::Duration};

use rc_vfs::{BackendId, VfsPath};
use serde::{Deserialize, Serialize};

use crate::OpsError;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Spec {
    pub root: VfsPath,
    pub sources: Vec<VfsPath>,
    pub target: VfsPath,
    pub command: PathBuf,
    pub excludes: String,
    #[serde(default)]
    pub clean_metadata: bool,
}

/// Separate selected-item progress from rclone's per-item byte totals, discovered as it scans.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Status {
    pub phase: String,
    pub index: u64,
    pub count: u64,
    /// The selected top-level entry, retained while `Progress::current` follows child files.
    pub entry_name: String,
    pub transfers: u64,
    pub total_transfers: u64,
    pub checks: u64,
    pub deletes: u64,
    pub errors: u64,
    pub bytes: u64,
    pub total_bytes: u64,
    pub elapsed_seconds: u64,
    pub bytes_per_second: u64,
}

impl Spec {
    pub(crate) fn check_local(&self) -> Result<(), OpsError> {
        if self.root.backend != BackendId::Local
            || self.target.backend != BackendId::Local
            || !self.root.path.is_absolute()
            || !self.target.path.is_absolute()
        {
            return Err(OpsError::RcloneLocalOnly);
        }
        if self.sources.is_empty() {
            return Err(OpsError::NoSources);
        }
        for source in &self.sources {
            if source.backend != BackendId::Local
                || source.path.parent() != Some(self.root.path.as_path())
            {
                return Err(OpsError::RcloneLocalOnly);
            }
            let Some(name) = source.path.file_name() else {
                return Err(OpsError::NoSources);
            };
            let dest = self.target.path.join(name);
            if source.path == dest {
                return Err(OpsError::SameLocation { path: dest });
            }
            if dest.starts_with(&source.path) || source.path.starts_with(&dest) {
                return Err(OpsError::TargetInsideSource { path: dest });
            }
        }
        Ok(())
    }
}

/// Check the executable before any transfer, without assuming that any executable is rclone.
pub async fn validate_command(path: &str) -> Result<PathBuf, OpsError> {
    if path.trim().is_empty() {
        return Err(OpsError::RcloneCommandMissing);
    }
    let path = PathBuf::from(path.trim());
    if !path.is_absolute()
        || !tokio::fs::metadata(&path)
            .await
            .is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
    {
        return Err(OpsError::RcloneCommandInvalid);
    }
    let mut command = tokio::process::Command::new(&path);
    command
        .arg("version")
        .kill_on_drop(true)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null());
    let mut child = command
        .spawn()
        .map_err(|_| OpsError::RcloneCommandInvalid)?;
    use tokio::io::AsyncReadExt as _;
    let mut output = Vec::new();
    let probe = async {
        child
            .stdout
            .take()
            .ok_or(OpsError::RcloneCommandInvalid)?
            .take(8192)
            .read_to_end(&mut output)
            .await
            .map_err(|_| OpsError::RcloneCommandInvalid)?;
        child
            .wait()
            .await
            .map_err(|_| OpsError::RcloneCommandInvalid)
    };
    let result = tokio::time::timeout(Duration::from_secs(5), probe).await;
    let valid =
        matches!(result, Ok(Ok(status)) if status.success()) && output.starts_with(b"rclone v");
    if !valid {
        let _ = child.kill().await;
        let _ = child.wait().await;
        return Err(OpsError::RcloneCommandInvalid);
    }
    Ok(path)
}

/// Canonical roots prevent lexical aliases and destination symlinks from bypassing checks.
pub async fn prepare(
    root: VfsPath,
    sources: Vec<VfsPath>,
    target: VfsPath,
    command: &str,
    excludes: &str,
) -> Result<Spec, OpsError> {
    let command = validate_command(command).await?;
    if root.backend != BackendId::Local || target.backend != BackendId::Local {
        return Err(OpsError::RcloneLocalOnly);
    }
    let canonical_root = tokio::fs::canonicalize(&root.path)
        .await
        .map_err(|error| rc_vfs::VfsError::from_io(error, &root.path))?;
    let target = VfsPath::local(
        tokio::fs::canonicalize(&target.path)
            .await
            .map_err(|error| rc_vfs::VfsError::from_io(error, &target.path))?,
    );
    let sources = sources
        .into_iter()
        .map(|source| {
            if source.backend != BackendId::Local
                || source.path.parent() != Some(root.path.as_path())
            {
                return Err(OpsError::RcloneLocalOnly);
            }
            let name = source.path.file_name().ok_or(OpsError::NoSources)?;
            Ok(VfsPath::local(canonical_root.join(name)))
        })
        .collect::<Result<Vec<_>, OpsError>>()?;
    let excludes = crate::rclone::checked_excludes(excludes)?;
    let spec = Spec {
        root: VfsPath::local(canonical_root),
        sources,
        target,
        command,
        excludes,
        clean_metadata: false,
    };
    spec.check_local()?;
    Ok(spec)
}

/// Validate and normalize exclusion patterns for a saved or edited sync plan.
///
/// # Errors
/// Returns an error for control characters or input beyond the size or line limits.
pub fn checked_excludes(text: &str) -> Result<String, OpsError> {
    if text.len() > 64 * 1024
        || text.lines().count() > 1000
        || text.lines().any(|line| line.chars().any(char::is_control))
    {
        return Err(OpsError::RcloneFailed {
            path: PathBuf::new(),
            reason: "invalid exclude patterns".into(),
        });
    }
    Ok(text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join("\n"))
}

#[cfg(test)]
#[path = "rclone_tests.rs"]
mod tests;
