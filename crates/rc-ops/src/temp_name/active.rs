//! Exact paths owned by live writers. Guards release them on success, error, or task drop.
use crate::recover::LockOrRecover as _;
use rc_vfs::{BackendId, VfsPath};
use std::{
    collections::HashMap,
    path::Path,
    sync::{Mutex, OnceLock},
};

fn files() -> &'static Mutex<HashMap<VfsPath, usize>> {
    static FILES: OnceLock<Mutex<HashMap<VfsPath, usize>>> = OnceLock::new();
    FILES.get_or_init(Mutex::default)
}

/// Whether this process currently owns a temporary writer at this exact backend and path.
#[must_use]
pub fn is_active(path: &VfsPath) -> bool {
    files().lock_or_recover("temp_files").contains_key(path)
}

pub(crate) struct Writing(VfsPath);

pub(crate) fn writing(backend: BackendId, path: &Path) -> Writing {
    let path = VfsPath {
        backend,
        path: path.to_path_buf(),
    };
    *files()
        .lock_or_recover("temp_files")
        .entry(path.clone())
        .or_default() += 1;
    Writing(path)
}

impl Drop for Writing {
    fn drop(&mut self) {
        let mut files = files().lock_or_recover("temp_files");
        if let Some(count) = files.get_mut(&self.0) {
            *count -= 1;
            if *count == 0 {
                files.remove(&self.0);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_live_owned_paths_are_active_and_nested_guards_release_independently() {
        let path = VfsPath::local("/active-test/.file.ecpart");
        assert!(!is_active(&path));
        let first = writing(BackendId::Local, &path.path);
        let second = writing(BackendId::Local, &path.path);
        assert!(is_active(&path));
        assert!(!is_active(&VfsPath::local("/other/.file.ecpart")));
        assert!(!is_active(&VfsPath {
            backend: BackendId::Sftp { connection_id: 99 },
            path: path.path.clone()
        }));
        drop(first);
        assert!(is_active(&path));
        drop(second);
        assert!(!is_active(&path));
    }
}
