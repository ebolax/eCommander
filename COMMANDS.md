# Internal Commands (`cm_*`)

This document lists the existing Total Commander aliases and additional eCommander internal
commands. Each name maps to an existing user action. Commands can be used in:

- Own commands (`usercmd.ini` sections `em_*`)
- Start menu entries (`wincmd.ini` `[user]` section)
- Button bar commands
- Commands > Execute internal command
- Shortcut assignments through Add key for an internal command

## Command Mapping Table

The shortcut columns show factory defaults from `crates/rc-engine/keymap/default.json`,
without user overrides. Commands remain sorted alphabetically. Multiple shortcuts in a cell
run the same action. **None** means the action has no default shortcut; it can still be used
through its menu/internal command or assigned a key in Settings > Shortcuts.

| Command | Default shortcuts | Context | Action | Description |
|---|---|---|---|---|
| `cm_addfilenametocmdline` | `Ctrl+Enter` | File list/tree | `cmdline_insert_name` | Insert the selected file's name into the command line |
| `cm_addfoldertohotlist` | None | - | `hotlist.add_current` | Add current folder to directory hotlist |
| `cm_addpathandfilenametocmdline` | `Ctrl+Shift+Enter` | File list/tree | `cmdline_insert_path` | Insert the selected file's full path into the command line |
| `cm_addpathtocmdline` | `Ctrl+P` | File list/tree | `cmdline_insert_folder` | Insert the current folder path into the command line |
| `cm_applylastfilter` | `Ctrl+Shift+S` | File list/tree | `filter_last` | Quick filter: the last filter again |
| `cm_calculatespace` | `Ctrl+L` | File list/tree | `file.dir_size` | Calculate and show the size of selected directories |
| `cm_centerdivider` | None | - | `center_divider` | Divider to 50 % |
| `cm_changepath` | None | - | `panel.change_path` | Change current folder path |
| `cm_clearall` | `Ctrl+NumSubtract` | File list/tree | `panel.deselect_all` | Deselect all files in the active panel |
| `cm_closealltabs` | None | - | `tabs.close_all` | Close all tabs |
| `cm_closecurrenttab` | `Cmd+W` | File list/tree | `tabs.close` | Close the current tab |
| `cm_combinefiles` | `Ctrl+Shift+F12` | File list/tree | `combine_files` | Combine split files into one |
| `cm_commandpalette` | `Cmd+Shift+P` | File list/tree | `palette` | Command palette |
| `cm_comparedirs` | `Shift+F2` | File list/tree | `compare.select_differences` | Compare two directories and select differences |
| `cm_comparefilesbycontent` | `Ctrl+Shift+F3` | File list/tree | `compare.by_content` | Compare two files by content |
| `cm_configurebuttonbars` | None | - | `button_bar.manager` | Button bars |
| `cm_configurecolumns` | None | - | `columns.configure` | Column sets... |
| `cm_configurehotlist` | None | - | `hotlist.configure` | Configure directory hotlist |
| `cm_contextmenu` | `Shift+F10`, `ContextMenu` | File list/tree | `panel.context_menu` | Show the context menu for the selected item |
| `cm_copy` | `F5` | File list/tree | `copy` | Copy files |
| `cm_copyfullnamestoclip` | `Ctrl+Shift+C` | File list/tree | `copy_full_paths` | Copy full paths of selected files to clipboard |
| `cm_copynamestoclip` | None | - | `copy_names` | Copy names to the clipboard |
| `cm_copysamepanel` | `Shift+F5` | File list/tree | `copy_here` | Copy files to the same panel |
| `cm_copytabtootherpanel` | None | - | `tabs.copy_to_other` | Copy the tab to the other panel |
| `cm_copytoclipboard` | `Cmd+C` | File list/tree | `clipboard_copy_files` | Copy selected files to clipboard |
| `cm_countdircontent` | `Option+Shift+Enter` | File list/tree | `panel.count_dir_content` | Count files and sizes in directories |
| `cm_createchecksums` | `Ctrl+Shift+F9` | File list/tree | `checksum_create` | Create checksum files (SFV, MD5, SHA256) |
| `cm_createlink` | `Ctrl+Shift+F5` | File list/tree | `file.create_link` | Create a link or shortcut |
| `cm_cursordown` | `ArrowDown` | File list/tree | `cursor_down` | Cursor down |
| `cm_cursorfirst` | `Home` | File list/tree | `cursor_first` | Cursor to the first entry |
| `cm_cursorlast` | `End` | File list/tree | `cursor_last` | Cursor to the last entry |
| `cm_cursorleft` | `ArrowLeft` | File list/tree | `cursor_left` | Cursor to the previous column (brief view) |
| `cm_cursorpagedown` | `PageDown` | File list/tree | `cursor_page_down` | Cursor a page down |
| `cm_cursorpageup` | `PageUp` | File list/tree | `cursor_page_up` | Cursor a page up |
| `cm_cursorright` | `ArrowRight` | File list/tree | `cursor_right` | Cursor to the next column (brief view) |
| `cm_cursorup` | `ArrowUp` | File list/tree | `cursor_up` | Cursor up |
| `cm_cuttoclipboard` | `Cmd+X` | File list/tree | `clipboard_cut_files` | Cut selected files to clipboard |
| `cm_cycleseparatetree` | `Ctrl+Shift+F8` | File list/tree | `panel.cycle_separate_tree` | Separate tree: off, one, two |
| `cm_delete` | `F8`, `Delete` | File list/tree | `delete` | Delete files |
| `cm_deletepermanently` | `Shift+F8`, `Shift+Delete` | File list/tree | `delete_permanent` | Delete permanently |
| `cm_dirbranch` | `Ctrl+B` | File list/tree | `panel.branch_view` | Show branch view (tree of subdirectories) |
| `cm_dirbranchsel` | `Ctrl+Shift+B` | File list/tree | `branch_view_selection` | Branch view with selection |
| `cm_directoryhistory` | `Option+ArrowDown` | File list/tree | `history.list` | Show directory history |
| `cm_directoryhotlist` | `Ctrl+D` | File list/tree | `hotlist.list` | Show directory hotlist |
| `cm_diskusage` | `Ctrl+Shift+L` | File list/tree | `files.disk_usage_dialog` | Disk usage |
| `cm_edit` | `F4` | File list/tree | `edit_file` | Edit file |
| `cm_editnewfile` | `Shift+F4` | File list/tree | `new_text_file` | Create and edit new text file |
| `cm_exchange` | `Ctrl+U` | File list/tree | `panel.swap` | Swap left and right panels |
| `cm_exchangeselection` | `NumMultiply` | File list/tree | `panel.invert_selection` | Invert selection |
| `cm_exchangewithtabs` | `Ctrl+Shift+U` | File list/tree | `swap_with_tabs` | Swap panels including their tabs |
| `cm_executeinternalcommand` | None | - | `commands.execute_internal` | Execute internal command... |
| `cm_exit` | `F10` | File list/tree | `app.quit` | Exit the program |
| `cm_externalterminal` | None | - | `terminal.external` | Open the configured external terminal in the active local panel folder |
| `cm_feedtolist` | None | - | `files.feed_to_list` | Feed results from the open Search window to its source panel, like Feed to listbox; no default shortcut |
| `cm_fileassociations` | None | - | `file.associations` | Internal associations |
| `cm_filefilter` | `Ctrl+F12` | File list/tree | `panel.file_filter` | User-defined file filter |
| `cm_finderinfo` | None | - | `shell.info` | Finder Get Info |
| `cm_focusbuttonbar` | `Option+Shift+F11` | File list/tree | `button_bar_focus` | Keyboard into the button bar |
| `cm_focusseparatetree` | `Shift+Tab` | File list/tree | `tree_focus` | Between the file list and its separate tree |
| `cm_focusverticalbuttonbar` | `Option+Shift+F12` | File list/tree | `vertical_button_bar_focus` | Keyboard into the vertical button bar |
| `cm_foldertreedialog` | `Option+F10` | File list/tree | `tree_dialog` | Folder tree dialog |
| `cm_ftpconnect` | `Cmd+F` | File list/tree | `connections.manager` | Open connection manager |
| `cm_ftpdisconnect` | `Ctrl+Shift+F` | File list/tree | `disconnect` | Disconnect current connection |
| `cm_ftpnew` | `Ctrl+N` | File list/tree | `connections.quick_connect` | Quick connect dialog |
| `cm_gotonextdir` | `Option+ArrowRight` | File list/tree | `history.forward` | Go to next directory in history |
| `cm_gotoparent` | `Backspace`, `Ctrl+PageUp` | File list/tree | `parent_folder` | Go to parent folder |
| `cm_gotopreviousdir` | `Option+ArrowLeft` | File list/tree | `history.back` | Go to previous directory in history |
| `cm_gotoroot` | `Ctrl+\` | File list/tree | `root_folder` | Go to root folder |
| `cm_hostkeys` | None | - | `settings.host_keys` | Host keys... |
| `cm_importsshconfig` | None | - | `import.ssh_config` | Import ssh_config... |
| `cm_leftchangedrive` | `Option+F1` | File list/tree | `drive_menu_left` | Show drive menu for left panel |
| `cm_list` | `F3` | File list/tree | `view_file` | View file externally |
| `cm_locktab` | None | - | `tabs.lock` | Lock or unlock the tab |
| `cm_lockvault` | None | - | `vault.lock` | Lock vault |
| `cm_maximizeterminal` | `Ctrl+[Quote]` | Everywhere | `terminal.maximize` | Terminal over the whole window width, and back |
| `cm_mkdir` | `F7` | File list/tree | `mkdir` | Create directory |
| `cm_mountnetworkshare` | None | - | `map_network_drive` | Map network drive... |
| `cm_multirenamefiles` | `Ctrl+M` | File list/tree | `multi_rename.open_dialog` | Open multi-rename dialog |
| `cm_open` | `Enter` | File list/tree | `file.open` | Open: show a folder, start a program, open a file, verify a checksum file |
| `cm_opendirinnewtab` | `Ctrl+ArrowUp` | File list/tree | `tab_open_cursor` | Open folder under cursor in new tab |
| `cm_opendirinnewtabother` | `Ctrl+Shift+ArrowUp` | File list/tree | `tab_open_cursor_other` | Open folder under cursor in new tab in other panel |
| `cm_openentry` | `Ctrl+PageDown` | File list/tree | `panel.open_entry` | Open the entry under the cursor, also an archive |
| `cm_opennewtab` | `Cmd+T` | File list/tree | `tabs.open` | Open new tab |
| `cm_openterminal` | `Ctrl+Shift+[Semicolon]`, `Ctrl+Shift+[Backquote]` | File list/tree | `terminal.open` | New terminal, with a shell choice |
| `cm_openterminalhere` | None | - | `panel.open_terminal_here` | Terminal in the panel's folder |
| `cm_openwith` | None | - | `shell.open_with` | Open With |
| `cm_operationqueue` | `Ctrl+Shift+Q` | File list/tree | `queue.window` | Queue of the file operations |
| `cm_packanddelete` | `Option+Shift+F5` | File list/tree | `pack_and_delete` | Pack and delete the packed files |
| `cm_packfiles` | `Option+F5` | File list/tree | `archive.pack` | Pack files into archive |
| `cm_packfileshere` | None | - | `archive.pack_here` | Open Pack with the active folder as the destination |
| `cm_pastefromclipboard` | `Cmd+V` | File list/tree | `clipboard_paste_files` | Paste files from clipboard |
| `cm_pasteimagetoterminal` | `Ctrl+Option+V` | Everywhere | `terminal.paste_image` | Paste the clipboard's image into the terminal as a file path |
| `cm_properties` | `Option+Enter` | File list/tree | `file.properties` | Show file properties |
| `cm_quickfilter` | `Ctrl+S` | File list/tree | `panel.filter` | Quick filter |
| `cm_quicklook` | None | - | `shell.quick_look` | Quick Look |
| `cm_remoteeditfiles` | None | - | `remote_edit.window` | Server files being edited |
| `cm_renameonly` | `Shift+F6` | File list/tree | `rename` | Rename file |
| `cm_renametab` | None | - | `tabs.rename_current` | Rename current tab |
| `cm_renmov` | `F6` | File list/tree | `move` | Move files |
| `cm_rereadsource` | `Ctrl+R`, `F2` | File list/tree | `panel.refresh` | Refresh panel |
| `cm_restoreselection` | `NumDivide` | File list/tree | `panel.restore_selection` | Restore saved selection |
| `cm_revealinfinder` | None | - | `shell.reveal` | Reveal in Finder |
| `cm_rightchangedrive` | `Option+F2` | File list/tree | `drive_menu_right` | Show drive menu for right panel |
| `cm_saveselection` | None | - | `panel.save_selection` | Save selection names for restoring in either panel |
| `cm_saveworkspace` | None | - | `workspaces.save_as` | Save current state as... |
| `cm_searchfor` | `Option+F7` | File list/tree | `files.find_dialog` | Find files dialog |
| `cm_selectall` | `Cmd+A`, `Ctrl+NumAdd` | File list/tree | `panel.select_all` | Select all files |
| `cm_selectandcalculatesize` | `Space` | File list/tree | `panel.select_and_size` | Select the entry under the cursor; count a folder's size |
| `cm_selectcurrentextension` | `Option+NumAdd` | File list/tree | `select_extension` | Select files with same extension |
| `cm_selectdown` | `Shift+ArrowDown` | File list/tree | `select_down` | Select while moving down |
| `cm_selectfirst` | `Shift+Home` | File list/tree | `select_first` | Select to the first entry |
| `cm_selectlast` | `Shift+End` | File list/tree | `select_last` | Select to the last entry |
| `cm_selectpagedown` | `Shift+PageDown` | File list/tree | `select_page_down` | Select a page down |
| `cm_selectpageup` | `Shift+PageUp` | File list/tree | `select_page_up` | Select a page up |
| `cm_selectup` | `Shift+ArrowUp` | File list/tree | `select_up` | Select while moving up |
| `cm_services` | None | - | `shell.services` | Services |
| `cm_settings` | None | - | `settings` | Settings |
| `cm_settingsappearance` | None | - | `settings.appearance` | Open Appearance settings |
| `cm_settingsfolders` | None | - | `settings.folders` | Open Folders settings |
| `cm_settingskeyboard` | None | - | `settings.keyboard` | Open Keyboard settings |
| `cm_settingsprograms` | None | - | `settings.programs` | Open Programs settings |
| `cm_settingsretention` | None | - | `settings.retention` | Open Retention settings |
| `cm_settingsshortcuts` | None | - | `settings.shortcuts` | Open Shortcuts settings |
| `cm_settingsterminal` | None | - | `settings.terminal` | Open Terminal settings |
| `cm_settingstransfers` | None | - | `settings.transfers` | Open Transfers settings |
| `cm_share` | None | - | `shell.share` | Share selected files |
| `cm_shellexecute` | None | - | `file.shell_execute` | Open the item under the cursor with macOS; launch `.app` bundles instead of entering them |
| `cm_showallfiles` | `Ctrl+F10` | File list/tree | `file_filter_all` | Show all files |
| `cm_showcmdlinehistory` | `Option+F8` | File list/tree | `cmdline_history` | Show command line history |
| `cm_showtree` | `Ctrl+F8` | File list/tree | `panel.show_tree` | Folder tree in the panel |
| `cm_shrinkselection` | `NumSubtract` | File list/tree | `panel.deselect_by_mask` | Deselect by mask |
| `cm_splitfile` | `Ctrl+Shift+F11` | File list/tree | `split_file` | Split file into parts |
| `cm_spreadselection` | `NumAdd` | File list/tree | `panel.select_by_mask` | Select by mask |
| `cm_srcbrief` | `Ctrl+F1` | File list/tree | `view_brief` | Brief view |
| `cm_srcbydatetime` | `Ctrl+F5` | File list/tree | `sort_date` | Sort by date |
| `cm_srcbyext` | `Ctrl+F4` | File list/tree | `sort_ext` | Sort by extension |
| `cm_srcbyname` | `Ctrl+F3` | File list/tree | `sort_name` | Sort by name |
| `cm_srcbysize` | `Ctrl+F6` | File list/tree | `sort_size` | Sort by size |
| `cm_srcfull` | `Ctrl+F2` | File list/tree | `view_full` | Full view |
| `cm_startmenu` | None | - | `start_menu.manager` | Change Start menu |
| `cm_stopallforwards` | None | - | `forwards.stop_all` | Stop all port forwards |
| `cm_switchpanel` | `Tab` | File list/tree | `panel.switch_active` | Switch to the other panel |
| `cm_switchtonexttab` | `Ctrl+Tab` | File list/tree | `tabs.next` | Switch to next tab |
| `cm_switchtoprevioustab` | `Ctrl+Shift+Tab` | File list/tree | `tab_previous` | Switch to previous tab |
| `cm_syncdirs` | `Option+Shift+F2` | File list/tree | `sync.open_dialog` | Synchronize directories dialog |
| `cm_tablist` | `Ctrl+Shift+A` | Everywhere | `tab_list` | List of the tabs, or of the terminal's sessions |
| `cm_tabmenu` | None | - | `tabs.menu_current` | Open current tab menu |
| `cm_thumbnails` | `Ctrl+Shift+F1` | File list/tree | `view_thumbnails` | Thumbnails view |
| `cm_toggleautomaticcolumns` | None | - | `panel.toggle_auto_columns` | Switch the automatic column sets on or off |
| `cm_togglecommandline` | None | - | `toggle_bar.command_line` | Show/hide the command line |
| `cm_togglecommandlineandlist` | None | File list/command line | `cmdline_toggle_focus` | Switch focus between the command line and active file list, preserving command text; requires a visible command line and a local file panel |
| `cm_togglecomments` | `Ctrl+Shift+F2` | File list/tree | `panel.toggle_comments` | Comments view |
| `cm_toggledrivebar` | None | - | `toggle_bar.drive_bar` | Show/hide the drive buttons |
| `cm_togglefolderwatch` | None | - | `panel.toggle_watch` | Switch the file watcher on or off |
| `cm_togglefunctionkeybar` | None | - | `toggle_bar.function_key_bar` | Show/hide the function-key bar |
| `cm_togglehiddenfiles` | None | - | `panel.toggle_hidden` | Show or hide hidden files |
| `cm_toggleignorelist` | None | - | `panel.toggle_ignore_list` | Switch the ignore list on or off |
| `cm_toggleselection` | `Insert` | File list/tree | `panel.toggle_cursor_selection` | Select the entry under the cursor and move down |
| `cm_togglestatusbar` | None | - | `toggle_bar.status_bar` | Show/hide the status bar |
| `cm_toggleterminalandlist` | `Ctrl+[Semicolon]`, `Ctrl+[Backquote]` | Everywhere | `panel.toggle_terminal` | Switch between the active panel's file list and embedded terminal (Commands > File list or terminal) |
| `cm_transferleft` | `Ctrl+ArrowLeft` | File list/tree | `transfer_left` | Transfer to left panel |
| `cm_transferright` | `Ctrl+ArrowRight` | File list/tree | `transfer_right` | Transfer to right panel |
| `cm_unmountnetworkshare` | None | - | `unmap_network_drive` | Disconnect network drive... |
| `cm_unpackfiles` | `Option+F6`, `Option+F9` | File list/tree | `archive.extract` | Unpack archive |
| `cm_unpackfileshere` | None | - | `archive.extract_here` | Open Unpack with the active folder as the destination |
| `cm_unselectcurrentextension` | `Option+NumSubtract` | File list/tree | `deselect_extension` | Deselect files with same extension |
| `cm_usercommands` | None | - | `usercmd.manager` | User commands |
| `cm_verifychecksums` | `Ctrl+Shift+F10` | File list/tree | `checksum_verify` | Verify checksums |
| `cm_viewmenu` | None | - | `panel.view_menu` | Open panel view menu |
| `cm_viewwithdefaultapp` | `Option+F3` | File list/tree | `view_file_alt` | Open with Default App |
| `cm_visbuttonbar` | None | - | `toggle_bar.button_bar` | Toggle button bar visibility |
| `cm_visbuttonbar2` | None | - | `toggle_bar.vertical_button_bar` | Toggle vertical button bar visibility |
| `cm_workspaces` | `Ctrl+Shift+W` | File list/tree | `workspaces.manager` | Workspaces |

## Default shortcut notation and behavior

- **Cmd** is the macOS Command key (`Meta` in the source); **Option** is `Alt` in the source.
  **Ctrl** is the separate Control key.
- **File list/tree** shortcuts apply to the active file panel or folder tree. Tree navigation,
  text editing and open dialogs retain their contextual input handling.
- **Everywhere** shortcuts also apply while a terminal is active. Other keys remain available
  to the terminal's shell/program; dialog and prompt handling still takes priority.
- `NumAdd`, `NumSubtract`, `NumMultiply` and `NumDivide` mean the numeric keypad's
  `+`, `-`, `*` and `/` keys, not the main keyboard's keys. `ContextMenu` is a dedicated
  context-menu key; `Shift+F10` provides the same default action.
- `[Semicolon]`, `[Backquote]` and `[Quote]` identify physical key positions rather than
  literal typed characters. On a US layout these are the `;`, `` ` `` and `'` keys.
  The application displays their labels for the current keyboard layout.
