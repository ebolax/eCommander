//! AppKit objects never leave Iced's main-thread window callback (RC-080-01).
//! The only raw pointer is the NSView borrowed from the live window's raw handle.

#![allow(
    unsafe_code,
    reason = "AppKit protocol implementation and borrowed native window handle"
)]

use std::{cell::RefCell, path::PathBuf};

use iced::window;
use objc2::{
    AnyThread, DefinedClass, MainThreadOnly, Message, define_class, msg_send, rc::Retained,
    runtime::ProtocolObject,
};
use objc2_app_kit::{
    NSApplication, NSDragOperation, NSDraggingContext, NSDraggingItem, NSDraggingSession,
    NSDraggingSource, NSEvent, NSEventModifierFlags, NSEventType, NSView, NSWorkspace,
};
use objc2_foundation::{
    MainThreadMarker, NSArray, NSObject, NSObjectProtocol, NSPoint, NSRect, NSSize, NSURL,
};
use raw_window_handle::RawWindowHandle;
use tokio::sync::oneshot;

use super::{DragOutcome, Pointer};

type Completion = oneshot::Sender<DragOutcome>;

// AppKit's source must outlive the asynchronous session. Retain only the active source, and
// release it on completion; no window delegate or winit view method is replaced.
thread_local! {
    static ACTIVE: RefCell<Option<Retained<DragSource>>> = const { RefCell::new(None) };
}

define_class!(
    // SAFETY: NSObject has no subclass requirements; all callbacks run on the main thread.
    #[unsafe(super(NSObject))]
    #[name = "ECommanderFileDragSource"]
    #[thread_kind = MainThreadOnly]
    #[ivars = RefCell<Option<Completion>>]
    struct DragSource;

    // SAFETY: NSObjectProtocol adds no requirements.
    unsafe impl NSObjectProtocol for DragSource {}

    // SAFETY: The selectors and argument types match NSDraggingSource.
    unsafe impl NSDraggingSource for DragSource {
        #[unsafe(method(draggingSession:sourceOperationMaskForDraggingContext:))]
        fn operations(&self, _session: &NSDraggingSession, _context: NSDraggingContext) -> NSDragOperation {
            // A receiver may copy the file URLs. Do not advertise Move/Delete: those require
            // source-side deletion, which belongs to rc-ops, never an AppKit callback.
            NSDragOperation::Copy
        }

        #[unsafe(method(draggingSession:endedAtPoint:operation:))]
        fn ended(&self, _session: &NSDraggingSession, _point: NSPoint, _operation: NSDragOperation) {
            // Keep self alive until this callback returns, even after releasing ACTIVE.
            let _keep_alive = self.retain();
            if let Some(sender) = self.ivars().borrow_mut().take() {
                let _ = sender.send(DragOutcome::Ended);
            }
            ACTIVE.set(None);
        }
    }
);

fn view(window: &dyn window::Window, _mtm: MainThreadMarker) -> Option<Retained<NSView>> {
    let RawWindowHandle::AppKit(handle) = window.window_handle().ok()?.as_raw() else {
        return None;
    };
    // SAFETY: Iced lends the live AppKit view on the event-loop thread for this callback.
    unsafe { Retained::retain(handle.ns_view.as_ptr().cast::<NSView>()) }
}

