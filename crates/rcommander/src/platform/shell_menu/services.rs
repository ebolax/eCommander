//! A temporary file-selection responder makes the system Services menu context-sensitive.
//! Its responder chain and the main menu's Services attachment are restored when tracking ends.

#![allow(
    unsafe_code,
    reason = "AppKit responder selectors and borrowed responder chain"
)]

use std::{cell::Cell, path::PathBuf};

use objc2::{DefinedClass, MainThreadOnly, Message, define_class, msg_send, rc::Retained};
use objc2_app_kit::{
    NSApplication, NSMenu, NSMenuItem, NSPasteboard, NSResponder, NSServicesMenuRequestor, NSWindow,
};
use objc2_foundation::{MainThreadMarker, NSArray, NSObject, NSObjectProtocol, NSString};

use crate::platform::clipboard_files;

pub(super) struct Selection {
    pub paths: Vec<PathBuf>,
    pub chosen: Cell<Option<usize>>,
    pub service_used: Cell<bool>,
}

define_class!(
    // SAFETY: NSResponder imposes no additional subclass requirements; callbacks are main-thread.
    #[unsafe(super(NSResponder))]
    #[name = "ECommanderFileContextResponder"]
    #[thread_kind = MainThreadOnly]
    #[ivars = Selection]
    pub(super) struct FileResponder;

    unsafe impl NSObjectProtocol for FileResponder {}

    impl FileResponder {
        #[unsafe(method(acceptsFirstResponder))]
        fn accepts(&self) -> bool { true }

        #[unsafe(method(chooseFileContextItem:))]
        fn choose(&self, item: &NSMenuItem) {
            self.ivars().chosen.set(usize::try_from(item.tag()).ok());
        }

        #[unsafe(method_id(validRequestorForSendType:returnType:))]
        fn requestor(&self, send: Option<&NSString>, receive: Option<&NSString>) -> Option<Retained<NSObject>> {
            // File services may consume paths, but cannot replace an editor's selection.
            if send.is_some_and(|kind| clipboard_files::file_service_type(&kind.to_string()))
                && receive.is_none_or(|kind| kind.length() == 0)
            {
                Some(self.retain().into_super().into_super())
            } else {
                None
            }
        }
    }

    // SAFETY: The method signature is the formal Services requestor protocol's.
    unsafe impl NSServicesMenuRequestor for FileResponder {
        #[unsafe(method(writeSelectionToPasteboard:types:))]
        fn write_selection(&self, board: &NSPasteboard, _types: &NSArray<NSString>) -> bool {
            let written = clipboard_files::write_service_files(board, &self.ivars().paths);
            self.ivars().service_used.set(written);
            written
        }
    }
);

impl FileResponder {
    pub(super) fn new(mtm: MainThreadMarker, paths: Vec<PathBuf>) -> Retained<Self> {
        let allocated = Self::alloc(mtm).set_ivars(Selection {
            paths,
            chosen: Cell::new(None),
            service_used: Cell::new(false),
        });
        // SAFETY: The superclass initializes this subclass, whose ivars are already installed.
        unsafe { msg_send![super(allocated), init] }
    }
}

pub(super) struct ServicesScope {
    app: Retained<NSApplication>,
    window: Retained<NSWindow>,
    previous: Option<Retained<NSResponder>>,
    menu: Option<Retained<NSMenu>>,
    target: Retained<FileResponder>,
}

impl ServicesScope {
    pub(super) fn attach(
        window: Retained<NSWindow>,
        target: Retained<FileResponder>,
        services: &NSMenu,
        mtm: MainThreadMarker,
    ) -> Option<Self> {
        let app = NSApplication::sharedApplication(mtm);
        let previous = window.firstResponder();
        // SAFETY: Both the previous responder and the temporary target are retained by this scope.
        unsafe { target.setNextResponder(previous.as_deref()) };
        if !window.makeFirstResponder(Some(&target)) {
            return None;
        }
        let menu = app.servicesMenu();
        app.registerServicesMenuSendTypes_returnTypes(
            &clipboard_files::service_types(),
            &NSArray::new(),
        );
        app.setServicesMenu(Some(services));
        Some(Self {
            app,
            window,
            previous,
            menu,
            target,
        })
    }
}

impl Drop for ServicesScope {
    fn drop(&mut self) {
        self.app.setServicesMenu(self.menu.as_deref());
        let target: &NSResponder = &self.target;
        if self.window.firstResponder().as_deref() == Some(target) {
            self.window.makeFirstResponder(self.previous.as_deref());
        }
        // SAFETY: Nothing should follow a temporary responder once it is detached.
        unsafe { self.target.setNextResponder(None) };
    }
}
