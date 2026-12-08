//! Compose an NSMenu on Iced's event-loop thread; selection returns to the existing command flow.

#![allow(
    unsafe_code,
    reason = "borrowed AppKit window handle, menu selectors and typed sharing items"
)]

use std::cell::RefCell;

use iced::window;
use objc2::{
    AnyThread, DefinedClass, MainThreadOnly, rc::Retained, runtime::NSObjectProtocol, sel,
};
use objc2_app_kit::{
    NSEventModifierFlags, NSMenu, NSMenuItem, NSSharingServicePicker, NSView, NSWorkspace,
};
use objc2_foundation::{
    MainThreadMarker, NSArray, NSCopying, NSPoint, NSRect, NSRectEdge, NSSize, NSString, NSURL,
};
use raw_window_handle::RawWindowHandle;
use tokio::sync::oneshot;

use super::{
    Anchor, ShellAction, ShellEntry, ShellOutcome, ShellRequest, open_with, quick_look,
    services::{FileResponder, ServicesScope},
};
use crate::{i18n::t, platform::clipboard_files};

// A sharing service may finish after menu tracking returns. Retain one picker, not every menu.
thread_local! {
    static SHARE: RefCell<Option<Retained<NSSharingServicePicker>>> = const { RefCell::new(None) };
}

enum Action {
    Own(usize),
    Reveal,
    Info,
    QuickLook,
    OpenWith(Retained<NSURL>),
    Share,
}

fn ready(outcome: ShellOutcome) -> oneshot::Receiver<ShellOutcome> {
    let (sender, receiver) = oneshot::channel();
    let _ = sender.send(outcome);
    receiver
}

pub(super) fn show(
    window: &dyn window::Window,
    request: ShellRequest,
) -> oneshot::Receiver<ShellOutcome> {
    show_action(window, request, None)
}

