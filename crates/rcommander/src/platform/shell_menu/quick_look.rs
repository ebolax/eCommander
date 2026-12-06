//! The shared Quick Look panel obtains its selection through an AppKit responder controller.

#![allow(
    unsafe_code,
    reason = "QuickLookUI selectors and main-thread responder-chain integration"
)]

use std::cell::RefCell;

use objc2::{
    DefinedClass, MainThreadOnly, Message, class, define_class, msg_send, rc::Retained,
    runtime::AnyObject,
};
use objc2_app_kit::{NSApplication, NSResponder, NSWindow};
use objc2_foundation::{MainThreadMarker, NSObjectProtocol, NSURL};

// Load the public framework without adding another generated binding dependency.
#[link(name = "QuickLookUI", kind = "framework")]
unsafe extern "C" {}

thread_local! {
    // Quick Look's data source is unretained, so it must outlive menu tracking.
    static ACTIVE: RefCell<Option<PreviewScope>> = const { RefCell::new(None) };
}

struct Selection {
    urls: Vec<Retained<NSURL>>,
}

define_class!(
    // SAFETY: NSResponder adds no subclass requirements; AppKit calls these on the main thread.
    #[unsafe(super(NSResponder))]
    #[name = "ECommanderQuickLookResponder"]
    #[thread_kind = MainThreadOnly]
    #[ivars = Selection]
    struct PreviewResponder;

    unsafe impl NSObjectProtocol for PreviewResponder {}

    impl PreviewResponder {
        #[unsafe(method(acceptsFirstResponder))]
        fn accepts_first_responder(&self) -> bool { true }

        #[unsafe(method(acceptsPreviewPanelControl:))]
        fn accepts(&self, _panel: &AnyObject) -> bool { true }

        #[unsafe(method(beginPreviewPanelControl:))]
        fn begin(&self, panel: &AnyObject) {
            // SAFETY: Quick Look invokes this only after granting this responder control.
            unsafe {
                let _: () = msg_send![panel, setDataSource: self];
                let _: () = msg_send![panel, reloadData];
                let _: () = msg_send![panel, setCurrentPreviewItemIndex: 0_isize];
            }
        }

        #[unsafe(method(endPreviewPanelControl:))]
        fn end(&self, panel: &AnyObject) {
            // SAFETY: Clear the unretained data source while this controller is still alive.
            unsafe { let _: () = msg_send![panel, setDataSource: None::<&AnyObject>]; }
        }

        #[unsafe(method(numberOfPreviewItemsInPreviewPanel:))]
        fn count(&self, _panel: &AnyObject) -> isize { self.ivars().urls.len() as isize }

        #[unsafe(method_id(previewPanel:previewItemAtIndex:))]
        fn item(&self, _panel: &AnyObject, index: isize) -> Option<Retained<NSURL>> {
            usize::try_from(index).ok().and_then(|index| self.ivars().urls.get(index).cloned())
        }
    }
);

struct PreviewScope {
    window: Retained<NSWindow>,
    previous: Option<Retained<NSResponder>>,
    controller: Retained<PreviewResponder>,
}

impl PreviewScope {
    fn detach(&self) {
        let controller: &NSResponder = &self.controller;
        if self.window.firstResponder().as_deref() == Some(controller) {
            self.window.makeFirstResponder(self.previous.as_deref());
        }
        // SAFETY: Detach the temporary responder before releasing its saved successor.
        unsafe { self.controller.setNextResponder(None) };
    }
}

impl Drop for PreviewScope {
    fn drop(&mut self) {
        self.detach();
    }
}

pub(super) fn show(window: &NSWindow, urls: &[Retained<NSURL>], mtm: MainThreadMarker) -> bool {
    if urls.is_empty() {
        return false;
    }
    // SAFETY: These are public QLPreviewPanel selectors, called on Iced's AppKit thread.
    let panel: Option<Retained<AnyObject>> =
        unsafe { msg_send![class!(QLPreviewPanel), sharedPreviewPanel] };
    let Some(panel) = panel else { return false };
    // End the previous session before releasing its unretained data source.
    unsafe {
        let _: () = msg_send![&*panel, orderOut: None::<&AnyObject>];
    }
    let old = ACTIVE.take();
    if let Some(old) = &old {
        old.detach();
        // SAFETY: Negotiate away from the old controller while its data source is still alive.
        unsafe {
            let _: () = msg_send![&*panel, updateController];
        }
    }
    drop(old);
    let allocated = PreviewResponder::alloc(mtm).set_ivars(Selection {
        urls: urls.to_vec(),
    });
    // SAFETY: Ivars are installed before NSResponder initialization.
    let controller: Retained<PreviewResponder> = unsafe { msg_send![super(allocated), init] };
    let previous = window.firstResponder();
    // SAFETY: Keep Iced's responder in the chain so ordinary input still reaches its view.
    unsafe {
        controller.setNextResponder(previous.as_deref());
    }
    if !window.makeFirstResponder(Some(&controller)) {
        // SAFETY: The temporary controller was not installed and must not retain a chain link.
        unsafe { controller.setNextResponder(None) };
        return false;
    }
    ACTIVE.set(Some(PreviewScope {
        window: window.retain(),
        previous,
        controller: controller.clone(),
    }));
    window.makeKeyWindow();
    // Do not show an empty Quick Look panel if the process has no usable AppKit window.
    // This also permits native probes to fail safely in a restricted command environment.
    let app = NSApplication::sharedApplication(mtm);
    if app.keyWindow().is_none() && app.mainWindow().is_none() {
        ACTIVE.set(None);
        return false;
    }
    // Let Quick Look negotiate control; never call begin/endPreviewPanelControl ourselves.
    unsafe {
        let _: () = msg_send![&*panel, updateController];
        // A hidden panel may defer discovery until presentation. Keep its controller alive
        // and let AppKit deliver beginPreviewPanelControl instead of rejecting it too early.
        let _: () = msg_send![&*panel, makeKeyAndOrderFront: None::<&AnyObject>];
    }
    true
}

#[cfg(test)]
#[path = "quick_look_tests.rs"]
mod tests;
