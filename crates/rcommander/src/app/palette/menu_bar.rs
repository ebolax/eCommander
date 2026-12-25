//! The menu bar at the window's top (RC-080-18): the menus of `menu_bar/spec.rs`, each entry a row
//! of the command palette by its name - so it runs what the palette runs - or a dialog without a
//! row, labelled `menubar.<id>` and showing its key from the keymap. [`build`] turns the menus into
//! the system menu's text; `platform::menu_bar` attaches it (Windows: a Win32 menu through muda)
//! and hands a choice back as [`MenuBarMsg::Chosen`] with the entry's id.
//!
//! The app keeps the bar in step after every update ([`App::sync_menu_bar`], from
//! `dialog_windows.rs`): attached once the setting `appearance.menu_bar` is read and on, hidden
//! when it is off, greyed out while a dialog is open (a choice that still arrives then is
//! ignored), and Alt with a letter left to the quick search or a terminal that wants it; its keys
//! follow a changed keymap (`relabel_menu_bar`, RC-100-21).
//!
//! Windows let the app draw the bar itself (`drawn.rs`, the setting `appearance.menu_bar_style`,
//! RC-100-66) and Linux always did, having no GTK menu of the window; macOS' menus are the
//! system's menu bar, so both went with the platform support.

mod checks;
mod spec;

#[cfg(test)]
#[path = "menu_bar_tests.rs"]
mod tests;

use iced::{
    Subscription, Task,
    futures::{Stream, StreamExt},
};
use rc_engine::{
    Keymap, PanelView,
    settings::{MENU_BAR_KEY, stored_bool},
};

pub use self::spec::MENUS;
use super::{Entry, PaletteMsg, reach};
use crate::{
    app::{
        App, Effect, Message,
        cmdline::SearchKeys,
        connections::{ConnMsg, ImportMsg},
        settings::{Page, SettingsMessage, Tab},
        workspaces::WsMsg,
    },
    i18n,
    platform::{
        menu_bar::{self as platform, BarItem, BarMenu, Look},
        popup_menus,
    },
};

/// One menu of the bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Menu {
    /// Its title's i18n key is `menubar.title.<id>`.
    pub id: &'static str,
    pub slots: &'static [Slot],
}

/// A place in a menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Slot {
    /// The palette's row of this name; the name is the entry's id.
    Entry(&'static str),
    /// A dialog the palette has no row for, under its id.
    Dialog(&'static str, Dialog),
    /// Saved column sets, in the user's order, directly below the built-in views.
    ColumnSets,
    Separator,
}

/// A dialog an entry opens without a palette row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dialog {
    /// The command palette itself (its window key, Ctrl+Shift+P).
    Palette,
    /// A page of the settings.
    Page(Page),
    /// The settings' Appearance page with its Themes tab selected.
    Themes,
    /// The connection manager's import of an ssh_config (RC-050-06).
    SshConfigImport,
    /// The workspaces window asking the name of a new workspace of the panels (RC-100-68).
    SaveWorkspace,
    /// The settings' Columns tab: the column sets (RC-100-90).
    ColumnSets,
    /// The internal command selector (Execute Internal Command).
    InternalCommand,
}

/// The menu bar's messages, through [`PaletteMsg::MenuBar`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MenuBarMsg {
    /// The setting `appearance.menu_bar`, read.
    Settings {
        shown: bool,
        automatic_columns: bool,
        ignore_list: bool,
    },
    /// The entry with this id was chosen.
    Chosen(String),
}

/// The bar's books: what the setting says and what the platform shows.
#[derive(Debug, Default)]
pub struct MenuBar {
    /// The setting `appearance.menu_bar`; `None` until it is read.
    pub shown: Option<bool>,
    /// The look handed to the platform last; `None` until the bar is attached.
    applied: Option<Look>,
    /// Whether the system's menu is on the window (attached, shown or hidden).
    attached: bool,
    /// Whether the popup menus were asked to be dark, last; `None` before the first time.
    popups_dark: Option<bool>,
    /// What the keyboard layout printed on the keys named by place when last looked at.
    layout: Option<String>,
    /// Settings not otherwise cached by the UI, loaded at startup and on setting changes.
    automatic_columns: bool,
    ignore_list: bool,
    /// Last native marks; unchanged updates do no native work.
    checks: Option<Vec<(&'static str, bool)>>,
}

impl MenuBar {
    /// Whether the popup menus are to be told the look `dark`: the first time and on a change,
    /// with the bar shown or not (the Explorer's context menu follows too).
    fn popups(&mut self, dark: bool) -> bool {
        self.popups_dark.replace(dark) != Some(dark)
    }