- Removing or changing a default shortcut is supported for every listed action. **Reset**
  restores the selected action's defaults; **Reset all** restores the entire default keymap.
  Changes take effect after **Apply** or **OK**. During shortcut recording, Escape and Tab
  are valid assignments; use **Cancel recording** to stop recording.

Some default key behavior belongs to the current UI context rather than a separate row in
`default.json`:

| Key/context | Default behavior |
|---|---|
| `Escape` in a dialog or prompt | Cancel/close the current dialog or prompt. |
| `Escape` while waiting, searching or entering a command | Existing cancellation, search/filter exit or command-line clearing takes priority. |
| `Escape` in an idle file panel | Deselect the active panel when **The Escape key deselects all files** is enabled (default: on), unless Escape has an explicit shortcut assignment. |
| `Tab`, `Shift+Tab` in a dialog | Move focus between the dialog's controls; the global panel shortcuts do not replace dialog navigation. |
| `Enter` in a nonempty command line | Run the entered command. `Shift+Enter` requests keeping its console open. |
| `Ctrl+Option` + a letter in the file list | Start quick search with the default quick-search preference, unless that chord has an explicit shortcut assignment. |
| Default `F10` Quit binding | Close an open dialog, otherwise request Quit. Settings > Shortcuts can reassign it; `keys.f10` controls the default Quit binding's close/quit/off behavior. |

