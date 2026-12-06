//! Read existing descript.ion comments for Properties and comment columns.

use crate::{
    Engine, EngineError,
    comments::{DESCRIPTION_FILE, Descriptions, MAX_FILE},
};
use rc_vfs::{Vfs, VfsError, VfsPath};
use std::sync::Arc;
use tokio::io::AsyncReadExt;

/// The comments of the folder `dir`; none when it has no `descript.ion`.
pub(crate) async fn read_descriptions(
    vfs: &Arc<dyn Vfs>,
    dir: &VfsPath,
) -> Result<Descriptions, EngineError> {
    let file = dir.join(DESCRIPTION_FILE);
    let entry = match vfs.stat(&file.path).await {
        Ok(entry) => entry,
        Err(VfsError::NotFound { .. }) => return Ok(Descriptions::default()),
        Err(error) => return Err(error.into()),
    };
    if entry.size > MAX_FILE {
        return Err(EngineError::PropertyInvalid {
            reason: "the folder's descript.ion is too large to read",
        });
    }
    let mut bytes = Vec::new();
    vfs.open_read(&file.path)
        .await?
        .take(MAX_FILE)
        .read_to_end(&mut bytes)
        .await
        .map_err(|error| VfsError::from_io(error, &file.path))?;
    Ok(Descriptions::from_bytes(&bytes))
}

impl Engine {
    /// The comment of the entry at `path`, if its folder keeps one; unreadable is none.
    pub(crate) async fn comment_of(&self, vfs: &Arc<dyn Vfs>, path: &VfsPath) -> Option<String> {
        let dir = path.parent()?;
        let name = path.path.file_name()?.to_string_lossy();
        read_descriptions(vfs, &dir).await.ok()?.get(&name)
    }
}
