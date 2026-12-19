//! Copy and move: every entry streamed from the source backend into the target backend.
//!
//! A file is `open_read` → a few buffers → `open_write`, both streams at once
//! (`stream_pair.rs`), with a pause and cancel check before each buffer; nothing in here knows
//! where either backend keeps its files. A file whose copy
//! does not complete - cancelled, failed, or not verifying - is removed from the target. On a
//! server and on this machine's disks the file is written under a part name and renamed when
//! complete (`staging.rs`), also out of an archive (RC-080-37); into other backends it is
//! written in place - onto a portable device with its size stated first, so the device streams
//! it and the progress is its upload's (RC-110-16). From disk to disk a larger file goes through
//! the operating system's own copy instead, with the same progress, pause and cancel
//! (`system_copy.rs`, RC-110-65).
//!
//! A copy to or from a server goes through `.<name>.ecpart` on the target, also onto a local disk -
//! a download that broke off must leave its part to be continued - and survives a lost
//! connection (`resume.rs`, RC-060-07). Local copies restart from byte zero after interruption.
//! An overwrite stages the new contents until the file is complete.
//!
//! Moving within one backend renames (a whole directory at once where its target is free) and
//! falls back to copying when the backend reports another device. Otherwise each copied file's
//! size is checked on the target - and against the source where the stream ended early - and only
//! then is its source removed, and each source directory once it is empty. A restored move
//! removes the source of a file it finds complete at its target. Modification times and
//! attributes are kept where the target can hold them (`staging.rs`).
//!
//! A link to a folder goes by `ops.copy_links` (`links.rs`, RC-080-63): renamed by a move
//! within one backend, else copied as the folder's contents, made anew as a link, or skipped;
//! the directories, links walked into among them, are `copy_dirs.rs`'.

#[path = "copy_file.rs"]
mod file;
pub(crate) use file::remove_unchanged;

use std::{
    io,
    path::{Path, PathBuf},
    sync::Arc,
};

use rc_vfs::{BackendId, Entry, EntryKind, TargetKind, Vfs, VfsError, VfsPath, WriteMode};

use crate::{
    CopyLinks, Failure, OpsError,
    copy_dirs::{DirDone, DirOutcome, DirectoryTargets, OpenLink, subtree_end},
    links::{LinkDone, is_dir_link},
    name::{check_target, keeps_windows_rules},
    resume::Placement,
    runner::{Runner, Step, Stop, attempt},
    staging::{Resolved, is_resumable, is_staged, open_part, remove_leftover, replace_by_rename},
    temp_name::part_path,
    walk::{Item, Subtrees},
};

/// How a file reached its target.
#[derive(PartialEq, Eq)]
pub(crate) enum Moved {
    Copied,
    Renamed,
    /// The free name was taken since the conflict check; nothing moved (RC-080-56).
    Taken,
}

/// Local moves may copy only across devices. The local backend handles
/// missing exclusive rename support on the same volume itself.
pub(crate) fn falls_back(backend: &BackendId, error: &VfsError) -> bool {
    match error {
        VfsError::Io { source, .. } => source.kind() == io::ErrorKind::CrossesDevices,
        VfsError::Unsupported { .. } => *backend != BackendId::Local,
        _ => false,
    }
}

/// Whether a stream can copy the entry: a file, or a link to one (its contents are copied).
fn copyable(entry: &Entry) -> bool {
    matches!(
        entry.kind,
        EntryKind::File
            | EntryKind::Symlink {
                target_kind: Some(TargetKind::File),
                ..
            }
    )
}

impl Runner {
    /// Whether `item` is a link its listing did not tell the target of (FTP lists links that way
    /// by default, RC-080-46) that leads to a file: then its contents are copied, as a resolved
    /// one's are.
    async fn link_to_a_file(&self, item: &Item) -> bool {
        let unresolved = matches!(
            item.entry.kind,
            EntryKind::Symlink {
                target_kind: None,
                ..
            }
        );
        unresolved
            && self
                .src
                .stat(&item.path)
                .await
                .is_ok_and(|entry| copyable(&entry))
    }
}

/// Gives the one source of `items` the name `name`: its own path below the target, and the
/// first part of every path below it.
fn rename_top(items: &mut [Item], name: &Path) {
    for item in items {
        let mut parts = item.rel.components();
        parts.next();
        let rest = parts.as_path();
        // `join("")` would add a trailing separator.
        item.rel = if rest.as_os_str().is_empty() {
            name.to_path_buf()
        } else {
            name.join(rest)
        };
    }
}

