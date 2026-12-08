//! The internal command selector dialog (Execute Internal Command): a searchable list of Total
//! Commander's `cm_*` commands mapped to eCommander's keymap rows. The user can filter, select,
//! and run a command.

use iced::{
    Alignment, Element, Length,
    widget::{Space, button, column, container, mouse_area, row, scrollable, text_input},
    advanced::widget::Id,
    mouse::Interaction,
    widget::operation,
};

use rc_engine::user_commands::tc_names;

pub(super) mod picker;

use crate::{
    app::{App, Effect, Message},
    i18n::t,
    theme::{self, Tokens, fit, focus, layout},
};

/// The open dialog.
#[derive(Debug, Clone, Default)]
pub struct InternalCommandDialog {
    /// The filter text.
    pub filter: String,
    /// The chosen row index.
    pub chosen: Option<usize>,
}

/// The visible (filtered) commands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FilteredCommand {
    pub tc_name: &'static str,
    pub row: &'static str,
    pub description: String,
}

/// All internal commands with their descriptions.
fn all_commands() -> Vec<FilteredCommand> {
    let mut commands: Vec<_> = tc_names::TC_NAMES
        .iter()
        .map(|(tc, row)| FilteredCommand {
            tc_name: tc,
            row,
            description: describe_row(row),
        })
        .collect();
    commands.sort_by_key(|command| command.tc_name);
    commands
}