The `terminal.paste_image` default is listed because it exists in the keymap; image clipboard
reading remains unavailable in this build, as noted under Action behavior.

## Notes

1. **Case-insensitive**: Total Commander compares command names without regard to case. eCommander does the same.
2. **Unknown commands**: A command name not listed here is not an error at import time. The import keeps it with a note, and running it will answer `user_command_unknown_row`.
3. **No default key**: Some commands (like `cm_visbuttonbar` and `cm_visbuttonbar2`) have no default key in Total Commander either. They are accessible through the palette or the View menu.
4. **Mapping source**: The mapping is defined in `crates/rc-engine/src/user_commands/tc_names.rs` (`TC_NAMES` constant).

## Usage Examples

### Feed search results to a panel

`cm_feedtolist` (`files.feed_to_list`) runs the Search window's **Feed to listbox** action.
It transfers the current results to the search's source panel and closes the Search window.
It does nothing when the Search window is closed or has no results. As with the button,
results already found during an ongoing search can be fed; this stops that search.

In the fed result list, **Backspace** first restores the result root's normal folder listing.
Pressing it again goes to the parent folder. This also applies to duplicate-search results.

There is no default shortcut. In **Settings > Shortcuts**, use **Add key for an internal command...**,
select `cm_feedtolist` from the alphabetic list, record the desired shortcut, and Apply/OK. The assignment uses the
existing conflict checks and is saved with the other shortcut overrides. Within Search,
text fields retain captured character input, including Option+letter characters; use a
Cmd/Ctrl combination or an available function key for reliable access while editing text.

