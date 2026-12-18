//! The native menu bar (RC-080-18): the menus the app builds (`app/palette/menu_bar.rs`) as a
//! muda menu, which macOS puts into the system's menu bar.
//!
//! Windows had a Win32 menu instead (`windows/menu_bar.rs`, which kept the client area's size,
//! drew the bar dark and opened it with Alt), and Linux drew the bar inside the window; both went
//! with the platform support, so `apply_to` and the Alt plumbing are macOS-only now.
//!
//! muda's menu is not `Send`: it is built inside `window::run`, on the event loop's thread, and
//! kept there for the window's life ([`BAR`]). A choice comes back through muda's event handler,
//! which runs on that thread too, as the entry's id ([`events`]).

use std::{
    cell::RefCell,
    sync::{Arc, Mutex},
};

use iced::{
    Task,
    futures::{SinkExt, Stream, channel::mpsc},
    window,
};
use muda::{Menu, MenuEvent, MenuEventHandler, Submenu};
use tokio::sync::mpsc::{UnboundedSender, unbounded_channel};

use crate::recover::LockOrRecover as _;

mod refill;

pub use self::refill::{refill, set_checks};

/// One menu as the system shows it: its title and its entries, each with its mnemonic's `&`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BarMenu {
    pub title: String,
    pub items: Vec<BarItem>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BarItem {
    /// An entry: its id comes back when it is chosen; its text is the label, then a tab and the
    /// key, if it has one.
    Entry {
        id: &'static str,
        text: String,
        /// None for an action; Some for a native check item, initially on or off.
        checked: Option<bool>,
    },
    Separator,
    /// A submenu: its title with its mnemonic's `&`, and its entries - the Start menu's
    /// (RC-100-86).
    Submenu {
        text: String,
        items: Vec<BarItem>,
    },
}

/// How the bar is to look.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Look {
    /// The setting `appearance.menu_bar`.
    pub shown: bool,
    /// The app's dark look: the bar is drawn dark too.
    pub dark: bool,
    /// Off while a dialog is open: the menus are greyed out, and Alt leaves the bar alone.
    pub enabled: bool,
    /// Whether Alt with a letter opens a menu, or belongs to the quick search or a terminal.
    pub alt_letters: bool,
}

