//! Native theme panels run on the AppKit event-loop thread.

use std::path::PathBuf;

use iced::{Task, window};
use objc2_app_kit::{NSModalResponseOK, NSOpenPanel, NSSavePanel};
use objc2_foundation::{MainThreadMarker, NSArray, NSString};
use rc_engine::settings::themes::FILE_EXTENSION;

pub fn open() -> Task<Option<PathBuf>> {
    pick(|mtm| {
        let panel = NSOpenPanel::openPanel(mtm);
        panel.setCanChooseFiles(true);
        panel.setCanChooseDirectories(false);
        panel.setAllowsMultipleSelection(false);
        run(&panel)
    })
}

pub fn save(name: String) -> Task<Option<PathBuf>> {
    pick(move |mtm| {
        let panel = NSSavePanel::savePanel(mtm);
        panel.setCanCreateDirectories(true);
        panel.setExtensionHidden(false);
        panel.setNameFieldStringValue(&NSString::from_str(&name));
        run(&panel)
    })
}

fn pick(
    choose: impl Fn(MainThreadMarker) -> Option<PathBuf> + Send + Clone + 'static,
) -> Task<Option<PathBuf>> {
    window::oldest().then(move |id| {
        let Some(id) = id else {
            return Task::done(None);
        };
        let choose = choose.clone();
        window::run(id, move |_| MainThreadMarker::new().and_then(choose))
    })
}

fn run(panel: &NSSavePanel) -> Option<PathBuf> {
    // Match the application picker without adding a UniformTypeIdentifiers dependency.
    #[allow(deprecated)]
    panel.setAllowedFileTypes(Some(&NSArray::from_retained_slice(&[NSString::from_str(
        FILE_EXTENSION,
    )])));
    panel.setAllowsOtherFileTypes(false);
    if panel.runModal() != NSModalResponseOK {
        return None;
    }
    // AppKit confirms replacement for this exact URL. Never append an extension afterwards.
    let path = PathBuf::from(panel.URL()?.path()?.to_string());
    path.extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case(FILE_EXTENSION))
        .then_some(path)
}