pub(super) fn show_action(
    window: &dyn window::Window,
    request: ShellRequest,
    requested: Option<ShellAction>,
) -> oneshot::Receiver<ShellOutcome> {
    let Some(mtm) = MainThreadMarker::new() else {
        return ready(ShellOutcome::Failed);
    };
    let Some(paths) = request.paths() else {
        return ready(ShellOutcome::Failed);
    };
    let Some(urls): Option<Vec<_>> = paths.iter().map(NSURL::from_file_path).collect() else {
        return ready(ShellOutcome::Failed);
    };
    let Some(view) = native_view(window) else {
        return ready(ShellOutcome::Failed);
    };
    let Some(native_window) = view.window() else {
        return ready(ShellOutcome::Failed);
    };
    match requested {
        Some(ShellAction::Reveal) => {
            NSWorkspace::sharedWorkspace()
                .activateFileViewerSelectingURLs(&NSArray::from_retained_slice(&urls));
            return ready(ShellOutcome::Invoked);
        }
        Some(ShellAction::Info) => {
            return ready(if clipboard_files::finder_info(&paths) {
                ShellOutcome::Invoked
            } else {
                ShellOutcome::ActionFailed(t!("context_menu.finder_info_unavailable").to_owned())
            });
        }
        Some(ShellAction::QuickLook) => {
            return ready(if quick_look::show(&native_window, &urls, mtm) {
                ShellOutcome::Invoked
            } else {
                ShellOutcome::ActionFailed(t!("context_menu.quick_look_unavailable").to_owned())
            });
        }
        _ => {}
    }
    let source = FileResponder::new(mtm, paths.clone());
    let menu = new_menu("", mtm);
    menu.setAutoenablesItems(false);
    let mut actions = Vec::new();
    for (index, entry) in request.own.iter().enumerate() {
        add(&menu, &source, entry, Action::Own(index), &mut actions);
    }
    if !request.own.is_empty() {
        menu.addItem(&NSMenuItem::separatorItem(mtm));
    }
    let applications = new_menu(t!("context_menu.open_with"), mtm);
    applications.setAutoenablesItems(false);
    for (name, app) in open_with::applications(&urls) {
        let item = add(
            &applications,
            &source,
            &entry(&name),
            Action::OpenWith(app.clone()),
            &mut actions,
        );
        if let Some(path) = app.path() {
            // Menu icons need their own small image; do not resize NSWorkspace's cached icon.
            let icon = NSWorkspace::sharedWorkspace().iconForFile(&path).copy();
            icon.setSize(NSSize::new(16.0, 16.0));
            item.setImage(Some(&icon));
        }
    }
    if applications.numberOfItems() == 0 {
        let item = submenu(&menu, t!("context_menu.open_with"), &applications, mtm);
        item.setEnabled(false);
    } else {
        submenu(&menu, t!("context_menu.open_with"), &applications, mtm);
    }
    add(
        &menu,
        &source,
        &entry(t!("context_menu.show_in_finder")),
        Action::Reveal,
        &mut actions,
    );
    add(
        &menu,
        &source,
        &entry(t!("context_menu.finder_info")),
        Action::Info,
        &mut actions,
    );

    add(
        &menu,
        &source,
        &entry(t!("context_menu.quick_look")),
        Action::QuickLook,
        &mut actions,
    );

    let sharing_items: Vec<&objc2::runtime::AnyObject> = urls
        .iter()
        .map(|url| -> &objc2::runtime::AnyObject { url })
        .collect();
    // SAFETY: Every sharing item is an NSURL, one of NSSharingServicePicker's accepted types.
    let picker = unsafe {
        NSSharingServicePicker::initWithItems(
            NSSharingServicePicker::alloc(),
            &NSArray::from_slice(&sharing_items),
        )
    };
    // standardShareMenuItem is absent on older supported macOS versions; keep the picker fallback.
    if picker.respondsToSelector(sel!(standardShareMenuItem)) {
        let item = picker.standardShareMenuItem(mtm);
        item.setTitle(&NSString::from_str(t!("context_menu.share")));
        menu.addItem(&item);
    } else {
        add(
            &menu,
            &source,
            &entry(t!("context_menu.share")),
            Action::Share,
            &mut actions,
        );
    }
    SHARE.set(Some(picker.clone()));
    if requested == Some(ShellAction::Share) {
        picker.showRelativeToRect_ofView_preferredEdge(
            NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(1.0, 1.0)),
            &view,
            NSRectEdge::MaxY,
        );
        return ready(ShellOutcome::Invoked);
    }
    let services = new_menu(t!("context_menu.services"), mtm);
    submenu(&menu, t!("context_menu.services"), &services, mtm);
    let Some(scope) = ServicesScope::attach(native_window.clone(), source.clone(), &services, mtm)
    else {
        return ready(ShellOutcome::Failed);
    };
    let at = match request.anchor {
        Anchor::Pointer => {
            view.convertPoint_fromView(native_window.mouseLocationOutsideOfEventStream(), None)
        }
        Anchor::Window { x, y } => window_point(x, y, view.bounds(), view.isFlipped()),
    };
    let tracked_menu = match requested {
        Some(ShellAction::OpenWith) => &applications,
        Some(ShellAction::Services) => &services,
        _ => &menu,
    };
    let chosen = tracked_menu.popUpMenuPositioningItem_atLocation_inView(None, at, Some(&view));
    drop(scope);
    match source
        .ivars()
        .chosen
        .get()
        .and_then(|index| actions.get(index))
    {
        Some(Action::Own(index)) => ready(ShellOutcome::Run(*index)),
        Some(Action::Reveal) => {
            NSWorkspace::sharedWorkspace()
                .activateFileViewerSelectingURLs(&NSArray::from_retained_slice(&urls));
            ready(ShellOutcome::Invoked)
        }
        Some(Action::Info) => ready(if clipboard_files::finder_info(&paths) {
            ShellOutcome::Invoked
        } else {
            ShellOutcome::ActionFailed(t!("context_menu.finder_info_unavailable").to_owned())
        }),
        Some(Action::OpenWith(application)) => open_with::launch(&urls, application),
        Some(Action::QuickLook) => ready(if quick_look::show(&native_window, &urls, mtm) {
            ShellOutcome::Invoked
        } else {
            ShellOutcome::ActionFailed(t!("context_menu.quick_look_unavailable").to_owned())
        }),
        Some(Action::Share) => {
            picker.showRelativeToRect_ofView_preferredEdge(
                NSRect::new(at, NSSize::new(1.0, 1.0)),
                &view,
                NSRectEdge::MaxY,
            );
            ready(ShellOutcome::Invoked)
        }
        None if chosen || source.ivars().service_used.get() => ready(ShellOutcome::Invoked),
        None => ready(ShellOutcome::Dismissed),
    }
}