Internal actions in User Commands, Start menu entries, button bars and file associations share
the same alphabetic picker. **Add internal command** appends the selected command to the
command field; repeated selections build a comma-separated sequence. The field stays editable
for removing or reordering rows and preserving imported definitions.

The same forms offer a user-command picker, sorted by `em_*` name and showing each command's
tooltip. For **Kind: User command**, selection replaces the single referenced command.
For **Kind: Internal**, **Add user command** appends the selection to the command sequence.
Shortcuts uses the same alphabetic user-command list. Existing references remain editable,
including names whose user command has been deleted; selection does not create new commands.

### In own commands (`usercmd.ini`)
```ini
[em_CopyAndView]
cmd=cm_copy
param=cm_list
```

### In Start menu (`wincmd.ini`)
```ini
[user]
menu1=Copy & View
cmd1=cm_copy,cm_list
```

### In button bar
A button can run `cm_copy` directly as its command.

## Program Parameters

In **Start > Change start menu**, select **Kind: Program** to use the following
placeholders in **Parameters**. The same expansion applies to Program actions in
user commands and button bars.

The **source panel** is the panel from which the command runs, normally the active
panel. The **target panel** is the opposite panel. Placeholders are expanded when
the program runs, using the current folders, cursor entries and selections.

### Folders, Names and Selections

