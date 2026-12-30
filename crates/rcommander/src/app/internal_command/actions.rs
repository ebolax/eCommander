//! Execute internal actions by identity, never by synthesizing the user's current shortcut.

use rc_engine::{KeyContext, Keymap, PanelView, user_commands::tc_names};

use crate::{
    app::{
        App, Effect, Message,
        keys::PromptKind,
        palette::{
            self,
            menu_bar::{self, Slot},
        },
        settings::{Page, SettingsMessage},
        tabs::{TabsMessage, popup::PopupAction},
    },
    i18n::t,
};

impl App {
    pub(in crate::app) fn run_internal_row(&mut self, input: &str) -> Vec<Effect> {
        let name = tc_names::row_of(input).unwrap_or(input);
        let standard = Keymap::shared_standard();
        if let Some(binding) = standard.bindings().iter().find(|row| row.name == name) {
            return self.run_bound(binding.command.clone());
        }
        // Preserve the original context even when invoked without a keyboard shortcut.
        if standard
            .window()
            .iter()
            .any(|row| row.name == name && row.when == KeyContext::Files)
            && self.pane(self.active).state.view == PanelView::Terminal
        {
            return Vec::new();
        }
        if let Some(effects) = self.tree_window_key(name) {
            return effects;
        }
        match name {
            "file.open_image_internal" => return self.open_current_image(),
            "rclone.sync" => {
                return self.run_bound(rc_engine::Command::RcloneSync {
                    panel: Some(self.active),
                });
            }
            "cmdline_toggle_focus" => return self.toggle_cmdline_focus(),
            "palette" => return self.open_palette(),
            "tab_list" => return self.open_tab_list(self.active),
            "clipboard_copy_files" | "clipboard_cut_files" | "clipboard_paste_files" => {
                return self.clipboard_action(name);
            }
            "disconnect" => return self.disconnect_active(),
            "cmdline_insert_name"
            | "cmdline_insert_path"
            | "cmdline_insert_folder"
            | "cmdline_history" => {
                if !self.line_enabled() {
                    return Vec::new();
                }
                return match name {
                    "cmdline_insert_name" => self.insert_name(false),
                    "cmdline_insert_path" => self.insert_name(true),
                    "cmdline_insert_folder" => self.insert_folder(),
                    _ => self.open_list(),
                };
            }
            "hotlist.configure" => return self.popup_action(self.active, PopupAction::Configure),
            "hotlist.add_current" => {
                return self.popup_action(self.active, PopupAction::AddCurrent);
            }
            "tabs.rename_current" | "tabs.menu_current" => {
                let current = self
                    .engine
                    .tabs(self.active)
                    .into_iter()
                    .find(|tab| tab.active);
                return match current {
                    Some(tab) if name == "tabs.rename_current" => {
                        self.open_prompt(self.active, PromptKind::TabTitle(tab.id))
                    }
                    Some(tab) => self.on_tabs(TabsMessage::Menu(self.active, tab.id)),
                    None => Vec::new(),
                };
            }
            "panel.change_path" => return self.open_prompt(self.active, PromptKind::Path),
            "panel.view_menu" => return self.column_sets_menu(self.active),
            name if name.starts_with("shell.") => return self.internal_shell_action(name),
            _ => {}
        }
        if let Some(page) = settings_page(name) {
            return self.apply(Message::Settings(SettingsMessage::OpenPage(page)));
        }
        if let Some(Slot::Dialog(_, dialog)) = menu_bar::slot(name) {
            return self.open_menu_dialog(dialog);
        }
        if matches!(
            name,
            "archive.pack_here"
                | "archive.extract_here"
                | "panel.save_selection"
                | "terminal.external"
                | "file.shell_execute"
                | "files.feed_to_list"
        ) && let Some(command) = palette::reach::palette_command(name)
        {
            return self.run_bound(command);
        }
        let entries = palette::entries(
            standard,
            &palette::reach::standard(),
            self.drive_bar.network,
        );
        // Static palette actions without a key keep their confirmation and UI behavior.
        if let Some(entry) = entries.into_iter().find(|entry| entry.name == name) {
            return self.run_palette(entry.action);
        }
        if let Some(bar) = rc_engine::BarKind::of_toggle_row(name) {
            return self.run_bound(bar.toggle_command());
        }

        self.show_info(t!("user_commands.window_row_unbound", name = name));
        Vec::new()
    }

    /// Native commands retain local-path validation and run AppKit only on the event loop.
    fn internal_shell_action(&mut self, name: &str) -> Vec<Effect> {
        use crate::app::context_menu::ContextMessage;
        use crate::platform::shell_menu::{self, Anchor, ShellAction, ShellRequest};
        let pane = self.pane(self.active);
        if pane.state.view != PanelView::Files
            || pane.state.path.backend != rc_vfs::BackendId::Local
        {
            self.show_info(t!("context_menu.native_action_unavailable").to_owned());
            return Vec::new();
        }
        let action = match name {
            "shell.make_alias" => return self.make_alias_for_selection(),
            "shell.quick_look" => ShellAction::QuickLook,
            "shell.reveal" => ShellAction::Reveal,
            "shell.info" => ShellAction::Info,
            "shell.share" => ShellAction::Share,
            "shell.open_with" => ShellAction::OpenWith,
            "shell.services" => ShellAction::Services,
            _ => return Vec::new(),
        };
        let request = ShellRequest {
            folder: pane.state.path.path.clone(),
            names: pane.chosen_names(),
            own: Vec::new(),
            anchor: Anchor::Window { x: 0.0, y: 0.0 },
        };
        let panel = self.active;
        match shell_menu::invoke(request, action) {
            Some(task) => vec![Effect::Task(task.map(move |outcome| {
                Message::ContextMenu(ContextMessage::InternalShell(panel, outcome))
            }))],
            None => {
                self.show_info(t!("context_menu.native_action_unavailable").to_owned());
                Vec::new()
            }
        }
    }
}

fn settings_page(name: &str) -> Option<Page> {
    Some(match name {
        "settings.folders" => Page::Folders,
        "settings.keyboard" => Page::Keyboard,
        "settings.shortcuts" => Page::Shortcuts,
        "settings.terminal" => Page::Terminal,
        "settings.host_keys" => Page::HostKeys,
        "settings.retention" => Page::Retention,
        "settings.programs" => Page::Programs,
        "settings.transfers" => Page::Transfers,
        _ => return None,
    })
}

#[cfg(test)]
#[path = "actions_tests.rs"]
mod tests;