/// A human-readable description for a keymap row.
fn describe_row(row: &str) -> String {
    // Try to find the row in the keymap for its summary
    // For now, use a simple mapping for common commands
    match row {
        "files.feed_to_list" => t!("keys.files.feed_to_list").to_owned(),
        "copy" => t!("internal_cmd.desc.copy").to_owned(),
        "move" => t!("internal_cmd.desc.move").to_owned(),
        "delete" => t!("internal_cmd.desc.delete").to_owned(),
        "mkdir" => t!("internal_cmd.desc.mkdir").to_owned(),
        "rename" => t!("internal_cmd.desc.rename").to_owned(),
        "view_file" => t!("internal_cmd.desc.view").to_owned(),
        "edit_file" => t!("internal_cmd.desc.edit").to_owned(),
        "new_text_file" => t!("internal_cmd.desc.new_text").to_owned(),
        "panel.select_all" => t!("internal_cmd.desc.select_all").to_owned(),
        "panel.deselect_all" => t!("internal_cmd.desc.deselect_all").to_owned(),
        "panel.invert_selection" => t!("internal_cmd.desc.invert").to_owned(),
        "panel.swap" => t!("internal_cmd.desc.swap").to_owned(),
        "hotlist.list" => t!("internal_cmd.desc.hotlist").to_owned(),
        "history.list" => t!("internal_cmd.desc.history").to_owned(),
        "files.find_dialog" => t!("internal_cmd.desc.find").to_owned(),
        "sync.open_dialog" => t!("internal_cmd.desc.sync").to_owned(),
        "compare.by_content" => t!("internal_cmd.desc.compare").to_owned(),
        "multi_rename.open_dialog" => t!("internal_cmd.desc.multi_rename").to_owned(),
        "terminal.open" => t!("internal_cmd.desc.terminal").to_owned(),
        "terminal.external" => t!("internal_cmd.desc.external_terminal").to_owned(),
        "queue.window" => t!("internal_cmd.desc.queue").to_owned(),
        "connections.manager" => t!("internal_cmd.desc.connections").to_owned(),
        "connections.quick_connect" => t!("internal_cmd.desc.quick_connect").to_owned(),
        "disconnect" => t!("internal_cmd.desc.disconnect").to_owned(),
        "archive.pack" => t!("internal_cmd.desc.pack").to_owned(),
        "archive.extract" => t!("internal_cmd.desc.extract").to_owned(),
        "archive.pack_here" => t!("internal_cmd.desc.pack_here").to_owned(),
        "archive.extract_here" => t!("internal_cmd.desc.extract_here").to_owned(),
        "checksum_create" => t!("internal_cmd.desc.checksum_create").to_owned(),
        "checksum_verify" => t!("internal_cmd.desc.checksum_verify").to_owned(),
        "split_file" => t!("internal_cmd.desc.split").to_owned(),
        "combine_files" => t!("internal_cmd.desc.combine").to_owned(),
        "panel.branch_view" => t!("internal_cmd.desc.branch_view").to_owned(),
        "file.dir_size" => t!("internal_cmd.desc.dir_size").to_owned(),
        "panel.count_dir_content" => t!("internal_cmd.desc.count_dir").to_owned(),
        "panel.refresh" => t!("internal_cmd.desc.refresh").to_owned(),
        "parent_folder" => t!("internal_cmd.desc.parent").to_owned(),
        "root_folder" => t!("internal_cmd.desc.root").to_owned(),
        "drive_menu_left" => t!("internal_cmd.desc.drive_left").to_owned(),
        "drive_menu_right" => t!("internal_cmd.desc.drive_right").to_owned(),
        "app.quit" => t!("internal_cmd.desc.quit").to_owned(),
        "cmdline_insert_name" => t!("internal_cmd.desc.cmdline_name").to_owned(),
        "cmdline_insert_path" => t!("internal_cmd.desc.cmdline_path").to_owned(),
        "cmdline_insert_folder" => t!("internal_cmd.desc.cmdline_folder").to_owned(),
        "clipboard_copy_files" => t!("internal_cmd.desc.clipboard_copy").to_owned(),
        "clipboard_cut_files" => t!("internal_cmd.desc.clipboard_cut").to_owned(),
        "clipboard_paste_files" => t!("internal_cmd.desc.clipboard_paste").to_owned(),
        "copy_full_paths" => t!("internal_cmd.desc.copy_paths").to_owned(),
        "copy_here" => t!("internal_cmd.desc.copy_here").to_owned(),
        "file.shell_execute" => t!("internal_cmd.desc.shell_execute").to_owned(),
        "file.properties" => t!("internal_cmd.desc.properties").to_owned(),
        "file.create_link" => t!("internal_cmd.desc.create_link").to_owned(),
        "panel.select_by_mask" => t!("internal_cmd.desc.select_mask").to_owned(),
        "panel.deselect_by_mask" => t!("internal_cmd.desc.deselect_mask").to_owned(),
        "panel.save_selection" => t!("internal_cmd.desc.save_sel").to_owned(),
        "panel.restore_selection" => t!("internal_cmd.desc.restore_sel").to_owned(),
        "select_extension" => t!("internal_cmd.desc.select_ext").to_owned(),
        "deselect_extension" => t!("internal_cmd.desc.deselect_ext").to_owned(),
        "compare.select_differences" => t!("internal_cmd.desc.select_diff").to_owned(),
        "tabs.close" => t!("internal_cmd.desc.close_tab").to_owned(),
        "tabs.open" => t!("internal_cmd.desc.open_tab").to_owned(),
        "tabs.next" => t!("internal_cmd.desc.next_tab").to_owned(),
        "tab_previous" => t!("internal_cmd.desc.prev_tab").to_owned(),
        "tab_open_cursor" => t!("internal_cmd.desc.open_cursor_tab").to_owned(),
        "tab_open_cursor_other" => t!("internal_cmd.desc.open_cursor_tab_other").to_owned(),
        "panel.toggle_terminal" => t!("internal_cmd.desc.toggle_terminal").to_owned(),
        "panel.open_terminal_here" => t!("internal_cmd.desc.terminal_here").to_owned(),
        "panel.filter" => t!("internal_cmd.desc.filter").to_owned(),
        "panel.toggle_hidden" => t!("internal_cmd.desc.toggle_hidden").to_owned(),
        "view_brief" => t!("internal_cmd.desc.brief").to_owned(),
        "view_full" => t!("internal_cmd.desc.full").to_owned(),
        "view_thumbnails" => t!("internal_cmd.desc.thumbnails").to_owned(),
        "sort_name" => t!("internal_cmd.desc.sort_name").to_owned(),
        "sort_ext" => t!("internal_cmd.desc.sort_ext").to_owned(),
        "sort_date" => t!("internal_cmd.desc.sort_date").to_owned(),
        "sort_size" => t!("internal_cmd.desc.sort_size").to_owned(),
        "history.forward" => t!("internal_cmd.desc.history_forward").to_owned(),
        "history.back" => t!("internal_cmd.desc.history_back").to_owned(),
        "cmdline_history" => t!("internal_cmd.desc.cmdline_history").to_owned(),
        "map_network_drive" => t!("internal_cmd.desc.map_network").to_owned(),
        "unmap_network_drive" => t!("internal_cmd.desc.unmap_network").to_owned(),
        "toggle_bar.button_bar" => t!("internal_cmd.desc.toggle_bar").to_owned(),
        "toggle_bar.vertical_button_bar" => t!("internal_cmd.desc.toggle_vbar").to_owned(),
        "panel.show_tree" => t!("internal_cmd.desc.show_tree").to_owned(),
        "panel.cycle_separate_tree" => t!("internal_cmd.desc.cycle_tree").to_owned(),
        "tree_dialog" => t!("internal_cmd.desc.tree_dialog").to_owned(),
        "terminal.maximize" => t!("internal_cmd.desc.terminal_max").to_owned(),
        "center_divider" => t!("internal_cmd.desc.center_divider").to_owned(),
        "file.associations" => t!("internal_cmd.desc.associations").to_owned(),
        "panel.toggle_comments" => t!("internal_cmd.desc.toggle_comments").to_owned(),
        "panel.toggle_auto_columns" => t!("internal_cmd.desc.toggle_auto_cols").to_owned(),
        "columns.configure" => t!("internal_cmd.desc.configure_cols").to_owned(),
        "start_menu.manager" => t!("internal_cmd.desc.start_menu").to_owned(),
        "workspaces.save_as" => t!("internal_cmd.desc.save_workspace").to_owned(),
        "workspaces.manager" => t!("internal_cmd.desc.workspaces").to_owned(),
        "settings" => t!("internal_cmd.desc.settings").to_owned(),
        "settings.host_keys" => t!("internal_cmd.desc.host_keys").to_owned(),
        "import.ssh_config" => t!("internal_cmd.desc.import_ssh").to_owned(),
        "usercmd.manager" => t!("internal_cmd.desc.usercmd").to_owned(),
        "button_bar.manager" => t!("internal_cmd.desc.button_bar").to_owned(),
        _ => row.to_owned(),
    }
}