| Parameter | Description |
|---|---|
| `%P` | Source panel's current folder, including the trailing `/`. |
| `%N` | Name of the entry under the source panel's cursor, including its extension, without its folder. Empty when there is no cursor entry. |
| `%T` | Target panel's current folder, including the trailing `/`. |
| `%M` | Name of the entry under the target panel's cursor, including its extension, without its folder. Empty when there is no cursor entry. |
| `%O` | Source cursor entry's name without its final extension. |
| `%E` | Source cursor entry's final extension, without the dot. Empty when there is no extension. |
| `%S` | Selected entry names in the source panel, in panel order, passed as separate arguments. Uses the cursor entry when nothing is selected, unless `%Y` is present. |
| `%R` | Selected entry names in the target panel, in panel order, passed as separate arguments. Uses that panel's cursor entry when nothing is selected, unless `%Y` is present. |
| `%P%N` | Full path of the source cursor entry: source folder followed by its name. |
| `%T%M` | Full path of the target cursor entry: target folder followed by its name. |
| `%P%S` | Full paths of the source selection, one argument per entry. Uses the source cursor entry when nothing is selected, unless `%Y` is present. |
| `%T%R` | Full paths of the target selection, one argument per entry. Uses the target cursor entry when nothing is selected, unless `%Y` is present. |