/// Makes sure the directory `path` exists, with its parents.
pub(crate) async fn ensure_dir(vfs: &dyn Vfs, path: &Path) -> Result<(), Step> {
    match vfs.stat(path).await {
        Ok(entry) if entry.is_dir_like() => Ok(()),
        Ok(_) => Err(VfsError::NotADirectory {
            path: path.to_path_buf(),
        }
        .into()),
        Err(VfsError::NotFound { .. }) => Ok(vfs.mkdir(path, true).await?),
        Err(error) => Err(error.into()),
    }
}

impl Runner {
    /// Copies (or moves) every source into the directory `target`.
    pub(crate) async fn transfer(
        &mut self,
        sources: &[VfsPath],
        target: &VfsPath,
        moving: bool,
    ) -> Result<(), Stop> {
        self.transfer_named(sources, target, moving, None).await
    }

    /// Copies (or moves) the one entry `source` to `target`, the path it gets: a copy under
    /// another name, a rename.
    pub(crate) async fn transfer_as(
        &mut self,
        source: &VfsPath,
        target: &VfsPath,
        moving: bool,
    ) -> Result<(), Stop> {
        if moving && self.options.rename_only {
            return self.rename_in_place(source, target).await;
        }
        // The queue refused a target without a parent or a name.
        let (Some(dir), Some(name)) = (target.path.parent(), target.path.file_name()) else {
            return Ok(());
        };
        let dir = VfsPath {
            backend: target.backend.clone(),
            path: dir.to_path_buf(),
        };
        let name = PathBuf::from(name);
        self.transfer_named(std::slice::from_ref(source), &dir, moving, Some(&name))
            .await
    }

