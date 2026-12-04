//! Files on the clipboard as in Total Commander and the Explorer (RC-080-01): Copy/Cut writes
//! the panel's files to the clipboard, Paste reads them and copies/moves the files into the
//! active panel's folder through the operations queue. Remote entries are fetched first and can
//! only be copied.
//!
//! Windows: `CF_HDROP` with a "Preferred DropEffect" (`windows/clipboard.rs`), which is how the
//! Explorer marks a cut.
//! macOS: `NSPasteboard` file URLs through `arboard`. It takes plain paths and turns them into
//! `NSURL`s itself, and its builder carries only one format per operation - writing a text mark
//! would clear the file list, because `Set::text` calls `clearContents` first - so a cut cannot
//! be marked on the pasteboard. What this app last cut is kept here instead and trusted only
//! while the pasteboard still holds those same paths, so a copy made in the Finder pastes as a
//! copy.
//! Linux: not implemented (returns None).

use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

use iced::Task;

#[cfg(target_os = "macos")]
use crate::recover::LockOrRecover as _;

/// Files on the clipboard, and whether they were cut (to be moved) rather than copied.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipboardFiles {
    pub paths: Vec<PathBuf>,
    pub cut: bool,
}

/// Whether this system has files on its clipboard at all.
pub const AVAILABLE: bool = cfg!(windows) || cfg!(target_os = "macos");

/// The paths this app last cut, which the pasteboard cannot carry (RC-080-01, see the module
/// docs). Nothing else writes it, so a poisoned lock holds the same value: it is taken and the
/// poison cleared.
#[cfg(target_os = "macos")]
fn last_cut() -> &'static Mutex<Option<Vec<PathBuf>>> {
    static LAST_CUT: OnceLock<Mutex<Option<Vec<PathBuf>>>> = OnceLock::new();
    LAST_CUT.get_or_init(|| Mutex::new(None))
}

/// Puts `files` on the clipboard; whether it took them. `None` where the system has no such
/// clipboard.
#[cfg(windows)]
pub fn write(files: ClipboardFiles) -> Option<Task<bool>> {
    Some(super::windows::clipboard::write(files))
}

/// Puts `files` on the clipboard; whether it took them. `None` where the system has no such
/// clipboard.
#[cfg(target_os = "macos")]
pub fn write(files: ClipboardFiles) -> Option<Task<bool>> {
    use arboard::Clipboard;

    let paths = files.paths;
    let cut = files.cut;
    Some(Task::future(async move {
        // `arboard` drops every path that does not resolve and fails the whole write when none
        // are left, so the reason for a missing file is named here first.
        let resolved: Vec<PathBuf> = paths
            .iter()
            .filter_map(|path| match path.canonicalize() {
                Ok(real) => Some(real),
                Err(error) => {
                    tracing::warn!(%error, path = %path.display(), "the clipboard skipped a path");
                    None
                }
            })
            .collect();
        if resolved.is_empty() {
            tracing::error!(
                asked = paths.len(),
                "no chosen file is on disk, so nothing went to the clipboard"
            );
            return false;
        }
        let wrote = Clipboard::new()
            .map_err(|error| tracing::error!(%error, "the clipboard could not be opened"))
            .and_then(|mut clipboard| {
                clipboard.set().file_list(&resolved).map_err(|error| {
                    tracing::error!(%error, "the clipboard refused the file list")
                })
            })
            .is_ok();
        if wrote {
            // A copy spends an earlier cut, so a later paste cannot move those files.
            *last_cut().lock_or_recover("clipboard.cut") = cut.then_some(resolved);
        }
        wrote
    }))
}

/// Puts `files` on the clipboard; whether it took them. `None` where the system has no such
/// clipboard.
#[cfg(all(not(windows), not(target_os = "macos")))]
pub fn write(_files: ClipboardFiles) -> Option<Task<bool>> {
    None
}

/// The files on the clipboard, if it holds any. `None` where the system has no such clipboard.
#[cfg(windows)]
pub fn read() -> Option<Task<Option<ClipboardFiles>>> {
    Some(super::windows::clipboard::read())
}

/// The files on the clipboard, if it holds any. `None` where the system has no such clipboard.
#[cfg(target_os = "macos")]
pub fn read() -> Option<Task<Option<ClipboardFiles>>> {
    use arboard::Clipboard;

    Some(Task::future(async {
        let Ok(mut clipboard) = Clipboard::new() else {
            tracing::error!("the clipboard could not be opened");
            return None;
        };
        let paths = match clipboard.get().file_list() {
            Ok(paths) if !paths.is_empty() => paths,
            // The Finder puts a copy on the clipboard as text and file URLs alike; nothing of
            // ours cut is there, so this is the common "no files to paste" case.
            Ok(_) => return None,
            Err(error) => {
                tracing::debug!(%error, "the clipboard holds no files to paste");
                return None;
            }
        };
        // Cut only while the pasteboard still holds exactly what this app cut; a cut is spent
        // by the paste, as the Explorer's is.
        let remembered = {
            let mut guard = last_cut().lock_or_recover("clipboard.cut");
            let cut = guard.as_deref() == Some(paths.as_slice());
            if cut {
                *guard = None;
            }
            cut
        };
        Some(ClipboardFiles { paths, cut: remembered })
    }))
}

/// The files on the clipboard, if it holds any. `None` where the system has no such clipboard.
#[cfg(all(not(windows), not(target_os = "macos")))]
pub fn read() -> Option<Task<Option<ClipboardFiles>>> {
    None
}