### Temporary List Files

Each placeholder below expands to the **path of a generated text file**, passed as
one argument. The file contains source-panel selected entries in panel order, one
per line. When nothing is selected, it contains the cursor entry instead; `%Y`
disables that fallback and produces an empty list.

| Parameter | File contents | Encoding on macOS |
|---|---|---|
| `%L` | Full paths, including each entry's folder and name. | UTF-8; the legacy system-encoding variant uses UTF-8 on macOS. |
| `%F` | Entry names only, including extensions, without folders. | UTF-8; the legacy system-encoding variant uses UTF-8 on macOS. |
| `%UL` | Full paths, including each entry's folder and name. | UTF-8. |
| `%UF` | Entry names only, including extensions, without folders. | UTF-8. |
| `%WL` | Full paths, including each entry's folder and name. | UTF-16 little-endian, with a byte order mark (BOM). |
| `%WF` | Entry names only, including extensions, without folders. | UTF-16 little-endian, with a byte order mark (BOM). |

List files use LF line endings. They remain available after the launched program
returns, so an application can forward the request to an already running instance.
They are cleaned up when eCommander exits, or on a later startup after the creating
process has ended.

### Modifiers and Literal Characters

| Syntax | Description |
|---|---|
| `?` at the beginning | Opens a parameter-editing prompt before starting the program. Leading whitespace before `?` is allowed. Confirmed parameters are then expanded normally. |
| `%Y` | Disables the cursor-entry fallback for `%S`, `%R`, `%P%S`, `%T%R` and list files. Each affected panel contributes only explicitly selected entries. Applies throughout the parameter template and inserts no text. |
| `%Q` | Accepted for Total Commander compatibility and inserts no text. It has no effect on macOS: expanded names already remain individual arguments, including names containing spaces. |
| `%%` | Inserts a literal percent sign (`%`). |