    /// What to tell the platform for the look `wanted`: attach the system's menu, change it,
    /// or nothing.
    fn step(&mut self, wanted: Look) -> Step {
        if self.applied == Some(wanted) {
            return Step::Nothing;
        }
        let step = match self.attached {
            true => Step::Apply,
            false if wanted.shown => Step::Attach,
            // Hidden and never told anything: the menu waits until it is shown.
            false => return Step::Nothing,
        };
        self.attached = matches!(step, Step::Attach | Step::Apply);
        self.applied = Some(wanted);
        step
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    Nothing,
    Attach,
    Apply,
}

/// The menus as the system shows them: each title and entry its label, an entry's key after a
/// tab (Windows draws it right-aligned). Entries the palette does not offer are left out, then
/// separators at either end or twice in a row, then menus left empty.
pub fn build(keymap: &Keymap, entries: &[Entry], sets: &[rc_engine::ColumnSet]) -> Vec<BarMenu> {
    MENUS
        .iter()
        .map(|menu| BarMenu {
            title: i18n::code_text("menubar.title", menu.id),
            items: items(menu, keymap, entries, sets),
        })
        .filter(|menu| !menu.items.is_empty())
        .collect()
}

fn items(
    menu: &Menu,
    keymap: &Keymap,
    entries: &[Entry],
    sets: &[rc_engine::ColumnSet],
) -> Vec<BarItem> {
    // The Workspaces menu starts with the workspaces (RC-100-68).
    let mut items: Vec<BarItem> = super::workspaces::menu_items(menu.id, keymap);
    for slot in menu.slots {
        let id = match slot {
            Slot::ColumnSets => {
                items.extend(super::column_sets::menu_items(sets));
                continue;
            }
            Slot::Separator => {
                if items.last().is_some_and(|last| *last != BarItem::Separator) {
                    items.push(BarItem::Separator);
                }
                continue;
            }
            Slot::Entry(name) if !entries.iter().any(|entry| entry.name == *name) => continue,
            Slot::Entry(id) | Slot::Dialog(id, _) => *id,
        };
        let label = i18n::code_text("menubar", id);
        let text = match key_of(keymap, id) {
            Some(key) => format!("{label}\t{key}"),
            None => label,
        };
        items.push(BarItem::Entry {
            id,
            text,
            checked: checks::checkable(id).then_some(false),
        });
    }
    // The Start menu ends with its entries (RC-100-86).
    let start = super::user_commands::menu_items(menu.id, keymap);
    if !start.is_empty() && items.last().is_some_and(|last| *last != BarItem::Separator) {
        items.push(BarItem::Separator);
    }
    items.extend(start);
    if items.last() == Some(&BarItem::Separator) {
        items.pop();
    }
    items
}

/// The first key the keymap gives `name`, as the palette prints it: a key named by place as the
/// active layout prints it.
pub fn key_of(keymap: &Keymap, name: &str) -> Option<String> {
    let name = rc_engine::user_commands::window_rows::canonical(name);
    let binding = keymap
        .bindings()
        .iter()
        .find(|binding| binding.name == name);
    let window = keymap.window().iter().find(|key| key.name == name);
    binding
        .map(|binding| crate::keymap::label(&binding.chord))
        .or_else(|| window.map(|key| crate::keymap::label(&key.chord)))
}

/// The slot of the entry `id`, in any menu.
pub fn slot(id: &str) -> Option<Slot> {
    MENUS
        .iter()
        .flat_map(|menu| menu.slots)
        .copied()
        .find(|slot| match slot {
            Slot::Entry(name) | Slot::Dialog(name, _) => *name == id,
            Slot::Separator | Slot::ColumnSets => false,
        })
}

/// The choices made in the bar, as messages.
pub fn subscription() -> Subscription<Message> {
    Subscription::run(chosen)
}

fn chosen() -> impl Stream<Item = Message> {
    platform::events().map(|id| Message::Palette(PaletteMsg::MenuBar(MenuBarMsg::Chosen(id))))
}

impl App {
    /// Reads whether the bar shows (shown without a database); at the start and when the
    /// setting changes.
    pub(in crate::app) fn menu_bar_task(&self) -> Task<Message> {
        let message = |message| Message::Palette(PaletteMsg::MenuBar(message));
        let Some(db) = self.db.clone() else {
            return Task::done(message(MenuBarMsg::Settings {
                shown: true,
                automatic_columns: true,
                ignore_list: false,
            }));
        };
        Task::perform(
            async move {
                MenuBarMsg::Settings {
                    shown: stored_bool(&db, MENU_BAR_KEY).await,
                    automatic_columns: stored_bool(&db, rc_engine::columns::AUTO_SWITCH_KEY).await,
                    ignore_list: stored_bool(&db, rc_engine::ignore_list::IGNORE_ENABLED_KEY).await,
                }
            },
            message,
        )
    }

