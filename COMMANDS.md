# Internal Commands (Total Commander `cm_*` Commands)

This document lists the Total Commander internal commands (`cm_*`) that eCommander recognizes and maps to its own keymap rows. These commands can be used in:
- Own commands (`usercmd.ini` sections `em_*`)
- Start menu entries (`wincmd.ini` `[user]` section)
- Button bar commands
- Typed directly in the command line

## Command Mapping Table

| Total Commander Command | eCommander Keymap Row | Description |
|------------------------|----------------------|-------------|
| `cm_addfilenametocmdline` | `cmdline_insert_name` | Insert the selected file's name into the command line |
| `cm_addpathandfilenametocmdline` | `cmdline_insert_path` | Insert the selected file's full path into the command line |
| `cm_addpathtocmdline` | `cmdline_insert_folder` | Insert the current folder path into the command line |
| `cm_calculatespace` | `file.dir_size` | Calculate and show the size of selected directories |
| `cm_clearall` | `panel.deselect_all` | Deselect all files in the active panel |
| `cm_closecurrenttab` | `tabs.close` | Close the current tab |
| `cm_combinefiles` | `combine_files` | Combine split files into one |
| `cm_comparedirs` | `compare.select_differences` | Compare two directories and select differences |
| `cm_comparefilesbycontent` | `compare.by_content` | Compare two files by content |
| `cm_contextmenu` | `panel.context_menu` | Show the context menu for the selected item |
| `cm_copy` | `copy` | Copy files (F5) |
| `cm_copyfullnamestoclip` | `copy_full_paths` | Copy full paths of selected files to clipboard |
| `cm_copysamepanel` | `copy_here` | Copy files to the same panel (Shift+F5) |
| `cm_copytoclipboard` | `clipboard_copy_files` | Copy selected files to clipboard |
| `cm_countdircontent` | `panel.count_dir_content` | Count files and sizes in directories (Space) |
| `cm_createchecksums` | `checksum_create` | Create checksum files (SFV, MD5, SHA256) |
| `cm_cuttoclipboard` | `clipboard_cut_files` | Cut selected files to clipboard |
| `cm_delete` | `delete` | Delete files (F8) |
| `cm_dirbranch` | `panel.branch_view` | Show branch view (tree of subdirectories) |
| `cm_dirbranchsel` | `branch_view_selection` | Branch view with selection |
| `cm_directoryhistory` | `history.list` | Show directory history (Alt+Down) |
| `cm_directoryhotlist` | `hotlist.list` | Show directory hotlist (Ctrl+D) |
| `cm_edit` | `edit_file` | Edit file (F4) |
| `cm_editnewfile` | `new_text_file` | Create and edit new text file (Shift+F4) |
| `cm_exchange` | `panel.swap` | Swap left and right panels |
| `cm_exchangeselection` | `panel.invert_selection` | Invert selection |
| `cm_exchangewithtabs` | `swap_with_tabs` | Swap panels including their tabs |
| `cm_exit` | `app.quit` | Exit the program (F10) |
| `cm_externalterminal` | `terminal.external` | Open the configured external terminal in the active local panel folder |
| `cm_ftpconnect` | `connections.manager` | Open connection manager |
| `cm_ftpdisconnect` | `disconnect` | Disconnect current connection |
| `cm_ftpnew` | `connections.quick_connect` | Quick connect dialog |
| `cm_gotonextdir` | `history.forward` | Go to next directory in history |
| `cm_gotoparent` | `parent_folder` | Go to parent folder |
| `cm_gotopreviousdir` | `history.back` | Go to previous directory in history |
| `cm_gotoroot` | `root_folder` | Go to root folder |
| `cm_leftchangedrive` | `drive_menu_left` | Show drive menu for left panel |
| `cm_list` | `view_file` | View file externally (F3) |
| `cm_mkdir` | `mkdir` | Create directory (F7) |
| `cm_multirenamefiles` | `multi_rename.open_dialog` | Open multi-rename dialog (Ctrl+M) |
| `cm_opendirinnewtab` | `tab_open_cursor` | Open folder under cursor in new tab |
| `cm_opendirinnewtabother` | `tab_open_cursor_other` | Open folder under cursor in new tab in other panel |
| `cm_opennewtab` | `tabs.open` | Open new tab |
| `cm_packfiles` | `archive.pack` | Pack files into archive |
| `cm_packfileshere` | `archive.pack_here` | Open Pack with the active folder as the destination |
| `cm_pastefromclipboard` | `clipboard_paste_files` | Paste files from clipboard |
| `cm_properties` | `file.properties` | Show file properties (Alt+Enter) |
| `cm_quickfilter` | `panel.filter` | Quick filter |
| `cm_renameonly` | `rename` | Rename file (Shift+F6) |
| `cm_renmov` | `move` | Move files (F6) |
| `cm_rereadsource` | `panel.refresh` | Refresh panel (Ctrl+R) |
| `cm_restoreselection` | `panel.restore_selection` | Restore saved selection |
| `cm_rightchangedrive` | `drive_menu_right` | Show drive menu for right panel |
| `cm_saveselection` | `panel.save_selection` | Save selection names for restoring in either panel |
| `cm_searchfor` | `files.find_dialog` | Find files dialog (Alt+F7) |
| `cm_selectall` | `panel.select_all` | Select all files (Ctrl+A) |
| `cm_selectcurrentextension` | `select_extension` | Select files with same extension |
| `cm_shellexecute` | `file.shell_execute` | Open the item under the cursor with macOS; launch `.app` bundles instead of entering them |
| `cm_showcmdlinehistory` | `cmdline_history` | Show command line history |
| `cm_shrinkselection` | `panel.deselect_by_mask` | Deselect by mask |
| `cm_splitfile` | `split_file` | Split file into parts |
| `cm_spreadselection` | `panel.select_by_mask` | Select by mask |
| `cm_srcbrief` | `view_brief` | Brief view |
| `cm_srcbydatetime` | `sort_date` | Sort by date |
| `cm_srcbyext` | `sort_ext` | Sort by extension |
| `cm_srcbyname` | `sort_name` | Sort by name |
| `cm_srcbysize` | `sort_size` | Sort by size |
| `cm_srcfull` | `view_full` | Full view |
| `cm_switchtonexttab` | `tabs.next` | Switch to next tab (Ctrl+Tab) |
| `cm_switchtoprevioustab` | `tab_previous` | Switch to previous tab (Ctrl+Shift+Tab) |
| `cm_syncdirs` | `sync.open_dialog` | Synchronize directories dialog (Alt+Shift+F2) |
| `cm_toggleterminalandlist` | `panel.toggle_terminal` | Switch between the active panel's file list and embedded terminal (Commands > File list or terminal) |
| `cm_transferleft` | `transfer_left` | Transfer to left panel |
| `cm_transferright` | `transfer_right` | Transfer to right panel |
| `cm_unpackfiles` | `archive.extract` | Unpack archive |
| `cm_unpackfileshere` | `archive.extract_here` | Open Unpack with the active folder as the destination |
| `cm_unselectcurrentextension` | `deselect_extension` | Deselect files with same extension |
| `cm_verifychecksums` | `checksum_verify` | Verify checksums |
| `cm_visbuttonbar` | `toggle_bar.button_bar` | Toggle button bar visibility |
| `cm_visbuttonbar2` | `toggle_bar.vertical_button_bar` | Toggle vertical button bar visibility |

## Notes

1. **Case-insensitive**: Total Commander compares command names without regard to case. eCommander does the same.
2. **Unknown commands**: A command name not listed here is not an error at import time. The import keeps it with a note, and running it will answer `user_command_unknown_row`.
3. **No default key**: Some commands (like `cm_visbuttonbar` and `cm_visbuttonbar2`) have no default key in Total Commander either. They are accessible through the palette or the View menu.
4. **Mapping source**: The mapping is defined in `crates/rc-engine/src/user_commands/tc_names.rs` (`TC_NAMES` constant).

## Usage Examples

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

### From command line
Type `cm_copy` and press Enter to run the copy dialog.