### Examples and Expansion Rules

| Parameters | Result |
|---|---|
| `%P%N` | Pass the source cursor entry's full path as one argument. |
| `%P%S` | Pass every selected source entry's full path as a separate argument. |
| `%P%S %T` | Pass source entry paths followed by the target folder. |
| `--file-list %UL` | Pass `--file-list` and the path of a UTF-8 list containing source entry paths. The chosen program must support reading such a list. |
| `?--input %P%N` | Ask the user to review or edit the parameters before expanding them and starting the program. |

- Panel-based folder/name placeholders and list files require the relevant panel to
  show a local folder. Remote and archive panel paths cannot be passed through
  these placeholders to a local program.
- Placeholder spelling is case-sensitive. Lowercase short-name variants such as
  `%p` and `%n` are not expanded. Unknown placeholders remain literal text. `%1`
  and `%2` are file-association substitutions, not Start menu parameters.
- Parameters are split into arguments before placeholder values are inserted.
  Single or double quotes group literal text containing spaces; a backslash escapes
  the next character outside quotes. Expanded paths and names containing spaces or
  quotes stay within their arguments without extra quoting around placeholders.
- Expansion does not execute shell syntax. Pipes, redirection and shell variables
  are not evaluated by the parameter parser.
- Implementation references: `crates/rc-engine/src/user_commands/params.rs`,
  `list_files.rs`, `model.rs` and `run.rs`.