    /// Copies (or moves) every source into the directory `target`; with `name`, the one source
    /// arrives under that name.
    async fn transfer_named(
        &mut self,
        sources: &[VfsPath],
        target: &VfsPath,
        moving: bool,
        name: Option<&Path>,
    ) -> Result<(), Stop> {
        self.transfer_mask = self
            .options
            .file_mask
            .as_deref()
            .map(crate::mask::Mask::parse_or_all);
        self.filtered_out.clear();
        self.rename_ok =
            moving && self.src_id == target.backend && self.src.capabilities().rename_across_dirs;
        self.moving = moving;
        self.staged = is_staged(&target.backend);
        self.resumable = is_resumable(&self.src_id, &target.backend);
        self.dst_id = Some(target.backend.clone());
        self.zone.onto(&target.backend);
        let dst = Arc::clone(&self.dst);
        if attempt!(self, target, ensure_dir(dst.as_ref(), &target.path).await).is_none() {
            return Ok(());
        }
        self.checkpoint().await?;
        if sources.len() == 1 && self.fast_move_entry(&sources[0], target, name).await? {
            return Ok(());
        }
        let follow = self.options.copy_links == CopyLinks::Contents;
        let (mut items, marks) = self.plan_following(sources, follow).await?;
        if let Some(name) = name {
            rename_top(&mut items, name);
        }
        let on_target = |path: &Path| VfsPath {
            backend: target.backend.clone(),
            path: path.to_path_buf(),
        };
        // Subtrees done in one step (renamed) or given up (skipped): their items are counted.
        let mut subtrees = Subtrees::new(&items);
        // Directories made or merged, in plan order; the links walked into still being copied.
        let mut dirs: Vec<DirDone> = Vec::new();
        let mut open: Vec<OpenLink> = Vec::new();
        let mut targets = DirectoryTargets::default();
        // Only remember siblings whose AppleDouble entry is present in this plan.
        let mut paired = std::collections::HashMap::new();
        if moving && self.src_id == BackendId::Local {
            paired.extend(
                items
                    .iter()
                    .filter_map(crate::delete::sidecar_owner)
                    .map(|(dir, name)| (dir.join(name), false)),
            );
        }
        // Names out of an archive are judged as unpacking judges them, everywhere (RC-080-12).
        let strict = keeps_windows_rules(&target.backend)
            || matches!(self.src_id, BackendId::Archive { .. });
        for (at, item) in items.iter().enumerate() {
            self.close_links(&mut open, &mut dirs, at);
            if subtrees.skipped(at) {
                continue;
            }
            self.checkpoint().await?;
            let mark = marks.get(at).copied().unwrap_or_default();
            if !mark.below
                && !paired.is_empty()
                && let Some((dir, name)) = crate::delete::sidecar_owner(item)
                && paired.get(&dir.join(name)) == Some(&true)
                && matches!(
                    self.src.stat(&item.path).await,
                    Err(VfsError::NotFound { .. })
                )
            {
                self.count_done(1, item.entry.size);
                continue;
            }
            let before = (!paired.is_empty()).then(|| self.counts());
            let mut to = targets.path(&target.path, item);
            // On a local Windows folder every name keeps Windows' rules, the sources' own too: a
            // listed `a:b` is no stream there, `con` no device (RC-080-12).
            let named = || check_target(&item.rel, strict).map_err(Step::from);
            if attempt!(self, &on_target(&to), named()).is_none() {
                let (files, bytes) = subtrees.give_up(at);
                self.count_done(files, bytes);
                continue;
            }
            if item.entry.kind == EntryKind::Dir {
                let outcome = attempt!(
                    self,
                    &on_target(&to),
                    self.transfer_dir(item, &mut to, !mark.below).await
                );
                targets.remember(item, &to);
                let made = match outcome {
                    Some(DirOutcome::Created) => true,
                    Some(DirOutcome::Merged) => false,
                    Some(DirOutcome::Renamed) | None => {
                        if matches!(outcome, Some(DirOutcome::Renamed))
                            && let Some(done) = paired.get_mut(&item.path)
                        {
                            *done = true;
                        }
                        let (files, bytes) = subtrees.give_up(at);
                        self.count_done(files, bytes);
                        continue;
                    }
                };
                if mark.link {
                    open.push(OpenLink {
                        end: subtree_end(&items, at),
                        dir: dirs.len(),
                        counts: self.counts(),
                    });
                }
                dirs.push(DirDone {
                    from: item.path.clone(),
                    to,
                    made,
                    entry: item.entry.clone(),
                    mark,
                    whole: false,
                });
            } else if is_dir_link(&item.entry) {
                let source = self.src_path(&item.path);
                let moving = moving && !mark.below;
                let stamp = if moving && self.src_id == BackendId::Local {
                    let Some(stamp) = attempt!(
                        self,
                        &source,
                        self.src.local_stamp(&item.path).await.map_err(Step::from)
                    ) else {
                        continue;
                    };
                    stamp
                } else {
                    None
                };
                match attempt!(self, &source, self.dir_link(item, &to, moving).await) {
                    Some(LinkDone::Skipped) => self.count_skipped(item.entry.size),
                    Some(LinkDone::Made) if moving => {
                        self.remove_source(item, &source, stamp).await?;
                        self.count_done(1, item.entry.size);
                    }
                    _ => self.count_done(1, item.entry.size),
                }
            } else if copyable(&item.entry) || self.link_to_a_file(item).await {
                // Below a link walked into a file is copied, never renamed away or removed.
                let renaming = self.rename_ok;
                if mark.below {
                    self.rename_ok = false;
                }
                let copied = self
                    .transfer_file(item, &on_target(&to), moving && !mark.below)
                    .await;
                if mark.below {
                    self.rename_ok = renaming;
                }
                copied?;
                if !mark.below
                    && let Some(done) = paired.get_mut(&item.path)
                    && before == Some(self.counts())
                    && matches!(
                        self.src.stat(&item.path).await,
                        Err(VfsError::NotFound { .. })
                    )
                {
                    *done = true;
                }
            } else {
                let failure = Failure::new(
                    &self.src_path(&item.path),
                    &OpsError::NotCopyable {
                        path: item.path.clone(),
                    },
                );
                self.job.update(|snapshot| snapshot.failures.push(failure));
                self.count_done(1, item.entry.size);
            }
        }
        self.close_links(&mut open, &mut dirs, items.len());
        self.finish_dirs(&dirs, moving).await;
        Ok(())
    }

    /// Makes a moved file's copy at `dest` durable before its source goes: on the target's disk,
    /// not only in the page cache, which a crash or a pulled drive would lose with the source
    /// already removed. Whether it is (a failure the person skipped keeps the source).
    async fn sync_target(&mut self, dest: &Path) -> Result<bool, Stop> {
        let dst = Arc::clone(&self.dst);
        let shown = VfsPath {
            backend: self.dst_id.clone().unwrap_or(BackendId::Local),
            path: dest.to_path_buf(),
        };
        let synced = attempt!(self, &shown, dst.sync(dest).await.map_err(Step::from));
        Ok(synced.is_some())
    }

    /// Removes a moved file's source; a refusal is a failure of the file.
    async fn remove_source(
        &mut self,
        item: &Item,
        source: &VfsPath,
        stamp: Option<rc_vfs::LocalStamp>,
    ) -> Result<(), Stop> {
        let src = Arc::clone(&self.src);
        let _removed = attempt!(
            self,
            source,
            file::remove_unchanged(src.as_ref(), item, stamp).await
        );
        Ok(())
    }

