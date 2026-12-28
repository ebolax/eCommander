//! Files on the clipboard as in Total Commander and the Explorer (RC-080-01): Copy/Cut writes
//! the panel's files to the clipboard, Paste reads them and copies/moves the files into the
//! active panel's folder through the operations queue. Remote entries are fetched first and can
//! only be copied.
//!
//! macOS writes standard `NSURL` objects to `NSPasteboard`. While we still own the same
//! pasteboard generation, Paste reuses the paths we published rather than asking AppKit to
//! import those URLs (and their sandbox extensions) back into the process. Foreign clipboard
//! contents retain arboard's native file-URL reader. Cut is process-local and spent by a paste;
//! an ownership change invalidates it even when another app copies the same paths.

use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

use iced::Task;

use crate::recover::LockOrRecover as _;

/// Types supplied to file Services. Legacy names are protocol identifiers required by Finder
/// and older providers, not UI strings; general Copy/Cut/Paste also uses standard file URLs.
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

/// Whether the platform supports native file URLs on its clipboard.
pub const AVAILABLE: bool = true;

/// Paths published by this process, identified by the generation returned when taking ownership.
struct OwnedFiles {
    generation: isize,
    files: ClipboardFiles,
}

fn own_files() -> &'static Mutex<Option<OwnedFiles>> {
    static OWN: OnceLock<Mutex<Option<OwnedFiles>>> = OnceLock::new();
    OWN.get_or_init(|| Mutex::new(None))
}

/// Import native objects only when the clipboard no longer belongs to this process. Checking
/// the generation twice also rejects an ownership change while the remembered paths are read.
fn read_current(
    own: &Mutex<Option<OwnedFiles>>,
    change_count: impl Fn() -> isize,
    import: impl FnOnce() -> Option<Vec<PathBuf>>,
) -> Option<ClipboardFiles> {
    let generation = change_count();
    let remembered = {
        let mut guard = own.lock_or_recover("clipboard.files");
        if let Some(owned) = guard
            .as_mut()
            .filter(|owned| owned.generation == generation)
        {
            let files = owned.files.clone();
            owned.files.cut = false;
            Some(files)
        } else {
            *guard = None;
            None
        }
    };
    if let Some(files) = remembered.filter(|_| change_count() == generation) {
        return Some(files);
    }
    import()
        .filter(|paths| !paths.is_empty())
        .map(|paths| ClipboardFiles { paths, cut: false })
}

/// Capture ownership at clearContents, not after writing: another process may replace the
/// clipboard before write returns. Its generation must never be associated with our paths.
fn publish_files(board: &objc2_app_kit::NSPasteboard, paths: &[PathBuf]) -> Option<isize> {
    use objc2::{rc::Retained, runtime::ProtocolObject};
    use objc2_app_kit::NSPasteboardWriting;
    use objc2_foundation::{NSArray, NSURL};

    let urls: Vec<_> = paths
        .iter()
        .map(NSURL::from_file_path)
        .collect::<Option<_>>()?;
    let writers: Vec<Retained<ProtocolObject<dyn NSPasteboardWriting>>> = urls
        .into_iter()
        .map(ProtocolObject::from_retained)
        .collect();
    let generation = board.clearContents();
    board
        .writeObjects(&NSArray::from_retained_slice(&writers))
        .then_some(generation)
}

/// Puts `files` on the clipboard; whether it took them.
pub fn write(files: ClipboardFiles) -> Option<Task<bool>> {
    let paths = files.paths;
    let cut = files.cut;
    Some(Task::future(async move {
        // Resolve paths before publishing, naming any missing files instead of silently
        // dropping them from the clipboard.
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
        let Some(board) = general_board() else {
            return false;
        };
        let generation = publish_files(&board, &resolved);
        *own_files().lock_or_recover("clipboard.files") = generation.map(|generation| OwnedFiles {
            generation,
            files: ClipboardFiles {
                paths: resolved,
                cut,
            },
        });
        if generation.is_none() {
            tracing::error!("the clipboard refused the file list");
        }
        generation.is_some()
    }))
}

// Check advertised types only. Opening a menu must never consume a cut or decode an image.
const IMAGES: &[&str] = &[
    "public.png",
    "public.tiff",
    "public.jpeg",
    "com.compuserve.gif",
    "org.webmproject.webp",
    "com.microsoft.bmp",
];

fn supported(kind: &str) -> bool {
    file_service_type(kind) || IMAGES.contains(&kind)
}

#[allow(
    unsafe_code,
    reason = "The generated non-null binding panics when the pasteboard service is unavailable"
)]
fn general_board() -> Option<objc2::rc::Retained<objc2_app_kit::NSPasteboard>> {
    use objc2::{ClassType, msg_send};
    use objc2_app_kit::NSPasteboard;
    // SAFETY: +generalPasteboard takes no arguments and returns an autoreleased
    // NSPasteboard. Accept nil as well, e.g. in a process without a GUI session.
    unsafe { msg_send![NSPasteboard::class(), generalPasteboard] }
}

/// AppKit can mutate its shared type cache even during a read. Serialize the
/// query and take a snapshot before another menu or paste reads the same board.
/// Never hold this lock while fetching data from another app or decoding images.
fn pasteboard_types(board: &objc2_app_kit::NSPasteboard) -> Vec<String> {
    static TYPES: Mutex<()> = Mutex::new(());
    let _guard = TYPES.lock_or_recover("clipboard.types");
    board
        .types()
        .map(|types| types.iter().map(|kind| kind.to_string()).collect())
        .unwrap_or_default()
}

pub fn can_paste() -> bool {
    general_board().is_some_and(|board| pasteboard_types(&board).iter().any(|kind| supported(kind)))
}

pub enum Content {
    Files(ClipboardFiles),
    Image(image::DynamicImage),
    Text(String),
}

/// File URLs take precedence over any image preview Finder supplied with them.
/// Decode on the blocking pool, keeping native objects on the reading thread.
pub fn read() -> Result<Option<Content>, ()> {
    use objc2_foundation::NSString;
    let Some(board) = general_board() else {
        return Ok(None);
    };
    let generation = board.changeCount();
    if let Some(files) = read_current(
        own_files(),
        || board.changeCount(),
        || arboard::Clipboard::new().ok()?.get().file_list().ok(),
    ) {
        return Ok(Some(Content::Files(files)));
    }
    let types = pasteboard_types(&board);
    if let Some(image) = read_image(|kind| {
        let name = NSString::from_str(kind);
        if !types.iter().any(|ty| ty == kind) {
            return None;
        }
        let data = board.dataForType(&name)?;
        (board.changeCount() == generation).then(|| data.to_vec())
    })? {
        return Ok(Some(image));
    }
    // Read plain text only after file URLs and image representations have been ruled out.
    for kind in ["public.utf8-plain-text", "NSStringPboardType"] {
        let name = NSString::from_str(kind);
        if types.iter().any(|ty| ty == kind)
            && let Some(text) = board.stringForType(&name)
            && board.changeCount() == generation
            && !text.is_empty()
        {
            return Ok(Some(Content::Text(text.to_string())));
        }
    }
    Ok(None)
}

fn read_image(mut bytes: impl FnMut(&str) -> Option<Vec<u8>>) -> Result<Option<Content>, ()> {
    let mut result = Ok(None);
    for kind in IMAGES {
        let Some(data) = bytes(kind) else { continue };
        result = Err(());
        if let Ok(image) = image::load_from_memory(&data) {
            return Ok(Some(Content::Image(image)));
        }
    }
    result
}

#[cfg(test)]
#[path = "clipboard_files_tests.rs"]
mod tests;