/// The dialog's messages.
#[derive(Debug, Clone)]
pub enum InternalCmdMsg {
    /// Filter text changed.
    Filter(String),
    /// A row was chosen.
    Choose(usize),
    /// Run the chosen command.
    Run,
    /// Close the dialog.
    Close,
}

/// The filter field id.
pub const FILTER_FIELD: &str = "internal_command.filter";

/// The dialog's body.
pub fn body<'a>(dialog: &'a InternalCommandDialog, tokens: &'static Tokens) -> Element<'a, Message> {
    let all = all_commands();
    let filtered: Vec<_> = if dialog.filter.trim().is_empty() {
        all
    } else {
        let filter = dialog.filter.to_ascii_lowercase();
        all.into_iter()
            .filter(|cmd| {
                cmd.tc_name.to_ascii_lowercase().contains(&filter)
                    || cmd.row.to_ascii_lowercase().contains(&filter)
                    || cmd.description.to_ascii_lowercase().contains(&filter)
            })
            .collect()
    };

    let rows = filtered.iter().enumerate().map(|(index, cmd)| {
        let chosen = dialog.chosen == Some(index);
        let line = command_line(cmd, tokens);
        let face = container(line)
            .height(theme::ROW_HEIGHT)
            .width(Length::Fill)
            .align_y(Alignment::Center)
            .clip(true)
            .style(move |_| theme::row(tokens, chosen, true, false));
        // focus-ring: pointer only; double-click runs the command
        mouse_area(face)
            .on_press(Message::InternalCommand(InternalCmdMsg::Choose(index)))
            .on_double_click(Message::InternalCommand(InternalCmdMsg::Run))
            .interaction(Interaction::Pointer)
            .into()
    });

    let list = container(scrollable(column(rows).padding(4)))
        .width(Length::Fill)
        .height(Length::Fill)
        .style(move |_| theme::panel(tokens, false));

    // The entries are one stop of the focus ring; the arrows choose.
    let indices: Vec<usize> = (0..filtered.len()).collect();
    let list = focus::pick(list, "internal_cmd.entries", &indices, dialog.chosen.as_ref(), |index| {
        Message::InternalCommand(InternalCmdMsg::Choose(index))
    });

    let filter_input = text_input(
        t!("internal_cmd.filter_placeholder"),
        &dialog.filter,
    )
    .font(theme::UI_FONT)
    .size(theme::TEXT_SIZE)
    .padding([5, 8])
    .style(theme::text_field)
    .on_input(|text| Message::InternalCommand(InternalCmdMsg::Filter(text)))
    .id(FILTER_FIELD);

    let filter_field = layout::keyed(focus::Stop::field(filter_input, "filter"), "filter");

    let buttons = row![
        action(
            t!("internal_cmd.run"),
            dialog.chosen.map(|_| InternalCmdMsg::Run),
        ),
        Space::new().width(Length::Fill),
        action(
            t!("internal_cmd.close"),
            Some(InternalCmdMsg::Close),
        ),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    column![
        Message::titled_head(t!("internal_cmd.title")).view(tokens),
        filter_field,
        list,
        buttons,
    ]
    .spacing(12)
    .height(Length::Fill)
    .into()
}

fn command_line<'a>(
    cmd: &FilteredCommand,
    tokens: &'static Tokens,
) -> iced::widget::Row<'a, Message> {
    row![
        fit::cell(cmd.tc_name, 4, true, tokens),
        fit::cell(cmd.row, 3, false, tokens),
        fit::cell(cmd.description.clone(), 4, true, tokens),
    ]
    .width(Length::Fill)
    .spacing(12)
    .padding([4, 8])
    .align_y(Alignment::Center)
}