    pub(super) fn on_menu_bar(&mut self, message: MenuBarMsg) -> Vec<Effect> {
        match message {
            MenuBarMsg::Settings {
                shown,
                automatic_columns,
                ignore_list,
            } => {
                let bar = &mut self.dialog_windows.menu_bar;
                bar.shown = Some(shown);
                bar.automatic_columns = automatic_columns;
                bar.ignore_list = ignore_list;
                Vec::new()
            }
            // The macOS application menu stays enabled even when a progress window has focus.
            MenuBarMsg::Chosen(id) if id == platform::APP_QUIT => self
                .dialog_windows
                .main()
                .map_or_else(Vec::new, |main| self.close_requested(main)),
            // The menus are greyed out while a dialog is open; a late choice does nothing.
            MenuBarMsg::Chosen(_) if self.dialog_open() => Vec::new(),
            MenuBarMsg::Chosen(id) => match slot(&id) {
                Some(Slot::Entry(name)) => self.run_menu_entry(name),
                Some(Slot::Dialog(_, dialog)) => self.open_menu_dialog(dialog),
                Some(Slot::Separator | Slot::ColumnSets) => Vec::new(),
                // A workspace of the Workspaces menu (RC-100-68), an entry of the Start menu
                // (RC-100-86).
                None => {
                    if let Some(set) = super::column_sets::key_id(&id) {
                        return vec![Effect::Dispatch(
                            self.active,
                            vec![rc_engine::Command::SetListMode {
                                panel: Some(self.active),
                                mode: rc_engine::ListMode::Custom { set },
                            }],
                        )];
                    }
                    match super::workspaces::key_id(&id) {
                        Some(id) => self.apply_workspace_now(id),
                        None => super::user_commands::chosen(&id)
                            .map(|run| vec![Effect::Dispatch(self.active, vec![run])])
                            .unwrap_or_default(),
                    }
                }
            },
        }
    }

    /// What the palette's row `name` runs.
    fn run_menu_entry(&mut self, name: &str) -> Vec<Effect> {
        // A menu click can swap a focused terminal even though its shell owns Ctrl+U.
        if let Some(binding) = Keymap::shared_standard().bindings().iter().find(|binding| {
            binding.name == name && matches!(binding.command, rc_engine::Command::SwapPanels(_))
        }) {
            return self.run_bound(binding.command.clone());
        }
        if matches!(
            name,
            "clipboard_copy_files" | "clipboard_cut_files" | "clipboard_paste_files"
        ) {
            return self.run_internal_row(name);
        }
        let entries = super::entries(&self.keymap, &reach::standard(), self.drive_bar.network);
        match entries.into_iter().find(|entry| entry.name == name) {
            Some(entry) => self.run_palette(entry.action),
            None => Vec::new(),
        }
    }