    /// The size a portable device wants before a file's first byte (RC-110-16), so it streams
    /// the file instead of keeping it whole first: the source file's as it is now, not as the
    /// walk listed it, so a file that changed since - and its retry - still copies. `None` onto
    /// any other target, for a link, or when the source cannot say; the device then keeps it.
    async fn size_first(&self, item: &Item) -> Option<u64> {
        let onto_device = matches!(self.dst_id, Some(BackendId::Device { .. }));
        if !onto_device || !matches!(item.entry.kind, EntryKind::File) {
            return None;
        }
        let now = self.src.stat(&item.path).await.ok()?;
        matches!(now.kind, EntryKind::File).then_some(now.size)
    }

    /// Renames (moving within one backend) or streams the file to `dest`; whatever is left of
    /// a copy that did not complete is removed - but not the old file of an overwrite on a
    /// device, and not a complete part whose old target is gone ([`Runner::settle`]).
    pub(crate) async fn copy_one(
        &mut self,
        item: &Item,
        dest: &Path,
        mode: WriteMode,
    ) -> Result<Moved, Step> {
        let placement = Placement::new(dest.to_path_buf(), mode);
        if self.rename_ok {
            let renamed = match mode {
                WriteMode::CreateNew => self.src.rename_no_replace(&item.path, dest).await,
                // A backend whose rename does not replace: the target goes first, and the
                // source stays where it is when the rename after it fails.
                WriteMode::Truncate => replace_by_rename(self.src.as_ref(), &item.path, dest)
                    .await
                    .map_err(|unreplaced| unreplaced.error),
                WriteMode::Append => self.src.rename(&item.path, dest).await,
            };
            match renamed {
                Ok(()) => return Ok(Moved::Renamed),
                Err(VfsError::AlreadyExists { .. }) if mode == WriteMode::CreateNew => {
                    return Ok(Moved::Taken);
                }
                Err(error) if falls_back(&self.src_id, &error) => self.rename_ok = false,
                Err(error) => return Err(error.into()),
            }
        }
        if let Some(done) = self.copy_direct_if_needed(item, &placement).await? {
            return Ok(done);
        }
        // Fresh local copies and moves across volumes can both use native copying.
        if let Some(moved) = self.copy_by_system(item, &placement).await? {
            return Ok(moved);
        }
        self.failed_on = None;
        // Staged, the copy is written under a part name, replaced when it is left over.
        let local = self.src_id == BackendId::Local && self.dst_id == Some(BackendId::Local);
        let part = if local {
            Some(self.free_stage(item, dest).await?)
        } else {
            self.staged.then(|| part_path(dest))
        };
        let _writing = part.as_ref().and_then(|part| {
            self.dst_id
                .clone()
                .map(|backend| crate::temp_name::writing(backend, part))
        });
        let written = part.as_deref().unwrap_or(dest);
        let pair = self.one_ftp_pair().await?;
        let size = self.size_first(item).await;
        let reader = self.src.open_read(&item.path).await?;
        let opened = match (&part, size) {
            (Some(part), _) if local => self.dst.open_write(part, WriteMode::CreateNew).await,
            (Some(part), _) => open_part(self.dst.as_ref(), part).await,
            (None, Some(size)) => self.dst.open_write_sized(written, mode, size).await,
            (None, None) => self.dst.open_write(written, mode).await,
        };
        let writer = opened.map_err(|error| self.target_refused(error, written))?;
        let stage_id = if local {
            self.remember_stage(item, dest, written).await?
        } else {
            None
        };
        let hasher = blake3::Hasher::new();
        let landed = self
            .land(item, (reader, writer), pair, written, hasher, 0)
            .await;
        // An overwrite on a device keeps the old file until the new one is whole, and a stream
        // let go leaves nothing: what is under the name after a failure is the old file
        // (RC-110-25).
        let mut keep = part.is_none()
            && mode == WriteMode::Truncate
            && matches!(self.dst_id, Some(BackendId::Device { .. }));
        if landed.is_ok() {
            self.ensure_stage(written, stage_id).await?;
        }
        let landed = match (landed, &part) {
            (Ok(()), Some(part)) => match self.settle(part, dest, mode).await {
                Ok(()) => Ok(()),
                Err(unsettled) => {
                    keep = unsettled.keep_part;
                    Err(unsettled.step)
                }
            },
            (other, _) => other,
        };
        if let Err(step) = landed {
            // A copy that failed its check was written whole: the file there is the new one.
            let checked = matches!(&step, Step::Fail(OpsError::VerifyFailed { .. }));
            if (!keep || checked) && self.owns_stage(written, stage_id).await {
                remove_leftover(self.dst.as_ref(), written).await;
            }
            return Err(step);
        }
        self.keep_zone(item, dest).await;
        self.preserve(&item.entry, dest).await;
        Ok(Moved::Copied)
    }
}
