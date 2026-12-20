//! UI-owned internal actions. This allowlist keeps shortcut assignment and engine handoff
//! independent of registry deserialization and of the user's current shortcut bindings.

/// Known window rows, including the standard window keys and menu-only actions.
pub const ROWS: &[&str] = &[
    "button_bar.manager",
    "center_divider",
    "clipboard_copy_files",
    "clipboard_cut_files",
    "clipboard_paste_files",
    "cmdline_history",
    "cmdline_insert_folder",
    "cmdline_insert_name",
    "cmdline_insert_path",
    "cmdline_toggle_focus",
    "columns.configure",
    "commands.execute_internal",
    "copy_names",
    "disconnect",
    "file.associations",
    "file.open_image_internal",
    "forwards.stop_all",
    "hotlist.add_current",
    "hotlist.configure",
    "import.ssh_config",
    "map_network_drive",
    "palette",
    "panel.change_path",
    "panel.open_terminal_here",
    "panel.toggle_auto_columns",
    "panel.toggle_hidden",
    "panel.toggle_ignore_list",
    "panel.toggle_watch",
    "panel.view_menu",
    "remote_edit.window",
    "settings",
    "settings.appearance",
    "settings.folders",
    "settings.host_keys",
    "settings.keyboard",
    "settings.programs",
    "settings.retention",
    "settings.shortcuts",
    "settings.terminal",
    "settings.transfers",
    "shell.info",
    "shell.open_with",
    "shell.quick_look",
    "shell.reveal",
    "shell.services",
    "shell.share",
    "start_menu.manager",
    "tab_list",
    "tabs.close_all",
    "tabs.copy_to_other",
    "tabs.lock",
    "tabs.menu_current",
    "tabs.rename_current",
    "tree_dialog",
    "tree_focus",
    "unmap_network_drive",
    "usercmd.manager",
    "vault.lock",
    "workspaces.save_as",
];

#[must_use]
pub fn contains(name: &str) -> bool {
    ROWS.binary_search(&name).is_ok()
}

#[cfg(test)]
#[path = "window_rows_tests.rs"]
mod tests;
