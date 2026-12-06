//! Choose a terminal application bundle on Iced's event-loop thread.

use std::path::{Path, PathBuf};

use iced::{Task, window};
use objc2_app_kit::{NSModalResponseOK, NSOpenPanel};
use objc2_foundation::{MainThreadMarker, NSArray, NSString, NSURL};

pub fn pick(current: String) -> Task<Option<PathBuf>> {
    window::oldest().then(move |id| {
        let Some(id) = id else {
            return Task::done(None);
        };
        let current = current.clone();
        window::run(id, move |_| choose(&current))
    })
}

fn choose(current: &str) -> Option<PathBuf> {
    let mtm = MainThreadMarker::new()?;
    let panel = NSOpenPanel::openPanel(mtm);
    panel.setCanChooseFiles(true);
    panel.setCanChooseDirectories(false);
    panel.setAllowsMultipleSelection(false);
    panel.setTreatsFilePackagesAsDirectories(false);
    // The older type API avoids introducing a separate UniformTypeIdentifiers dependency.
    #[allow(deprecated)]
    panel.setAllowedFileTypes(Some(&NSArray::from_retained_slice(&[NSString::from_str(
        "app",
    )])));
    let directory = Path::new(current)
        .parent()
        .filter(|path| path.is_absolute())
        .unwrap_or(Path::new("/Applications"));
    panel.setDirectoryURL(Some(&NSURL::fileURLWithPath(&NSString::from_str(
        &directory.to_string_lossy(),
    ))));
    if panel.runModal() != NSModalResponseOK {
        return None;
    }
    let path = PathBuf::from(panel.URL()?.path()?.to_string());
    (path.extension().is_some_and(|ext| ext == "app")).then_some(path)
}