/// The bar on the main window and the look it has, on the event loop's thread.
struct Attached {
    menu: Menu,
    submenus: Vec<Submenu>,
    look: Look,
    checks: Vec<(&'static str, bool)>,
}

thread_local! {
    static BAR: RefCell<Option<Attached>> = const { RefCell::new(None) };
}

/// The sender of the running [`events`] stream; muda's handler, one for the process that each
/// [`events`] sets anew (muda 0.22 replaces it, RC-110-94), sends through whichever stream runs.
static CHOSEN: Mutex<Option<UnboundedSender<String>>> = Mutex::new(None);

pub const APP_QUIT: &str = "macos.application.quit";

/// Builds `menus` and attaches them to the main window `id` with `look`; once.
pub fn attach(id: window::Id, menus: Vec<BarMenu>, look: Look) -> Task<()> {
    window::run(id, move |window| {
        if BAR.with_borrow(Option::is_some) {
            return;
        }
        // A menu muda cannot build leaves the window without a bar; every key still works.
        let Ok((menu, submenus)) = build(&menus) else {
            return;
        };
        let letters = menus
            .iter()
            .filter_map(|menu| mnemonic(&menu.title))
            .collect();
        if !attach_to(window, &menu, look, letters) {
            return;
        }
        for submenu in &submenus {
            submenu.set_enabled(look.enabled);
        }
        BAR.set(Some(Attached {
            menu,
            submenus,
            look,
            checks: Vec::new(),
        }));
    })
}

/// Brings the attached bar of the main window `id` to `look`.
pub fn apply(id: window::Id, look: Look) -> Task<()> {
    window::run(id, move |window| {
        BAR.with_borrow_mut(|bar| {
            let Some(bar) = bar else {
                return;
            };
            if bar.look.enabled != look.enabled {
                for submenu in &bar.submenus {
                    submenu.set_enabled(look.enabled);
                }
            }
            apply_to(window, &bar.menu, bar.look, look);
            bar.look = look;
        });
    })
}

/// Gives the entries of the attached bar of the main window `id` the texts of `menus`, by their
/// ids: the keys of a changed keymap (RC-100-21). An entry `menus` does not name keeps its text.
pub fn relabel(id: window::Id, menus: Vec<BarMenu>) -> Task<()> {
    window::run(id, move |_window| {
        BAR.with_borrow(|bar| {
            let Some(bar) = bar else {
                return;
            };
            for submenu in &bar.submenus {
                refill::relabel_items(&submenu.items(), &menus);
            }
        });
    })
}

/// The ids of the entries chosen, for as long as the stream runs.
pub fn events() -> impl Stream<Item = String> {
    iced::stream::channel(16, async |mut output: mpsc::Sender<String>| {
        let (sender, mut receiver) = unbounded_channel();
        *CHOSEN.lock_or_recover("menu_bar.chosen") = Some(sender);
        let handler: MenuEventHandler = Arc::new(forward);
        // The handler it replaces, if any, is this same `forward` from a stream that ran before.
        MenuEvent::set_event_handler(Some(handler));
        while let Some(id) = receiver.recv().await {
            if output.send(id).await.is_err() {
                break;
            }
        }
    })
}

/// muda's event handler, on the window's thread: the id to the running stream.
fn forward(event: MenuEvent) {
    // Native check items toggle before dispatch. Restore the authoritative state until the
    // command succeeds; cancellations, disabled actions and selected radio rows must not lie.
    BAR.with_borrow(|bar| {
        if let Some(bar) = bar {
            for submenu in &bar.submenus {
                refill::check_items(&submenu.items(), &bar.checks);
            }
        }
    });
    if let Some(sender) = CHOSEN.lock_or_recover("menu_bar.chosen").as_ref() {
        // Without a stream the window is gone: nobody waits for the choice.
        let _ = sender.send(event.id.0);
    }
}

/// The muda menu of `menus` and its menus, to grey them out. On macOS the bar starts with the
/// application menu and ends with the Window menu, as every Mac app's does; those two stay
/// enabled while a dialog is open.
fn build(menus: &[BarMenu]) -> muda::Result<(Menu, Vec<Submenu>)> {
    let bar = Menu::new();
    let mut submenus = Vec::with_capacity(menus.len());
    #[cfg(target_os = "macos")]
    bar.append(&macos::app_menu(menus)?)?;
    for menu in menus {
        let submenu = Submenu::new(&menu.title, true);
        for item in &menu.items {
            // Keep shortcut handling in the window, including text field commands.
            refill::append(&submenu, item)?;
        }
        bar.append(&submenu)?;
        submenus.push(submenu);
    }
    #[cfg(target_os = "macos")]
    bar.append(&macos::window_menu()?)?;
    Ok((bar, submenus))
}

/// NSMenuItem displays a literal tab. Render the shortcut as a hint so the
/// native menu never intercepts a key intended for the focused control.
fn entry_text(text: &str) -> String {
    match text.split_once('\t') {
        Some((label, key)) if !key.is_empty() => format!("{label} ({key})"),
        Some((label, _)) => label.to_owned(),
        None => text.to_owned(),
    }
}

#[cfg(target_os = "macos")]
mod macos {
    use muda::{AboutMetadata, MenuItem, PredefinedMenuItem, Submenu};

    use crate::i18n::t;

    use super::{BarItem, BarMenu};

