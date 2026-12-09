//! Creation-time preservation for macOS staged replacements and modification-time updates.

use std::{
    fs::{self, FileTimes},
    io,
    os::darwin::fs::FileTimesExt,
    path::Path,
    time::SystemTime,
};

use crate::{Result, VfsError};

/// Changing mtime can implicitly lower birth time on macOS. Supply the existing birth time
/// explicitly so keeping a source mtime does not also change the target's creation time.
pub(super) fn set_modified(path: &Path, modified: SystemTime) -> Result<()> {
    let metadata = fs::metadata(path).map_err(|error| VfsError::from_io(error, path))?;
    let mut times = FileTimes::new().set_modified(modified);
    if let Ok(created) = metadata.created() {
        times = times.set_created(created);
    }
    fs::set_times(path, times).map_err(|error| VfsError::from_io(error, path))
}

/// Read the old target immediately before replacement; never follow a target symlink or
/// modify the old target. A failure therefore leaves its contents and timestamps intact.
pub(super) fn preserve_created(original: &Path, replacement: &Path) -> Result<()> {
    let metadata = match fs::symlink_metadata(original) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(VfsError::from_io(error, original)),
    };
    if !metadata.is_file() {
        return Ok(());
    }
    let Ok(created) = metadata.created() else {
        return Ok(());
    };
    fs::set_times_nofollow(replacement, FileTimes::new().set_created(created))
        .map_err(|error| VfsError::from_io(error, replacement))
}