pub(super) fn start(
    window: &dyn window::Window,
    paths: Vec<PathBuf>,
) -> Result<oneshot::Receiver<DragOutcome>, DragOutcome> {
    let mtm = MainThreadMarker::new().ok_or(DragOutcome::Failed)?;
    if NSEvent::pressedMouseButtons() & 1 == 0 {
        return Err(DragOutcome::NotHeld);
    }
    if ACTIVE.with_borrow(Option::is_some) || paths.is_empty() {
        return Err(DragOutcome::Failed);
    }
    let view = view(window, mtm).ok_or(DragOutcome::Failed)?;
    let native_window = view.window().ok_or(DragOutcome::Failed)?;
    // Iced schedules this callback after the mouse event, so currentEvent may already be a
    // wake-up event. Build the initiating event from the still-held button and native position.
    let location = native_window.mouseLocationOutsideOfEventStream();
    let timestamp = NSApplication::sharedApplication(mtm)
        .currentEvent()
        .map_or(0.0, |event| event.timestamp());
    let event = NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(
        NSEventType::LeftMouseDown, location, NSEvent::modifierFlags_class(), timestamp,
        native_window.windowNumber(), None, 0, 1, 1.0,
    ).ok_or(DragOutcome::Failed)?;
    let at = view.convertPoint_fromView(location, None);
    let workspace = NSWorkspace::sharedWorkspace();
    let mut items = Vec::with_capacity(paths.len());
    let mut filenames = Vec::with_capacity(paths.len());
    for (index, path) in paths.iter().enumerate() {
        if !path.is_absolute() {
            return Err(DragOutcome::Failed);
        }
        // NSURL preserves spaces, Unicode and non-UTF-8 filesystem bytes without URL guessing.
        let url = NSURL::from_file_path(path).ok_or(DragOutcome::Failed)?;
        let item = NSDraggingItem::initWithPasteboardWriter(
            NSDraggingItem::alloc(),
            ProtocolObject::from_ref(&*url),
        );
        let icon_path = url.path().ok_or(DragOutcome::Failed)?;
        let icon = workspace.iconForFile(&icon_path);
        filenames.push(icon_path);
        let offset = (index.min(3) * 4) as f64;
        let frame = NSRect::new(
            NSPoint::new(at.x + offset, at.y + offset),
            NSSize::new(32.0, 32.0),
        );
        // SAFETY: NSImage is an accepted dragging image; the frame is in this view's coordinates.
        unsafe { item.setDraggingFrame_contents(frame, Some(&icon)) };
        items.push(item);
    }
    // Resolving many Finder icons can outlast the press; never drop at a stale position.
    if NSEvent::pressedMouseButtons() & 1 == 0 {
        return Err(DragOutcome::NotHeld);
    }
    let (sender, receiver) = oneshot::channel();
    let allocated = DragSource::alloc(mtm).set_ivars(RefCell::new(Some(sender)));
    // SAFETY: NSObject's init initializes the allocated subclass; its ivars are already set.
    let source: Retained<DragSource> = unsafe { msg_send![super(allocated), init] };
    ACTIVE.set(Some(source.clone()));
    let session = view.beginDraggingSessionWithItems_event_source(
        &NSArray::from_retained_slice(&items),
        &event,
        ProtocolObject::from_ref(&*source),
    );
    legacy_filenames(&session, &filenames);
    session.setAnimatesToStartingPositionsOnCancelOrFail(true);
    Ok(receiver)
}

#[allow(
    deprecated,
    reason = "winit 0.30 receives file drops through NSFilenamesPboardType only"
)]
fn legacy_filenames(
    session: &NSDraggingSession,
    filenames: &[Retained<objc2_foundation::NSString>],
) {
    // winit's window delegate reads this aggregate format, including every selected file.
    // Add it to this session's drag pasteboard without clearing the modern per-item file URLs
    // or touching the general clipboard (which belongs to clipboard_files.rs).
    let board = session.draggingPasteboard();
    // SAFETY: The owner is nil and an NSArray of NSString is a valid filenames property list.
    let written = unsafe {
        let kind = objc2_app_kit::NSFilenamesPboardType;
        board.addTypes_owner(&NSArray::from_slice(&[kind]), None);
        board.setPropertyList_forType(&NSArray::from_retained_slice(filenames), kind)
    };
    if !written {
        tracing::warn!("the native drag could not add winit's legacy file list");
    }
}

pub(super) fn pointer(window: &dyn window::Window) -> Option<Pointer> {
    let mtm = MainThreadMarker::new()?;
    let view = view(window, mtm)?;
    let native_window = view.window()?;
    let at = view.convertPoint_fromView(native_window.mouseLocationOutsideOfEventStream(), None);
    let bounds = view.bounds();
    normalized(
        at,
        bounds,
        view.isFlipped(),
        NSEvent::modifierFlags_class().contains(NSEventModifierFlags::Shift),
    )
}

fn normalized(at: NSPoint, bounds: NSRect, flipped: bool, shift: bool) -> Option<Pointer> {
    if bounds.size.width <= 0.0 || bounds.size.height <= 0.0 {
        return None;
    }
    let across = (at.x - bounds.origin.x) / bounds.size.width;
    let down = (at.y - bounds.origin.y) / bounds.size.height;
    Some(Pointer {
        across: across as f32,
        down: if flipped { down } else { 1.0 - down } as f32,
        shift,
    })
}

#[cfg(test)]
#[path = "native_tests.rs"]
mod tests;
