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
| `cm_feedtolist` | `files.feed_to_list` | Feed results from the open Search window to its source panel, like Feed to listbox; no default shortcut |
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
