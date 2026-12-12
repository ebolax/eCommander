//! A successful archive write only authorizes deleting the revision we packed.
use super::*;
use crate::Failure;
use rc_vfs::LocalStamp;
use std::collections::HashMap;

pub(crate) type Revisions = HashMap<PathBuf, Option<LocalStamp>>;

impl Runner {
    pub(crate) async fn packed_revisions(
        &mut self,
        items: &[Item],
        moving: bool,
    ) -> Result<Revisions, Stop> {
        let mut revisions = Revisions::new();
        if moving {
            let src = Arc::clone(&self.src);
            for item in items.iter().filter(|item| item.is_file()) {
                self.checkpoint().await?;
                let source = self.src_path(&item.path);
                if let Some(stamp) = attempt!(
                    self,
                    &source,
                    src.local_stamp(&item.path).await.map_err(Step::from)
                ) {
                    revisions.insert(item.path.clone(), stamp);
                }
            }
        }
        Ok(revisions)
    }

    /// "Move to archive": the packed files go, then each folder of theirs that is left empty.
    pub(crate) async fn delete_packed(
        &mut self,
        packed: &[Item],
        revisions: &Revisions,
    ) -> Result<(), Stop> {
        let src = Arc::clone(&self.src);
        for item in packed.iter().filter(|item| item.is_file()) {
            self.checkpoint().await?;
            let at = self.src_path(&item.path);
            let _removed = attempt!(
                self,
                &at,
                remove_if_current(src.as_ref(), item, revisions).await
            );
        }
        let mut dirs: Vec<&Item> = packed.iter().filter(|item| !item.is_file()).collect();
        dirs.sort_by_key(|item| std::cmp::Reverse(item.path.components().count()));
        for dir in dirs {
            match src.remove_dir(&dir.path, false).await {
                Ok(()) | Err(VfsError::DirectoryNotEmpty { .. } | VfsError::NotFound { .. }) => {}
                Err(error) => {
                    let failure = Failure::new(&self.src_path(&dir.path), &error.into());
                    self.job.update(|snapshot| snapshot.failures.push(failure));
                }
            }
        }
        Ok(())
    }
}

// Revalidate on each retry. Servers without inode information still expose
// the planned entry's kind, size and modification time.
async fn remove_if_current(src: &dyn Vfs, item: &Item, revisions: &Revisions) -> Result<(), Step> {
    let changed = || OpsError::SourceChanged {
        path: item.path.clone(),
    };
    let stamp = revisions.get(&item.path).ok_or_else(changed)?;
    if stamp.is_none() {
        let now = src.stat(&item.path).await?;
        if now.kind != item.entry.kind
            || now.size != item.entry.size
            || now.modified != item.entry.modified
        {
            return Err(changed().into());
        }
    }
    crate::copy::remove_unchanged(src, item, *stamp).await
}
