//! Files on the clipboard as in Total Commander and the Explorer (RC-080-01): Copy/Cut writes
//! the panel's files to the clipboard, Paste reads them and copies/moves the files into the
//! active panel's folder through the operations queue. Remote entries are fetched first and can
//! only be copied.
//!
//! Windows: uses `CF_HDROP` with "Preferred DropEffect" (see `windows/clipboard.rs`).
//! macOS: uses `NSPasteboard` with `NSFilenamesPboardType` via `arboard`.
//! Linux: not implemented (returns None).

use std::path::PathBuf;

use iced::Task;
use arboard::Clipboard;

/// Files on the clipboard, and whether they were cut (to be moved) rather than copied.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipboardFiles {
    pub paths: Vec<PathBuf>,
    pub cut: bool,
}

/// Whether this system has files on its clipboard at all.
pub const AVAILABLE: bool = cfg!(windows) || cfg!(target_os = "macos");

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
    let paths = files.paths;
    let _cut = files.cut; // not stored on macOS (arboard limitation)
    Some(Task::future(async move {
        let mut clipboard = match Clipboard::new() {
            Ok(c) => c,
            Err(e) => {
                tracing::error!(error = %e, "Failed to create clipboard");
                return false;
            }
        };
        let urls: Vec<String> = paths
            .iter()
            .map(|p| format!("file://{}", p.to_string_lossy()))
            .collect();
        tracing::debug!(urls = ?urls, "Writing files to clipboard");
        // Note: arboard's Set builder consumes self, so we can only set one format.
        // We set the file list; cut/copy info is not stored separately.
        match clipboard.set().file_list(&urls) {
            Ok(()) => {
                tracing::debug!("Successfully wrote files to clipboard");
                true
            }
            Err(e) => {
                tracing::error!(error = %e, "Failed to write files to clipboard");
                false
            }
        }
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
    Some(Task::future(async {
        let mut clipboard = match Clipboard::new() {
            Ok(c) => c,
            Err(e) => {
                tracing::error!(error = %e, "Failed to create clipboard for read");
                return None;
            }
        };
        match clipboard.get().file_list() {
            Ok(files) if !files.is_empty() => {
                tracing::debug!(files = ?files, "Read files from clipboard");
                // Check if it was a cut operation
                let cut = clipboard.get().text().map(|t| t == "cut").unwrap_or(false);
                let paths = files
                    .into_iter()
                    .filter_map(|url| {
                        Some(url.strip_prefix("file://").ok()?.into())
                    })
                    .collect();
                Some(ClipboardFiles { paths, cut })
            }
            Err(e) => {
                tracing::error!(error = %e, "Failed to read files from clipboard");
                None
            }
            _ => None,
        }
    }))
}

/// The files on the clipboard, if it holds any. `None` where the system has no such clipboard.
#[cfg(all(not(windows), not(target_os = "macos")))]
pub fn read() -> Option<Task<Option<ClipboardFiles>>> {
    None
}