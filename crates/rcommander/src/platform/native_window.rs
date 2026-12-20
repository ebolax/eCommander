//! Keep AppKit window tabs out of the View menu. Panel tabs belong to eCommander.

use iced::{Task, window};
use objc2::rc::Retained;
use objc2_app_kit::{NSView, NSWindowTabbingMode};
use objc2_foundation::MainThreadMarker;
use raw_window_handle::RawWindowHandle;

/// Configure each window before attaching the menu or showing a separate dialog.
pub fn open(settings: window::Settings) -> (window::Id, Task<window::Id>) {
    let (id, opened) = window::open(settings);
    let configured = opened.then(|id| {
        window::run(id, move |window| {
            if let Some(mtm) = MainThreadMarker::new()
                && let Some(view) = native_view(window, mtm)
                && let Some(native) = view.window()
            {
                native.setTabbingMode(NSWindowTabbingMode::Disallowed);
            }
            id
        })
    });
    (id, configured)
}

#[allow(unsafe_code, reason = "borrow the AppKit view from Iced's live window")]
pub(super) fn native_view(
    window: &dyn window::Window,
    _mtm: MainThreadMarker,
) -> Option<Retained<NSView>> {
    let RawWindowHandle::AppKit(handle) = window.window_handle().ok()?.as_raw() else {
        return None;
    };
    // SAFETY: Called only on Iced's main thread with a borrowed live AppKit view.
    unsafe { Retained::retain(handle.ns_view.as_ptr().cast::<NSView>()) }
}