    pub(in crate::app) fn open_menu_dialog(&mut self, dialog: Dialog) -> Vec<Effect> {
        match dialog {
            Dialog::Palette => self.open_palette(),
            Dialog::Page(page) => self.apply(Message::Settings(SettingsMessage::OpenPage(page))),
            Dialog::Themes => {
                let effects = self.apply(Message::Settings(SettingsMessage::OpenPage(
                    Page::Appearance,
                )));
                self.settings_tabs.choose(Tab::Themes);
                effects
            }
            Dialog::SshConfigImport => {
                let connections = Message::Connections;
                let mut effects = self.apply(connections(ConnMsg::Open));
                effects.extend(self.apply(connections(ConnMsg::Import(ImportMsg::Open))));
                effects
            }
            Dialog::SaveWorkspace => self.apply(Message::Workspaces(WsMsg::SaveCurrentAs)),
            Dialog::ColumnSets => self.configure_columns(),
            Dialog::InternalCommand => self.open_internal_command(),
        }
    }

    /// Attaches the bar, or brings it and the popup menus in step with the app; after every
    /// update.
    pub(in crate::app) fn sync_menu_bar(&mut self) -> Task<Message> {
        let Some(main) = self.dialog_windows.main() else {
            return Task::none();
        };
        let popups = if self.dialog_windows.menu_bar.popups(self.dark) {
            popup_menus::follow(main, self.dark).discard()
        } else {
            Task::none()
        };
        let Some(shown) = self.dialog_windows.menu_bar.shown else {
            return popups;
        };
        let wanted = Look {
            shown,
            dark: self.dark,
            enabled: !self.dialog_open(),
            alt_letters: self.alt_letters_free(),
        };
        let step = self.dialog_windows.menu_bar.step(wanted);
        let bar = match step {
            Step::Nothing => Task::none(),
            Step::Attach => {
                let entries =
                    super::entries(&self.keymap, &reach::standard(), self.drive_bar.network);
                platform::attach(
                    main,
                    build(&self.keymap, &entries, self.resize.sets()),
                    wanted,
                )
                .discard()
            }
            Step::Apply => platform::apply(main, wanted).discard(),
        };
        let checks = self.menu_checks();
        let changed = self.dialog_windows.menu_bar.checks.as_ref() != Some(&checks);
        let marks = if changed || step == Step::Attach {
            self.dialog_windows.menu_bar.checks = Some(checks.clone());
            platform::set_checks(main, checks).discard()
        } else {
            Task::none()
        };
        // Attachment must finish before applying marks to its native items.
        Task::batch([popups, bar.chain(marks)])
    }

    /// The attached bar's entries with the keys of the keymap in force, after it changed
    /// (RC-100-21).
    pub(in crate::app) fn relabel_menu_bar(&mut self) -> Task<Message> {
        let Some(main) = self.dialog_windows.main() else {
            return Task::none();
        };
        let entries = super::entries(&self.keymap, &reach::standard(), self.drive_bar.network);
        platform::relabel(main, build(&self.keymap, &entries, self.resize.sets())).discard()
    }

    /// The bar's entries again after the workspaces (RC-100-68) or the Start menu (RC-100-86)
    /// changed: the system's Workspaces and Start menus filled again.
    pub(in crate::app) fn refill_menu_bar(&mut self) -> Task<Message> {
        let Some(main) = self.dialog_windows.main() else {
            return Task::none();
        };
        let entries = super::entries(&self.keymap, &reach::standard(), self.drive_bar.network);
        platform::refill(main, build(&self.keymap, &entries, self.resize.sets())).discard()
    }

    /// The bar's keys again when the keyboard layout changed, so a key named by place shows the
    /// new layout's character (RC-100-48). Looked at when a modifier changes: a layout switch is
    /// Alt+Shift, Ctrl+Shift or Win+Space.
    pub(in crate::app) fn follow_layout(&mut self) -> Vec<Effect> {
        let layout = crate::keymap::layout();
        let bar = &mut self.dialog_windows.menu_bar;
        if bar.layout.as_ref() == Some(&layout) {
            return Vec::new();
        }
        bar.layout = Some(layout);
        vec![Effect::Task(self.relabel_menu_bar())]
    }

    /// Whether Alt with a letter may open a menu: not when it is the quick search's key, nor while
    /// the active panel shows a terminal, whose shell reads Alt+letter.
    fn alt_letters_free(&self) -> bool {
        self.cmdline.options.keys != SearchKeys::Alt
            && self.pane(self.active).state.view != PanelView::Terminal
    }
}
