//! A modal macOS color wheel, owned and run on Iced's event-loop thread. Only RGB
//! leaves AppKit; native targets and the panel stay retained until the modal loop ends.

#![allow(
    unsafe_code,
    reason = "AppKit button selectors and retained modal-panel callback target"
)]

use iced::{Task, window};
use objc2::{
    MainThreadOnly, define_class, msg_send,
    rc::Retained,
    runtime::{AnyObject, ProtocolObject},
    sel,
};
use objc2_app_kit::{
    NSApplication, NSBezelStyle, NSButton, NSColor, NSColorPanel, NSColorPanelMode, NSColorSpace,
    NSModalResponseCancel, NSModalResponseOK, NSView, NSWindow, NSWindowDelegate,
};
use objc2_foundation::{
    MainThreadMarker, NSObject, NSObjectProtocol, NSPoint, NSRect, NSSize, NSString,
};

use crate::i18n::t;

pub const AVAILABLE: bool = true;

define_class!(
    // SAFETY: NSObject has no subclass invariants; AppKit invokes these selectors on its main thread.
    #[unsafe(super(NSObject))]
    #[name = "ECommanderColourPickerTarget"]
    #[thread_kind = MainThreadOnly]
    struct PickerTarget;

    unsafe impl NSObjectProtocol for PickerTarget {}

    unsafe impl NSWindowDelegate for PickerTarget {
        #[unsafe(method(windowShouldClose:))]
        fn should_close(&self, _window: &NSWindow) -> bool {
            NSApplication::sharedApplication(self.mtm()).stopModalWithCode(NSModalResponseCancel);
            // The owner orders the panel out after the modal loop returns.
            false
        }
    }

    impl PickerTarget {
        #[unsafe(method(acceptColour:))]
        fn accept(&self, _sender: &AnyObject) {
            NSApplication::sharedApplication(self.mtm()).stopModalWithCode(NSModalResponseOK);
        }

        #[unsafe(method(cancelColour:))]
        fn cancel(&self, _sender: &AnyObject) {
            NSApplication::sharedApplication(self.mtm()).stopModalWithCode(NSModalResponseCancel);
        }
    }
);

pub fn pick(initial: Option<[u8; 3]>) -> Task<Option<[u8; 3]>> {
    window::oldest().then(move |id| match id {
        Some(id) => window::run(id, move |_| choose(initial)),
        None => Task::done(None),
    })
}

fn choose(initial: Option<[u8; 3]>) -> Option<[u8; 3]> {
    let mtm = MainThreadMarker::new()?;
    let app = NSApplication::sharedApplication(mtm);
    let previous = app.keyWindow();
    // An independent panel avoids changing the shared color panel's delegate or action target.
    let panel = NSColorPanel::new(mtm);
    // SAFETY: The Retained panel owns its lifetime; closing must not consume that ownership.
    unsafe { panel.setReleasedWhenClosed(false) };
    let allocated = PickerTarget::alloc(mtm).set_ivars(());
    // SAFETY: NSObject initialization adds no ivars or ownership requirements.
    let target: Retained<PickerTarget> = unsafe { msg_send![super(allocated), init] };
    panel.setDelegate(Some(ProtocolObject::from_ref(&*target)));
    panel.setMode(NSColorPanelMode::Wheel);
    panel.setShowsAlpha(false);
    panel.setContinuous(false);
    panel.setFloatingPanel(false);
    panel.setBecomesKeyOnlyIfNeeded(false);
    if let Some([red, green, blue]) = initial {
        panel.setColor(&NSColor::colorWithSRGBRed_green_blue_alpha(
            f64::from(red) / 255.0,
            f64::from(green) / 255.0,
            f64::from(blue) / 255.0,
            1.0,
        ));
    }
    let accessory = NSView::initWithFrame(NSView::alloc(mtm), rect(0.0, 0.0, 280.0, 42.0));
    // SAFETY: Both selectors are declared above with AppKit's one-object action signature.
    // The local retained target outlives the buttons and the entire modal interaction.
    let (ok, cancel) = unsafe {
        (
            NSButton::buttonWithTitle_target_action(
                &NSString::from_str(t!("settings.ok")),
                Some(&target),
                Some(sel!(acceptColour:)),
                mtm,
            ),
            NSButton::buttonWithTitle_target_action(
                &NSString::from_str(t!("settings.cancel")),
                Some(&target),
                Some(sel!(cancelColour:)),
                mtm,
            ),
        )
    };
    ok.setFrame(rect(184.0, 6.0, 88.0, 30.0));
    cancel.setFrame(rect(88.0, 6.0, 88.0, 30.0));
    for button in [&ok, &cancel] {
        button.setBezelStyle(NSBezelStyle::Push);
        accessory.addSubview(button);
    }
    ok.setKeyEquivalent(&NSString::from_str("\r"));
    cancel.setKeyEquivalent(&NSString::from_str("\u{1b}"));
    panel.setAccessoryView(Some(&accessory));
    panel.center();
    panel.makeKeyAndOrderFront(None);
    let result = app.runModalForWindow(&panel);
    let chosen = if result == NSModalResponseOK {
        panel
            .color()
            .colorUsingColorSpace(&NSColorSpace::sRGBColorSpace())
            .map(|color| {
                [
                    component(color.redComponent()),
                    component(color.greenComponent()),
                    component(color.blueComponent()),
                ]
            })
    } else {
        None
    };
    panel.orderOut(None);
    panel.setDelegate(None);
    panel.setAccessoryView(None);
    panel.close();
    if let Some(previous) = previous {
        previous.makeKeyAndOrderFront(None);
    }
    chosen
}

fn component(value: f64) -> u8 {
    (value.clamp(0.0, 1.0) * 255.0).round() as u8
}

fn rect(x: f64, y: f64, width: f64, height: f64) -> NSRect {
    NSRect::new(NSPoint::new(x, y), NSSize::new(width, height))
}

#[cfg(test)]
#[path = "colour_picker_tests.rs"]
mod tests;