    /// The application menu: About, the settings (the bar's own `settings` entry, Cmd+,),
    /// Services, Hide, Hide Others, Show All and Quit. macOS titles it with the app's name.
    pub(super) fn app_menu(menus: &[BarMenu]) -> muda::Result<Submenu> {
        let app = Submenu::new("eCommander", true);
        let about = AboutMetadata {
            name: Some("eCommander".to_owned()),
            version: Some(env!("CARGO_PKG_VERSION").to_owned()),
            license: Some("GPL-3.0-or-later".to_owned()),
            website: Some("https://ecommander.app".to_owned()),
            ..AboutMetadata::default()
        };
        app.append(&PredefinedMenuItem::about(None, Some(about)))?;
        app.append(&PredefinedMenuItem::separator())?;
        let settings = menus
            .iter()
            .flat_map(|menu| &menu.items)
            .find_map(|item| match item {
                BarItem::Entry { id, text, .. } if *id == "settings" => {
                    // AppKit already draws this item's native Command-comma.
                    Some(
                        text.split_once('\t')
                            .map_or(text.as_str(), |(label, _)| label),
                    )
                }
                _ => None,
            });
        if let Some(text) = settings {
            let comma = "cmd+comma".parse().ok();
            app.append(&MenuItem::with_id("settings", text, true, comma))?;
            app.append(&PredefinedMenuItem::separator())?;
        }
        app.append(&PredefinedMenuItem::services(None))?;
        app.append(&PredefinedMenuItem::separator())?;
        app.append(&PredefinedMenuItem::hide(None))?;
        app.append(&PredefinedMenuItem::hide_others(None))?;
        app.append(&PredefinedMenuItem::show_all(None))?;
        app.append(&PredefinedMenuItem::separator())?;
        // The predefined Quit terminates through AppKit before the transfer prompt can run.
        use muda::accelerator::{Accelerator, Code, Modifiers};
        app.append(&MenuItem::with_id(
            super::APP_QUIT,
            t!("keys.app.quit"),
            true,
            Some(Accelerator::new(Modifiers::META, Code::KeyQ)),
        ))?;
        Ok(app)
    }

    /// The Window menu: minimise, zoom, full screen, and the windows macOS lists itself.
    pub(super) fn window_menu() -> muda::Result<Submenu> {
        let window = Submenu::new(t!("macos.window_menu"), true);
        window.append(&PredefinedMenuItem::minimize(None))?;
        window.append(&PredefinedMenuItem::maximize(None))?;
        window.append(&PredefinedMenuItem::fullscreen(None))?;
        window.append(&PredefinedMenuItem::separator())?;
        window.append(&PredefinedMenuItem::bring_all_to_front(None))?;
        Ok(window)
    }

    pub(super) fn install_window_menu(bar: &muda::Menu) {
        // muda resolves the last submenu through the installed main menu.
        // AppKit supplies Fill when the registered Window menu opens.
        if let Some(muda::MenuItemKind::Submenu(window)) = bar.items().pop() {
            window.set_as_windows_menu_for_nsapp();
        }
    }
}

/// The mnemonic of a label: the character after its `&` (`&&` is an ampersand), in lower case.
pub fn mnemonic(label: &str) -> Option<char> {
    let mut chars = label.chars();
    while let Some(c) = chars.next() {
        if c == '&' {
            match chars.next() {
                Some('&') => continue,
                Some(next) => return next.to_lowercase().next(),
                None => return None,
            }
        }
    }
    None
}

/// macOS: the bar is the system's menu bar for the whole app; it stays whatever the look.
/// Windows attached a menu to one window's frame (`windows/menu_bar.rs`), which went with it.
fn attach_to(_window: &dyn window::Window, menu: &Menu, _look: Look, _letters: Vec<char>) -> bool {
    menu.init_for_nsapp();
    macos::install_window_menu(menu);
    true
}

/// The bar is the system's, so a change of look needs nothing done to it.
fn apply_to(_window: &dyn window::Window, _menu: &Menu, _from: Look, _to: Look) {}

#[cfg(test)]
#[path = "menu_bar_tests.rs"]
mod tests;