fn action<'a>(label: &'a str, message: Option<InternalCmdMsg>) -> Element<'a, Message> {
    let message = message.map(Message::InternalCommand);
    let face = button(layout::marked_icon_button(None, label))
        .padding([5, 12])
        .style(button::secondary)
        .on_press_maybe(message.clone());
    layout::keyed(focus::Stop::button(face, label, message), label)
}

#[cfg(test)]
#[path = "internal_command_tests.rs"]
mod tests;

impl InternalCommandDialog {
    /// Creates a new empty dialog.
    pub fn new() -> Self {
        Self::default()
    }

    /// Handles a message. Returns the keymap row name to run, if any.
    pub fn handle(&mut self, message: InternalCmdMsg) -> Option<String> {
        match message {
            InternalCmdMsg::Filter(text) => {
                self.filter = text;
                self.chosen = None;
                None
            }
            InternalCmdMsg::Choose(index) => {
                self.chosen = Some(index);
                None
            }
            InternalCmdMsg::Run => {
                if let Some(index) = self.chosen {
                    let all = all_commands();
                    let filtered: Vec<_> = if self.filter.trim().is_empty() {
                        all
                    } else {
                        let filter = self.filter.to_ascii_lowercase();
                        all.into_iter()
                            .filter(|cmd| {
                                cmd.tc_name.to_ascii_lowercase().contains(&filter)
                                    || cmd.row.to_ascii_lowercase().contains(&filter)
                                    || cmd.description.to_ascii_lowercase().contains(&filter)
                            })
                            .collect()
                    };
                    if let Some(cmd) = filtered.get(index) {
                        return self.run_command(cmd.row);
                    }
                }
                None
            }
            InternalCmdMsg::Close => None,
        }
    }

    /// Returns the keymap row to run, or None if not found.
    fn run_command(&self, row: &str) -> Option<String> {
        Some(row.to_owned())
    }
}

impl App {
    /// Opens the internal command selector dialog.
    pub(super) fn open_internal_command(&mut self) -> Vec<Effect> {
        self.internal_command = Some(InternalCommandDialog::new());
        vec![Effect::Task(operation::focus(Id::new(FILTER_FIELD)))]
    }

    /// Handles a message from the internal command dialog.
    pub(super) fn on_internal_command(&mut self, message: InternalCmdMsg) -> Vec<Effect> {
        if let Some(dialog) = self.internal_command.as_mut() {
            let message_clone = message.clone();
            let row_to_run = dialog.handle(message);
            if matches!(message_clone, InternalCmdMsg::Close | InternalCmdMsg::Run) {
                self.internal_command = None;
            }
            if let Some(row) = row_to_run {
                return self.run_keymap_row(&row);
            }
            return Vec::new();
        }
        Vec::new()
    }

    /// Runs a binding through the same UI handling as its menu or keyboard action.
    fn run_keymap_row(&mut self, row: &str) -> Vec<Effect> {
        if matches!(
            row,
            "file.shell_execute"
                | "files.feed_to_list"
                | "terminal.external"
                | "archive.pack_here"
                | "archive.extract_here"
                | "panel.save_selection"
                | "panel.toggle_terminal"
                | "panel.restore_selection"
                | "compare.select_differences"
        ) && let Some(command) = crate::app::palette::reach::palette_command(row)
        {
            return self.run_bound(command);
        }
        // Find the binding with this name in the keymap
        if let Some(binding) = self.keymap.bindings().iter().find(|b| b.name == row) {
            let command = binding.command.clone();
            return self.run_bound(command);
        }
        // Also check window keys
        if let Some(_wk) = self.keymap.window().iter().find(|w| w.name == row) {
            // Window keys are handled by the window itself; we can't dispatch them here.
            // For now, just return empty - the window key would need special handling.
            return Vec::new();
        }
        // Not found - could be a reserved key
        Vec::new()
    }
}