### Administrator Privileges on macOS

**Run with administrator privileges** uses the macOS authorization dialog to launch
the Program action as root. The same option is shared by Start menu entries, user
commands, button-bar programs and internal file associations. Existing stored
`elevated` flags are preserved. The command line's `*<line>` prefix uses the same
launcher, with `/bin/sh -c` for the explicitly entered shell command.

Program parameters retain their expanded argument boundaries and configured start
folder. Authorization cancellation starts nothing and shows a status message;
authorization, launch and program failures report a numeric error in the status bar. Credentials are
handled by macOS and are never requested or stored by eCommander. Elevated programs
run in the administrator environment with standard input/output redirected away
from the UI. A background Rust task keeps the authorization process alive until
the program exits and reports success, cancellation or failure; it does not block
the engine command queue. This option does not open an interactive terminal.

## Action behavior

Commands run on the active panel, selected files or cursor entry, as their menu/keyboard
actions do. File dialogs retain their prompts and cancellation; Close all tabs retains its
confirmation. Folder-tree and other UI actions run by action name, independently of the
current shortcut assignment. Internal commands accept no Program parameters.

Every shortcut in Settings > Shortcuts can be changed, removed or reset, including window
actions such as clipboard operations, the command palette and the folder-tree dialog.
Add key for an internal command assigns additional shortcuts using the same conflict checks
and persisted overrides. Escape and Tab can be recorded; Cancel recording stops the recorder.
Dialog navigation, cancellation, text editing and terminal input keep their contextual priority.
Removing all shortcuts from an action leaves it available through its menu/internal command.
Reset restores the action's default keys; Reset all restores the entire default keymap.

Native Quick Look, Finder, Open With, Share and Services use the current local selection
(or the current folder when no entry is selected), with the existing 500-entry limit.
Open With and Services open native choice menus. Their actual macOS behavior requires
an interactive window; archive/remote selections are refused.

Unavailable context retains the action's existing behavior. For example, disconnect has no
effect on a local folder, Feed to list needs search results, and the existing terminal-image
paste stub remains unavailable. These commands do not create removed features.

User-defined themes, workspaces, column sets, connections and `em_` commands remain dynamic
items in their existing managers/pickers; opening a manager is exposed here, while applying
a particular stored item still uses that item's existing action and identity. Dialog field
edits, confirmation buttons and OS-provided service/application choices are not separate
parameterless commands. Internal command sequences retain their existing asynchronous
behavior: a dialog does not suspend subsequent commands until confirmation.
