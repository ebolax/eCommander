//! Files on the clipboard as in Total Commander and the Explorer (RC-080-01): Copy/Cut writes
//! the panel's files to the clipboard, Paste reads them and copies/moves the files into the
//! active panel's folder through the operations queue. Remote entries are fetched first and can
//! only be copied.
//!
//! macOS: `NSPasteboard` file URLs through `arboard`. It takes plain paths and turns them into
//! `NSURL`s itself, and its builder carries only one format per operation - writing a text mark
//! would clear the file list, because `Set::text` calls `clearContents` first - so a cut cannot
//! be marked on the pasteboard. What this app last cut is kept here instead and trusted only
//! while the pasteboard still holds those same paths, so a copy made in the Finder pastes as a
//! copy.
//!
//! Windows read `CF_HDROP` with a "Preferred DropEffect", which is how the Explorer marks a cut;
//! that half went with the platform support.

use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

use iced::Task;

use crate::recover::LockOrRecover as _;

/// Types supplied to file Services. Legacy names are protocol identifiers required by Finder
/// and older providers, not UI strings; the general Copy/Cut/Paste path remains arboard's.
pub(super) const SERVICE_TYPES: [&str; 4] = [
    "public.file-url",
    "NSFilenamesPboardType",
    "public.utf8-plain-text",
    "NSStringPboardType",
];

pub(super) fn file_service_type(value: &str) -> bool {
    SERVICE_TYPES.contains(&value)
}

pub(super) fn service_types()
-> objc2::rc::Retained<objc2_foundation::NSArray<objc2_foundation::NSString>> {
    let names: Vec<_> = SERVICE_TYPES
        .iter()
        .map(|name| objc2_foundation::NSString::from_str(name))
        .collect();
    objc2_foundation::NSArray::from_retained_slice(&names)
}

/// A service receives its own pasteboard; never replace the person's general clipboard.
#[allow(
    unsafe_code,
    reason = "Foundation property lists and pasteboard owner require typed native interop"
)]
pub(super) fn write_service_files(board: &objc2_app_kit::NSPasteboard, paths: &[PathBuf]) -> bool {
    use objc2::{rc::Retained, runtime::ProtocolObject};
    use objc2_app_kit::{NSPasteboard, NSPasteboardWriting};
    use objc2_foundation::{NSArray, NSString, NSURL};
    if paths.is_empty() || board == &*NSPasteboard::generalPasteboard() {
        return false;
    }
    let Some(urls): Option<Vec<_>> = paths.iter().map(NSURL::from_file_path).collect() else {
        return false;
    };
    let Some(filenames): Option<Vec<_>> = urls.iter().map(|url| url.path()).collect() else {
        return false;
    };
    let writers: Vec<Retained<ProtocolObject<dyn NSPasteboardWriting>>> = urls
        .into_iter()
        .map(ProtocolObject::from_retained)
        .collect();
    board.clearContents();
    if !board.writeObjects(&NSArray::from_retained_slice(&writers)) {
        return false;
    }
    let filenames = NSArray::from_retained_slice(&filenames);
    // SAFETY: Nil has no owner lifetime; an NSArray of NSString is Finder's filenames plist.
    let files_written = unsafe {
        board.addTypes_owner(&service_types(), None);
        board.setPropertyList_forType(&filenames, &NSString::from_str("NSFilenamesPboardType"))
    };
    let text = filenames
        .iter()
        .map(|name| name.to_string())
        .collect::<Vec<_>>()
        .join("\n");
    let text = NSString::from_str(&text);
    let modern = board.setString_forType(&text, &NSString::from_str("public.utf8-plain-text"));
    let legacy = board.setString_forType(&text, &NSString::from_str("NSStringPboardType"));
    files_written && modern && legacy
}

/// Finder advertises this built-in service in its Info.plist. It opens real Finder info windows
/// without shell quoting, AppleScript or an Automation permission request.
pub(super) fn finder_info(paths: &[PathBuf]) -> bool {
    use objc2_app_kit::{NSPasteboard, NSPerformService};
    use objc2_foundation::NSString;
    let board =
        NSPasteboard::pasteboardWithName(&NSString::from_str("org.ebolax.ecommander.finder-info"));
    write_service_files(&board, paths)
        && NSPerformService(&NSString::from_str("Finder/Show Info"), Some(&board))
}

/// Files on the clipboard, and whether they were cut (to be moved) rather than copied.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipboardFiles {
    pub paths: Vec<PathBuf>,
    pub cut: bool,
}

/// Whether this system has files on its clipboard at all: macOS, through `arboard`.
pub const AVAILABLE: bool = true;

/// The paths this app last cut, which the pasteboard cannot carry (RC-080-01, see the module
/// docs). Nothing else writes it, so a poisoned lock holds the same value: it is taken and the
/// poison cleared.
fn last_cut() -> &'static Mutex<Option<Vec<PathBuf>>> {
    static LAST_CUT: OnceLock<Mutex<Option<Vec<PathBuf>>>> = OnceLock::new();
    LAST_CUT.get_or_init(|| Mutex::new(None))
}

/// Puts `files` on the clipboard; whether it took them.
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
                clipboard
                    .set()
                    .file_list(&resolved)
                    .map_err(|error| tracing::error!(%error, "the clipboard refused the file list"))
            })
            .is_ok();
        if wrote {
            // A copy spends an earlier cut, so a later paste cannot move those files.
            *last_cut().lock_or_recover("clipboard.cut") = cut.then_some(resolved);
        }
        wrote
    }))
}

/// The files on the clipboard, if it holds any.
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
        Some(ClipboardFiles {
            paths,
            cut: remembered,
        })
    }))
}