fn native_view(window: &dyn window::Window) -> Option<Retained<NSView>> {
    let RawWindowHandle::AppKit(handle) = window.window_handle().ok()?.as_raw() else {
        return None;
    };
    // SAFETY: Called only on Iced's main thread with a borrowed live AppKit view.
    unsafe { Retained::retain(handle.ns_view.as_ptr().cast::<NSView>()) }
}

fn new_menu(title: &str, mtm: MainThreadMarker) -> Retained<NSMenu> {
    NSMenu::initWithTitle(NSMenu::alloc(mtm), &NSString::from_str(title))
}

fn entry(title: &str) -> ShellEntry {
    ShellEntry {
        title: title.to_owned(),
        key: None,
    }
}

fn submenu(
    menu: &NSMenu,
    title: &str,
    child: &NSMenu,
    mtm: MainThreadMarker,
) -> Retained<NSMenuItem> {
    let item = NSMenuItem::new(mtm);
    item.setTitle(&NSString::from_str(title));
    item.setSubmenu(Some(child));
    menu.addItem(&item);
    item
}

fn add(
    menu: &NSMenu,
    target: &FileResponder,
    entry: &ShellEntry,
    action: Action,
    actions: &mut Vec<Action>,
) -> Retained<NSMenuItem> {
    // SAFETY: This selector belongs to FileResponder, retained until menu tracking finishes.
    let item = unsafe {
        menu.addItemWithTitle_action_keyEquivalent(
            &NSString::from_str(&entry.title),
            Some(sel!(chooseFileContextItem:)),
            &NSString::from_str(""),
        )
    };
    unsafe { item.setTarget(Some(target)) };
    item.setTag(actions.len() as isize);
    if let Some((text, flags)) = entry.key.as_ref().and_then(equivalent) {
        item.setKeyEquivalent(&NSString::from_str(&text));
        item.setKeyEquivalentModifierMask(flags);
    }
    actions.push(action);
    item
}

fn equivalent(key: &rc_engine::Chord) -> Option<(String, NSEventModifierFlags)> {
    // NSMenu checks key equivalents before activating its highlighted item. Registering
    // Open's plain Return would therefore run Open even while Edit or Unpack is highlighted.
    // Leave activation, dismissal and navigation to AppKit's menu tracking.
    if key.is_plain()
        && matches!(
            key.key.as_str(),
            "Enter"
                | "Space"
                | "Escape"
                | "ArrowUp"
                | "ArrowDown"
                | "ArrowLeft"
                | "ArrowRight"
                | "Home"
                | "End"
                | "PageUp"
                | "PageDown"
        )
    {
        return None;
    }
    let mut flags = NSEventModifierFlags::empty();
    if key.ctrl {
        flags |= NSEventModifierFlags::Control;
    }
    if key.meta {
        flags |= NSEventModifierFlags::Command;
    }
    if key.alt {
        flags |= NSEventModifierFlags::Option;
    }
    if key.shift {
        flags |= NSEventModifierFlags::Shift;
    }
    let character = match key.key.as_str() {
        "Enter" => Some('\r'),
        "Space" => Some(' '),
        "Escape" => Some('\u{1b}'),
        "Backspace" => Some('\u{8}'),
        "Delete" => Some('\u{7f}'),
        "ArrowUp" => Some('\u{f700}'),
        "ArrowDown" => Some('\u{f701}'),
        "ArrowLeft" => Some('\u{f702}'),
        "ArrowRight" => Some('\u{f703}'),
        "Home" => Some('\u{f729}'),
        "End" => Some('\u{f72b}'),
        "PageUp" => Some('\u{f72c}'),
        "PageDown" => Some('\u{f72d}'),
        text => text
            .strip_prefix('F')
            .and_then(|n| n.parse::<u32>().ok())
            .filter(|n| (1..=35).contains(n))
            .and_then(|n| char::from_u32(0xf703 + n)),
    };
    Some((
        character.map_or_else(|| key.key.to_lowercase(), |c| c.to_string()),
        flags,
    ))
}

fn window_point(x: f32, y: f32, bounds: NSRect, flipped: bool) -> NSPoint {
    NSPoint::new(
        bounds.origin.x + x as f64,
        bounds.origin.y
            + if flipped {
                y as f64
            } else {
                bounds.size.height - y as f64
            },
    )
}

#[cfg(test)]
#[path = "native_tests.rs"]
mod tests;
