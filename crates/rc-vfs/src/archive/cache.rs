//! Cache a stable archive and its discovered volume set. Ordinary ZIP/RAR entry reads do not
//! repeatedly enumerate the directory; every known part is checked before reusing a listing.

use super::*;

impl ArchiveFs {
    pub(super) async fn current(&self) -> Result<(Arc<Tree>, Stamp, Source)> {
        let outer = self.outer.stat(&self.archive).await?;
        if outer.is_dir_like() {
            return Err(VfsError::IsADirectory {
                path: self.archive.clone(),
            });
        }
        let source = Source::new(Arc::clone(&self.outer), &self.archive)?;
        let selected = Stamp {
            size: outer.size,
            modified: outer.modified,
            volumes: 0,
        };
        let cached = self.slot().as_ref().map(|cached| {
            (
                cached.selected,
                cached.stamp,
                Arc::clone(&cached.tree),
                cached.volumes.clone(),
            )
        });
        if let Some((old, stamp, tree, volumes)) = cached
            && old == selected
        {
            let mut unchanged = true;
            if let Some(volumes) = &volumes {
                for part in &volumes.parts {
                    match self.outer.stat(&part.path).await {
                        Ok(entry)
                            if !entry.is_dir_like()
                                && entry.size == part.size
                                && entry.modified == part.modified => {}
                        Ok(_) | Err(VfsError::NotFound { .. }) => {
                            unchanged = false;
                            break;
                        }
                        Err(error) => return Err(error),
                    }
                }
            }
            if unchanged {
                return Ok((tree, stamp, source.with_volumes(volumes)));
            }
        }
        let inspected = source.clone();
        let volumes = blocking(WORK, &self.archive, move || inspected.volumes()).await?;
        let stamp = Stamp {
            size: match &volumes {
                Some(set) => set.len()?,
                None => outer.size,
            },
            modified: outer.modified,
            volumes: volumes.as_ref().map_or(0, |set| set.revision()),
        };
        let source = source.with_volumes(volumes.clone());
        let scan = Scan {
            source: source.clone(),
            format: self.format,
            settings: self.settings.clone(),
            password: self.password.clone(),
            outer: Outer {
                name: archive_logical_path(&self.archive)
                    .file_name()
                    .map(|name| name.to_string_lossy().into_owned())
                    .unwrap_or(outer.name),
                size: stamp.size,
                modified: outer.modified,
            },
        };
        let tree =
            Arc::new(blocking(WORK, &self.archive, move || scan.run().map(Tree::build)).await?);
        *self.slot() = Some(Cached {
            stamp,
            selected,
            volumes,
            tree: Arc::clone(&tree),
        });
        Ok((tree, stamp, source))
    }
}
