# eCommander

A two-panel file manager for **macOS on Apple Silicon**, built with Rust and Iced.

<a href="https://buymeacoffee.com/ebolax" target="_blank">
  <img src="https://cdn.buymeacoffee.com/buttons/v2/default-yellow.png"
       alt="Buy Me A Coffee"
       height="45">
</a>
<p></p>

[![eCommander screenshot](screenshot1.png)](screenshot1.png)

[![eCommander screenshot](screenshot.png)](screenshot.png)

**Developed and maintained by [ebolax](https://github.com/ebolax).**

eCommander is an independently maintained fork of
[rCommander](https://github.com/degoya/rCommander), originally developed by
Alexander Herling / DEGOYA.digital. It builds on rCommander's foundation with substantial
changes to the interface, platform integrations, features and development direction, focusing
on macOS for Apple Silicon.

[Source code](https://github.com/ebolax/eCommander) ·
[Releases](https://github.com/ebolax/eCommander/releases) ·
[Issues](https://github.com/ebolax/eCommander/issues)

## Install with Homebrew

eCommander is available through Homebrew for macOS on Apple Silicon.

**Optional:** To [trust only the eCommander cask](https://docs.brew.sh/Tap-Trust)
before installing it, run this command. You can skip this step because the install
command below already grants the same trust.

```bash
brew tap ebolax/tap
brew trust ebolax/tap
brew install --cask ecommander
```

To install eCommander:

```bash
brew install --cask ebolax/tap/ecommander
```

To upgrade to the latest available release:

```bash
brew upgrade --cask ebolax/tap/ecommander
```

To uninstall:

```bash
brew uninstall --cask ebolax/tap/ecommander
```

**Requirements:** macOS 11.0 or later, Apple Silicon (M1 or newer).

## Features

- **Two-panel navigation:** tabs, folder trees, thumbnails, Git status, custom column sets
  and automatic folder refresh.
- **Local and remote files:** local storage, mounted network shares and SFTP, FTP and FTPS
  connections, with an SSH connection manager and encrypted credential storage.
- **File operations:** queued copying, moving and deletion, transfer masks, conflict handling
  and copy verification.
- **Archives:** browse, pack and extract supported archives, including ZIP, 7z, TAR and
  compressed TAR formats; direct gzip output; RAR reading and extraction. Creating or updating
  RAR archives requires a separate RAR executable configured in Settings.
- **File tools:** search by name and content, duplicate detection, directory synchronization,
  built-in content comparison, checksums, multi-rename and an optional image viewer.
- **[Command Palette](#command-palette)** lets you find and run actions by name or
  shortcut with **Cmd+Shift+P**.
- **Terminal workflow:** embedded local and SSH terminals, a command line, and configurable
  external terminal, viewer and editor applications.
- **Customization:** editable shortcuts, user commands, button bars, themes and workspaces.
- **[Interface language](#interface-language)** supports English (default), German,
  Spanish, French and Turkish.
- **Light and Dark themes:** built-in color palettes, automatic switching with macOS appearance
  and custom themes for the interface, file panels and embedded terminals.
- **macOS integration:** native menus, file icons, file clipboard support and drag and drop.

## Themes and appearance

eCommander supports **Light**, **Dark** and **System** appearance modes. System follows
the Mac's appearance as it changes. Choose the mode in **Settings > Appearance > Window**,
and select a separate color theme for each mode in **Settings > Appearance > Themes**.
Choose **Configuration > Themes** to open that tab directly.

The built-in collection includes **Fluent, Mac, Classic, High contrast, Solarized, Nord,
Gruvbox, Dracula, Catppuccin, Tokyo Night, Everforest, Rose Pine, Kanagawa and Ayu**,
each with Light and Dark variants. Themes provide coordinated colors for the interface,
file panels and embedded local and SSH terminals.

You can create your own themes or duplicate a built-in theme and edit its colors with
live preview, hexadecimal values and the native macOS color wheel.

### Try the ebolax dark theme

The repository includes [`ebolax_dark.ectheme`](ebolax_dark.ectheme), a sample
dark theme. Importing it adds **ebolax** to the theme list. To use it, follow
these steps.

1. Download the sample file or locate it in the root of your local checkout.
2. Open **Configuration > Themes**, click **Import…** and select `ebolax_dark.ectheme`.
3. Select **ebolax** under **Theme of the dark mode** and click **Apply**.
4. To see it immediately, choose **Dark** in **Settings > Appearance > Window**
   and click **Apply**. If you prefer **System**, the theme appears when macOS
   switches to dark mode.

If an active [workspace](#workspace-themes) has its own dark theme, set
**Theme (dark)** to **Use application theme** in **Workspaces > Manage** and
click **Apply**.

### Share a theme

To export a built-in or custom theme, select it in **Configuration > Themes**,
click **Export…** and choose a name and folder in the macOS Save dialog.
Use **Import…** to open the resulting `.ectheme` file on another Mac.
To import an older `.rctheme` file, rename its extension to `.ectheme` first.

### Workspace themes

Open **Workspaces > Manage**, select a workspace and choose **Theme (light)** and
**Theme (dark)** independently. Choose **Apply** to see your changes.

- **Use application theme** follows the theme selected for that mode in
  **Settings > Appearance > Themes**. If you change it there, the workspace
  follows automatically.
- **A named theme** such as **Mac** stays in effect for that mode whenever the
  workspace is active, even if you change the application's theme.

For example, set **Theme (light)** to **Use application theme** and **Theme (dark)**
to **Mac**. In **System** mode, the workspace uses your application's light theme
when macOS is light and switches to **Mac Dark** when macOS turns dark.

## macOS integrations

eCommander combines its two-panel workflow with native macOS menus and system services.

### Native context menus

Right-clicking eligible local files or folders opens an AppKit context menu containing
eCommander's file actions alongside macOS actions:

| Action | Behavior |
|---|---|
| **Open with Default Application** | Open the current entry with the macOS default application, bypassing internal associations and the image viewer. |
| **Open With** | Choose an application from the handlers discovered through macOS Launch Services. |
| **Show in Finder** | Reveal the selected files or folders in Finder. |
| **Make Alias** | Create a Finder alias beside each selected local file or folder. Existing names are preserved by adding a number, as in `Report.pdf alias 2`. |
| **Get Info** | Request Finder's information window for the selected items. |
| **Quick Look** | Request the system Quick Look preview for the selected items. Preview support depends on macOS and the file type. |
| **Share** | Use the macOS sharing menu or picker for the selected items. Available destinations depend on the system and selected files. |
| **Services** | Use applicable macOS file services. Available services depend on installed applications and system configuration. |

The menu supplements eCommander's commands rather than replacing them. Native file actions
operate on validated local paths and support selections of up to **500 entries**. With no
entry selected, applicable folder actions can use the current local folder. Remote and
archive panels, oversized selections, and failures to open a native menu use eCommander's
drawn context menu instead.

**eCommander properties** (`cm_properties`, Option+Enter) counts folder sizes automatically
when the window opens. To count manually, turn off **Automatically count folder sizes when
eCommander Properties opens** in **Settings → Folders**, then use **Count sizes** in the
properties window. Closing the window stops the count.

Right-click a file, folder, or selection in a local or remote file list and choose
**Delete permanently** to review the confirmation before bypassing the Trash. Inside
archives, **Delete** already opens the archive deletion prompt.

These integrations also have internal commands: `cm_openwith`, `cm_revealinfinder`,
`cm_finderinfo`, `cm_makealias`, `cm_quicklook`, `cm_share` and `cm_services`. They can be used through the
internal-command workflow or assigned shortcuts, subject to the same local-file restrictions.

### Other native features

- **macOS menu bar:** commands show their first assigned shortcut in parentheses,
  for example **Copy… (F5)**. Changing a shortcut updates the menu label.
- Choose **Window → Fill** to expand the active window to the available desktop area
  while staying out of full-screen mode. macOS provides this command.
- **System file icons:** local entries can use macOS icons for the actual files, folders and
  application bundles. Remote and archive entries use file-type icons; Generic and Off icon
  modes are also available.
- **Finder clipboard and drag and drop:** file Copy/Cut/Paste uses the macOS pasteboard, and
  native file dragging supports exchanging files with other applications. Services receive
  their own pasteboards without replacing the general clipboard. See **Working behavior**
  for duplication, same-folder drops and cut tracking.
- **Application selection:** dedicated native `.app` pickers are available for the configured
  external viewer, editor and terminal. These are separate from the general file/folder
  Browse dialogs described under **Current limitations**.
- **Native color wheel:** theme color swatches open a macOS color panel, with OK and Cancel,
  alongside the existing hexadecimal color editing.
- **Application launching:** the default-application workflow uses macOS Launch Services.
  **Open App** / `cm_shellexecute` launches a local `.app` bundle instead of navigating into
  its directory. Normal file-panel navigation retains its own behavior.
- **Embedded terminal:** each folder tab remembers its file list or terminal view and
  its own shell sessions. New tabs start with the file list. **Next tab** and **Previous tab**
  also work when the terminal has focus. Their default shortcuts are **Ctrl+Tab** and
  **Ctrl+Shift+Tab**, respectively. Changes in **Settings > Shortcuts** take effect
  in open sessions immediately. Switching tabs leaves running shells in their current
  directories. Returning to files follows only that tab's shell when folder
  synchronization is enabled.
- **Commands > Swap panels** exchanges the active folders, their file or terminal views
  and all their shell sessions. Other tabs stay in place. **Swap panels with tabs**
  exchanges both tab bars, including their running sessions. Use the menu when the
  terminal has focus so the shell can keep its own shortcuts, including **Ctrl+U**.
- **External terminal:** `cm_externalterminal` opens the active local folder in the configured
  terminal application, defaulting to Terminal.app. The selected application must support
  opening folders.
- **Administrator authorization:** Program entries can request the macOS authorization dialog
  through **Run with administrator privileges**. Password entry is handled by macOS.

Native integrations require a usable macOS application session. The **Current limitations**
section describes the limits of automated verification for Quick Look, icons and native UI
behavior.

## Command Palette

Press **Cmd+Shift+P** or choose **Help > Command palette** to find and run an action,
including commands without an assigned shortcut. The internal command is
`cm_commandpalette`.

1. Type part of a command name or shortcut. Matching ignores case and checks every
   word you type. For example, `rename multi` finds **Multi-rename tool**.
2. Use **Up** and **Down** to select a result, or **Page Up** and **Page Down** to
   move through longer lists.
3. Press **Enter** to run the selected action or **Esc** to close the palette.

Type `cm_` to browse all internal commands, or type a name such as `cm_swappanels`
and press **Enter** to run it directly. This works even if the command has no shortcut
or its original shortcut now runs another action.

The palette also lists themes, saved workspaces, column sets, user commands and
Start menu entries. For example, activate a panel, type `column set` and choose a
saved layout to apply it to that panel.

## Internal commands

eCommander exposes built-in actions through named **internal commands**. Names such as
`cm_copy`, `cm_packfiles` and `cm_togglecommandlineandlist` identify application actions;
they are not shell commands or external executables. The catalogue combines familiar
Total Commander aliases with eCommander additions. Names are case-insensitive.

Each `cm_*` name maps to a command or UI action. Actions use the current panel, selection and
UI context where applicable. For example, `cm_copy` opens the Copy dialog, while
`cm_togglecommandlineandlist` switches focus between the command line and the active file
list while preserving the command text.

### Using internal commands

- Type `cm_` in the [Command Palette](#command-palette) or choose
  **Commands > Execute internal command**.
- In User Commands, Start menu entries, button bars or file associations, select
  **Kind: Internal** and enter a command name in the **Command** field. The shared
  **Add internal command** picker can insert names for you.
- Assign a shortcut in **Settings > Shortcuts** using
  **Add key for an internal command…**, then record a key and apply the change.
- Save a reusable user command under an `em_*` name, then reference it from other command
  definitions or assign it a shortcut.

An Internal action can contain up to 16 comma-separated commands. For example, a user
command named `em_CopySelectedNames` can use this **Command** value:

```text
cm_selectall,cm_copynamestoclip
```

This selects all entries in the active panel and copies their names to the clipboard.
**Parameters** and their placeholders belong to **Kind: Program**; Internal actions take
all command names from the Command field. Sequences dispatch actions in order, but do not
wait for an opened dialog to be confirmed or for a queued file operation to finish.

User Commands are stored in `user_commands.json`, Start menu entries in
`start_menu_items.json`, button bars in `button_bars.json`, and shortcut overrides in
`ecommander.json`. Manage them through the application. `usercmd.ini` and `wincmd.ini`
are Total Commander formats, not eCommander's active configuration files.

### Internal command list

The following list contains all 175 aliases currently defined in
[`tc_names.rs`](crates/rc-engine/src/user_commands/tc_names.rs). Shortcuts are factory
defaults from [`default.json`](crates/rc-engine/keymap/default.json); user overrides may
change them. **None** means no default shortcut. **Cmd**, **Ctrl** and **Option** refer
to the macOS Command, Control and Option keys. Availability depends on the current panel,
selection and open dialogs. See [COMMANDS.md](COMMANDS.md) for action identifiers, contexts
and additional behavior details.

| Internal command | Default shortcuts | Description |
|---|---|---|
| `cm_addfilenametocmdline` | `Ctrl+Enter` | Insert the selected file's name into the command line |
| `cm_addfoldertohotlist` | None | Add current folder to directory hotlist |
| `cm_addpathandfilenametocmdline` | `Ctrl+Shift+Enter` | Insert the selected file's full path into the command line |
| `cm_addpathtocmdline` | `Ctrl+P` | Insert the current folder path into the command line |
| `cm_applylastfilter` | `Ctrl+Shift+S` | Quick filter: the last filter again |
| `cm_calculatespace` | `Ctrl+L` | Calculate and show the size of selected directories |
| `cm_centerdivider` | None | Divider to 50 % |
| `cm_changepath` | None | Change current folder path |
| `cm_clearall` | `Escape`, `Ctrl+NumSubtract` | Deselect all files in the active panel |
| `cm_closealltabs` | None | Close all tabs |
| `cm_closecurrenttab` | `Cmd+W` | Close the current tab |
| `cm_combinefiles` | `Ctrl+Shift+F12` | Combine split files into one |
| `cm_commandpalette` | `Cmd+Shift+P` | Command palette |
| `cm_comparedirs` | `Shift+F2` | Compare two directories and select differences |
| `cm_comparefilesbycontent` | `Ctrl+Shift+F3` | Compare two files by content |
| `cm_configurebuttonbars` | None | Button bars |
| `cm_configurehotlist` | None | Configure directory hotlist |
| `cm_contextmenu` | `Shift+F10`, `ContextMenu` | Show the context menu for the selected item |
| `cm_copy` | `F5` | Copy files |
| `cm_copyfullnamestoclip` | `Ctrl+Shift+C` | Copy full paths of selected files to clipboard |
| `cm_copynamestoclip` | None | Copy names to the clipboard |
| `cm_copysamepanel` | `Shift+F5` | Copy files to the same panel |
| `cm_copytabtootherpanel` | None | Copy the tab to the other panel |
| `cm_copytoclipboard` | `Cmd+C` | Copy selected files to clipboard |
| `cm_countdircontent` | `Option+Shift+Enter` | Count files and sizes in directories |
| `cm_createchecksums` | `Ctrl+Shift+F9` | Create checksum files (SFV, MD5, SHA256) |
| `cm_createlink` | `Ctrl+Shift+F5` | Create a link or shortcut |
| `cm_cursordown` | `ArrowDown` | Cursor down |
| `cm_cursorfirst` | `Home` | Cursor to the first entry |
| `cm_cursorlast` | `End` | Cursor to the last entry |
| `cm_cursorleft` | `ArrowLeft` | Cursor to the previous column (brief view) |
| `cm_cursorpagedown` | `PageDown` | Cursor a page down |
| `cm_cursorpageup` | `PageUp` | Cursor a page up |
| `cm_cursorright` | `ArrowRight` | Cursor to the next column (brief view) |
| `cm_cursorup` | `ArrowUp` | Cursor up |
| `cm_cuttoclipboard` | `Cmd+X` | Cut selected files to clipboard |
| `cm_cycleseparatetree` | `Ctrl+Shift+F8` | Separate tree: off, one, two |
| `cm_deactivateworkspace` | None | Deactivate Workspace |
| `cm_delete` | `F8`, `Delete` | Delete files |
| `cm_deletepermanently` | `Shift+F8`, `Shift+Delete` | Delete permanently |
| `cm_dirbranch` | `Ctrl+B` | Show branch view (tree of subdirectories) |
| `cm_dirbranchsel` | `Ctrl+Shift+B` | Branch view with selection |
| `cm_directoryhistory` | `Option+ArrowDown` | Show directory history |
| `cm_directoryhotlist` | `Ctrl+D` | Show directory hotlist |
| `cm_diskusage` | `Ctrl+Shift+L` | Disk usage |
| `cm_edit` | `F4` | Edit file |
| `cm_editnewfile` | `Shift+F4` | Create and edit new text file |
| `cm_executeinternalcommand` | None | Execute internal command… |
| `cm_exit` | `F10` | Exit the program |
| `cm_externalterminal` | None | Open the configured external terminal in the active local panel folder |
| `cm_feedtolist` | None | Feed results from the open Search window to its source panel, like Feed to listbox; no default shortcut |
| `cm_fileassociations` | None | Internal associations |
| `cm_filefilter` | `Ctrl+F12` | User-defined file filter |
| `cm_finderinfo` | None | Finder Get Info |
| `cm_focusbuttonbar` | `Option+Shift+F11` | Keyboard into the button bar |
| `cm_focusseparatetree` | `Shift+Tab` | Between the file list and its separate tree |
| `cm_focusverticalbuttonbar` | `Option+Shift+F12` | Keyboard into the vertical button bar |
| `cm_foldertreedialog` | `Option+F10` | Folder tree dialog |
| `cm_ftpconnect` | `Cmd+F` | Open connection manager |
| `cm_ftpdisconnect` | `Ctrl+Shift+F` | Disconnect current connection |
| `cm_ftpnew` | `Ctrl+N` | Quick connect dialog |
| `cm_gotonextdir` | `Option+ArrowRight` | Go to next directory in history |
| `cm_gotoparent` | `Backspace`, `Ctrl+PageUp` | Go to parent folder |
| `cm_gotopreviousdir` | `Option+ArrowLeft` | Go to previous directory in history |
| `cm_gotoroot` | `Ctrl+\` | Go to root folder |
| `cm_hostkeys` | None | Host keys |
| `cm_importsshconfig` | None | Import ssh_config… |
| `cm_invertselection` | `NumMultiply` | Invert selection |
| `cm_leftchangedrive` | `Option+F1` | Show drive menu for left panel |
| `cm_list` | `F3` | View file externally |
| `cm_locktab` | None | Lock or unlock the tab |
| `cm_lockvault` | None | Lock vault |
| `cm_makealias` | None | Create a Finder alias for each selected local item or the item under the cursor |
| `cm_maximizeterminal` | `Ctrl+[Quote]` | Terminal over the whole window width, and back |
| `cm_mkdir` | `F7` | Create directory |
| `cm_mountnetworkshare` | None | Map network drive… |
| `cm_multirenamefiles` | `Ctrl+M` | Open multi-rename dialog |
| `cm_open` | `Enter` | Open: show a folder, start a program, open a file, verify a checksum file |
| `cm_opendirinnewtab` | `Ctrl+ArrowUp` | Open folder under cursor in new tab |
| `cm_opendirinnewtabother` | `Ctrl+Shift+ArrowUp` | Open folder under cursor in new tab in other panel |
| `cm_openentry` | `Ctrl+PageDown` | Open the entry under the cursor, also an archive |
| `cm_openimageinternal` | None | Open the current image in the internal viewer, regardless of the viewer setting |
| `cm_opennewtab` | `Cmd+T` | Open new tab |
| `cm_openterminal` | `Ctrl+Shift+[Semicolon]`, `Ctrl+Shift+[Backquote]` | New terminal, with a shell choice |
| `cm_openterminalhere` | None | Terminal in the panel's folder |
| `cm_openwith` | None | Open With |
| `cm_operationqueue` | `Ctrl+Shift+Q` | Queue of the file operations |
| `cm_packanddelete` | `Option+Shift+F5` | Pack and delete the packed files |
| `cm_packfiles` | `Option+F5` | Pack files into archive |
| `cm_packfileshere` | None | Open Pack with the active folder as the destination |
| `cm_pastefromclipboard` | `Cmd+V` | Paste files from clipboard |
| `cm_pasteimagetoterminal` | `Ctrl+Option+V` | Paste the clipboard's image into the terminal as a file path (image clipboard reading is currently unavailable) |
| `cm_properties` | `Option+Enter` | Show file properties |
| `cm_quickfilter` | `Ctrl+S` | Quick filter |
| `cm_quicklook` | None | Quick Look |
| `cm_rclonesync` | None | Sync selected local files and folders to the opposite panel using configured rclone; selected folders mirror their targets, including deletions |
| `cm_remoteeditfiles` | None | Server files being edited |
| `cm_renameonly` | `Shift+F6` | Rename file |
| `cm_renametab` | None | Rename current tab |
| `cm_renmov` | `F6` | Move files |
| `cm_rereadsource` | `Ctrl+R`, `F2` | Refresh panel |
| `cm_restoreselection` | `NumDivide` | Restore saved selection |
| `cm_revealinfinder` | None | Reveal in Finder |
| `cm_rightchangedrive` | `Option+F2` | Show drive menu for right panel |
| `cm_saveselection` | None | Save selection names for restoring in either panel |
| `cm_saveworkspace` | None | Save current state as… |
| `cm_searchfor` | `Option+F7` | Find files dialog |
| `cm_selectall` | `Cmd+A`, `Ctrl+NumAdd` | Select all files |
| `cm_selectandcalculatesize` | `Space` | Select the entry under the cursor; count a folder's size |
| `cm_selectcurrentextension` | `Option+NumAdd` | Select files with same extension |
| `cm_selectdown` | `Shift+ArrowDown` | Select while moving down |
| `cm_selectfirst` | `Shift+Home` | Select to the first entry |
| `cm_selectlast` | `Shift+End` | Select to the last entry |
| `cm_selectpagedown` | `Shift+PageDown` | Select a page down |
| `cm_selectpageup` | `Shift+PageUp` | Select a page up |
| `cm_selectup` | `Shift+ArrowUp` | Select while moving up |
| `cm_services` | None | Services |
| `cm_settings` | None | Settings |
| `cm_settingscolumns` | None | Open Columns settings |
| `cm_settingsfolders` | None | Open Folders settings |
| `cm_settingskeyboard` | None | Open Keyboard settings |
| `cm_settingsprograms` | None | Open Programs settings |
| `cm_settingsretention` | None | Open Retention settings |
| `cm_settingsshortcuts` | None | Open Shortcuts settings |
| `cm_settingsterminal` | None | Open Terminal settings |
| `cm_settingsthemes` | None | Open Themes settings |
| `cm_settingstransfers` | None | Open Transfers settings |
| `cm_share` | None | Share selected files |
| `cm_shellexecute` | None | Open the item under the cursor with macOS; launch `.app` bundles instead of entering them |
| `cm_showallfiles` | `Ctrl+F10` | Show all files |
| `cm_showcmdlinehistory` | `Option+F8` | Show command line history |
| `cm_showtree` | `Ctrl+F8` | Folder tree in the panel |
| `cm_shrinkselection` | `NumSubtract` | Deselect by mask |
| `cm_splitfile` | `Ctrl+Shift+F11` | Split file into parts |
| `cm_spreadselection` | `NumAdd` | Select by mask |
| `cm_srcbrief` | `Ctrl+F1` | Brief view |
| `cm_srcbydatetime` | `Ctrl+F5` | Sort by date |
| `cm_srcbyext` | `Ctrl+F4` | Sort by extension |
| `cm_srcbyname` | `Ctrl+F3` | Sort by name |
| `cm_srcbysize` | `Ctrl+F6` | Sort by size |
| `cm_srcfull` | `Ctrl+F2` | Full view |
| `cm_startmenu` | None | Change Start menu |
| `cm_stopallforwards` | None | Stop all port forwards |
| `cm_swappanels` | `Ctrl+U` | Swap active folders and their terminal sessions |
| `cm_swappanelswithtabs` | `Ctrl+Shift+U` | Swap panels including their tabs |
| `cm_switchpanel` | `Tab` | Switch to the other panel |
| `cm_switchtonexttab` | `Ctrl+Tab` | Switch to next tab |
| `cm_switchtoprevioustab` | `Ctrl+Shift+Tab` | Switch to previous tab |
| `cm_syncdirs` | `Option+Shift+F2` | Synchronize directories dialog |
| `cm_tablist` | `Ctrl+Shift+A` | List of the tabs, or of the terminal's sessions |
| `cm_tabmenu` | None | Open current tab menu |
| `cm_thumbnails` | `Ctrl+Shift+F1` | Thumbnails view |
| `cm_toggleautomaticcolumns` | None | Switch the automatic column sets on or off |
| `cm_togglecommandline` | None | Show/hide the command line |
| `cm_togglecommandlineandlist` | None | Switch focus between the command line and active file list, preserving command text; requires a visible command line and a local file panel |
| `cm_toggledrivebar` | None | Show/hide the drive buttons |
| `cm_togglefolderwatch` | None | Switch the file watcher on or off |
| `cm_togglefunctionkeybar` | None | Show/hide the function-key bar |
| `cm_togglehiddenfiles` | None | Show or hide hidden files |
| `cm_toggleignorelist` | None | Switch the ignore list on or off |
| `cm_toggleselection` | `Insert` | Select the entry under the cursor and move down |
| `cm_togglestatusbar` | None | Show/hide the status bar |
| `cm_toggleterminalandlist` | `Ctrl+[Semicolon]`, `Ctrl+[Backquote]` | Switch between the active panel's file list and embedded terminal (Commands > File list or terminal) |
| `cm_transferleft` | `Cmd+ArrowLeft` | Transfer to left panel |
| `cm_transferright` | `Cmd+ArrowRight` | Transfer to right panel |
| `cm_unmountnetworkshare` | None | Disconnect network drive… |
| `cm_unpackfiles` | `Option+F6`, `Option+F9` | Unpack archive |
| `cm_unpackfileshere` | None | Open Unpack with the active folder as the destination |
| `cm_unselectcurrentextension` | `Option+NumSubtract` | Deselect files with same extension |
| `cm_usercommands` | None | User commands |
| `cm_verifychecksums` | `Ctrl+Shift+F10` | Verify checksums |
| `cm_viewmenu` | None | Open panel view menu |
| `cm_viewwithdefaultapp` | `Option+F3` | Open with Default App |
| `cm_visbuttonbar` | None | Toggle button bar visibility |
| `cm_visbuttonbar2` | None | Toggle vertical button bar visibility |
| `cm_workspaces` | `Ctrl+Shift+W` | Workspaces |

## Start menu: Program entries and parameters

In **Start > Change start menu**, add or edit an entry and select **Kind: Program**.
A Program entry launches an external executable with arguments. These fields control the
launch:

| Field | What to enter |
|---|---|
| **Title** | The label shown in the Start menu. |
| **Command** | The executable's path, such as `/usr/bin/open`, or a program name available on `PATH`. Put its arguments in Parameters. |
| **Parameters** | Arguments for the executable, optionally containing the placeholders below. |
| **Start folder** | The program's working directory. Leave empty to use the source panel's local folder. |
| **Run with administrator privileges** | Request macOS authorization to run the program as root. This does not open an interactive terminal. |

The **source panel** is the panel the entry runs for, normally the active panel. The
**target panel** is the opposite panel. Values are taken from the current folders, cursor
entries and selections when the program is launched. The same parameter expansion is
available for Program actions in User Commands, button bars and file associations; file
associations additionally have their own `%1` and `%2` substitutions.

### Folder, file and selection placeholders

| Parameter | Expansion |
|---|---|
| `%P` | Source folder with a trailing `/`. |
| `%N` | Source cursor entry's full name, including its extension, without the folder. |
| `%T` | Target folder with a trailing `/`. |
| `%M` | Target cursor entry's full name, including its extension, without the folder. |
| `%O` | Source cursor entry's name without its final extension. |
| `%E` | Source cursor entry's final extension, without the dot. Empty when there is no extension. |
| `%S` | Selected source entry names, each passed as a separate argument, in panel order. |
| `%R` | Selected target entry names, each passed as a separate argument, in panel order. |
| `%P%N` | Full path of the source cursor entry. |
| `%T%M` | Full path of the target cursor entry. |
| `%P%S` | Full paths of the selected source entries, each passed as a separate argument. |
| `%T%R` | Full paths of the selected target entries, each passed as a separate argument. |

Selection placeholders use the entry under that panel's cursor when nothing is selected.
Add `%Y` to disable this fallback. Cursor-name placeholders expand to empty text when no
entry is available. The name and extension placeholders always describe the cursor entry,
independently of the selection.

### Temporary list files

The following placeholders create a text file and pass **its path as one argument**. The
file contains source-panel selected entries, one per line and in panel order. Without a
selection, it contains the cursor entry; `%Y` disables that fallback.

| Parameter | File contents | Encoding on macOS |
|---|---|---|
| `%L` | Full entry paths. | UTF-8. |
| `%F` | Entry names without folders. | UTF-8. |
| `%UL` | Full entry paths. | UTF-8. |
| `%UF` | Entry names without folders. | UTF-8. |
| `%WL` | Full entry paths. | UTF-16 little-endian with a byte order mark (BOM). |
| `%WF` | Entry names without folders. | UTF-16 little-endian with a byte order mark (BOM). |

The legacy `%L` and `%F` variants also use UTF-8 on macOS. List files have LF line endings
and remain available after the launched process returns, allowing applications to forward
requests to an existing instance. They are cleaned up on eCommander exit, or on a later
startup after the creating process has ended. The receiving program must support reading
a file list; a list-file placeholder does not itself open every listed file.

### Modifiers and literal characters

| Syntax | Behavior |
|---|---|
| `?` at the beginning of Parameters | Ask the user to review or edit the arguments before expansion and launch. Leading whitespace before `?` is allowed. |
| `%Y` | Use explicitly selected entries only for selection placeholders and list files. It applies throughout the template and inserts no text. For example, `%Y%P%S` passes selected full paths without falling back to the cursor entry. |
| `%Q` | Accepted for Total Commander compatibility; it has no effect on macOS because expanded names already retain their argument boundaries. |
| `%%` | Insert a literal `%`. |

### Examples

For an entry that opens the current file in TextEdit, use:

| Field | Value |
|---|---|
| **Title** | `Open in TextEdit` |
| **Kind** | `Program` |
| **Command** | `/usr/bin/open` |
| **Parameters** | `-a TextEdit %P%N` |
| **Start folder** | Leave empty. |

With the same Command, these Parameters provide other useful actions:

| Parameters | Action |
|---|---|
| `%P%N` | Open the source cursor entry with its default macOS application. |
| `-a TextEdit %P%S` | Open the selected source entries in TextEdit, falling back to the cursor entry. |
| `%T` | Open the target folder in Finder. |
| `?-a TextEdit %P%N` | Let the user edit the arguments before opening the source cursor entry. |

For a tool that accepts a list-file option, a template such as `--file-list %UL` passes that
option followed by the generated UTF-8 list's path. Use the option supported by your chosen
tool; `--file-list` is an example, not an eCommander option.

### Expansion rules

- Panel-based placeholders require the relevant panel to show a **local folder**. Remote
  and archive locations are not converted to local files or downloaded by this expansion.
- Placeholders are **case-sensitive**. Lowercase variants such as `%p` and `%n`, unknown
  placeholders, and Start menu uses of `%1` or `%2` remain literal text.
- Arguments are split before placeholder values are inserted. Use single or double quotes
  to group literal arguments containing spaces. Expanded names and paths containing spaces
  or quotes remain within their arguments, so `%P%N` does not require additional quotes.
- Programs launch directly. The parameter parser does not evaluate pipes, redirection,
  wildcard globs or shell variables. Shell syntax requires explicitly launching a shell.
- These placeholders belong to **Kind: Program**. Use the Command field's comma-separated
  action names for **Kind: Internal**.

## Working behavior

Detailed tool guides: [RAR archives](#rar-archives), [rclone Sync](#rclone-sync),
[Multi-rename](#multi-rename-tool), [Synchronize folders](#synchronize-folders),
[Find files](#find-files) and [Compare directories](#compare-directories).

### Source, target and file operations

The active panel is normally the source of a file operation; the opposite panel supplies
the default destination for **Copy** and **Move**. Explicit selections take priority over
the entry under the cursor. When nothing is selected, operations that accept a cursor entry
use that entry instead; the synthetic `..` row is not a file to operate on.

If both panels show the same folder on the same backend, panel-to-panel Copy and Move show
a status message and stop. This is checked before opening the dialog and again before
submission. Identical path text on different servers or backends represents different
locations.

In **Copy** (F5) and **Copy here** (Shift+F5), **Speed limit (KB/s)** accepts
1 to 9,999,999 whole kilobytes per second (1 KB = 1,024 bytes). Enter digits only.
Leave it blank for unlimited speed. The limit applies to this copy only, including
queued copies and FTP uploads and downloads. Each new dialog starts blank.
During a copy, edit the limit in the progress window and press **Enter** or
**Apply**. Clear it and apply to remove the limit. The change covers the current
file and remaining files in this operation, including parallel queued transfers.

Each directly started operation has its own progress window. With **Dialogs in windows
of their own** turned off in **Settings > Appearance**, these appear as floating cards
inside the main window. Drag a card by its title bar to move it. Click a card to bring
it to the front. Its close button sends the operation to the background.

Click a file panel to continue browsing or use **F5** or **F6** to start another
operation. Each progress window controls only its own operation, including all files
selected for it. FTP/FTPS/SFTP transfers and rclone Sync use the same controls.
Overwrite and error questions remain modal.

In a transfer dialog, **OK** starts an independent operation without waiting behind queued
transfers. **Queue**, or the dialog's default **F2**
behavior, places it in the selected queue list. Closing or cancelling the input dialog
submits no operation. In **Queue** (Ctrl+Shift+Q), double-click a running copy
or right-click its row and choose **Open** to bring up that operation's progress
window. You can change its speed limit there without restarting the copy.

The **Only files of this type** field filters files separately from the destination rename
mask. For example, `*.json;*.txt` includes those file types, while
`*.* | node_modules/ vendor/ .git/` excludes those directory trees. During a filtered move,
nonmatching files and excluded directories remain at the source.

For copies to a local macOS filesystem, **Keep time stamps and permissions** controls the
source's modification time and permissions. With it enabled, the destination receives the
source's Modified time and permissions; with it disabled, Modified reflects the copy and
permissions follow normal file-creation rules. The source file is not modified.

Created timestamps follow normal filesystem copy/rename behavior. Existing destination
creation times are not explicitly transferred to replacements. Copies retain staged replacement
safety; local moves can rename over an existing file without a separate copy when supported.

Local copies and moves between disks always start from the beginning. **Pause** and
**Resume** still work during the same session. If you quit with local transfers running
or waiting, choose **Cancel** to keep working or **Quit** to exit. Interrupted local jobs
appear as **Canceled** in Queue at the next launch. A staged copy leaves the partial
file beside its destination as `.filename.local.ecpart`. Copying again starts at byte zero. When
the recorded identity matches, eCommander can replace its own interrupted stage.
If ownership cannot be confirmed, the existing file stays and a separate stage is used. If a final destination already exists, the usual overwrite
rules apply.

FTP and SFTP transfers retain their resume support, including legacy transfer parts.
They use `.filename.ecpart` so a local copy to the same name leaves the download part
alone. Active temporary files are hidden. Leftover parts remain available for recovery
or cleanup.

Some mounted filesystems, including FSKit exFAT volumes, do not support exclusive rename.
For fresh local copies to these volumes, eCommander checks the volume capability first and
writes once into an exclusively created destination. It never replaces a file that appears
meanwhile. Verify reads the finished output back; Pause and Cancel remain available, and
cancellation removes only this operation's output. The destination is visible while being
written and this path does not retain a resumable part file. Existing-target overwrites still
use staging. Unknown volumes retain staged publication, with a compatibility copy only if
exclusive rename actually returns Unsupported. At 100%, “Finishing…” indicates that flush,
verification or metadata work remains. Native copies flush each 8 MiB to bound pending disk
writes. Actual filesystem sync uses the longer, finite timeout; ordinary transfer silence still
uses the short request timeout.

Fresh local copies of at least 8 MiB can use copy-on-write cloning when both locations
are on the same APFS volume. The files remain independent when edited. Cloning can be
very fast because it initially shares data blocks; it does not measure physical disk-write
throughput. Unsupported filesystems, source files with custom extended attributes or flags,
verified copies, speed-limited transfers and resumed copies use the buffered stream.
Source metadata is not silently adopted by the fast path: destination creation time and the
**Keep timestamps and permissions** option retain the behavior described above. A successful
clone may complete its progress bar immediately.

In dialogs and tool windows, **Tab** and **Shift+Tab** move forwards and backwards through
the active window's input fields and enabled controls, wrapping at either end. This includes
the **Pause/Resume**, **Background** and **Cancel** buttons in Copying/Moving. Enter/Space
activates a focused button. Tab in the main file panels keeps its panel-switching behavior;
Ctrl+Tab and other modified shortcuts keep their existing actions.

By default, copying, moving or deleting a selection creates one queue job.
Enable **Settings > Transfers > One queue job per file or folder** to manage items
individually in Queue. If you previously saved this option, eCommander keeps your choice.
Either way, one progress window covers the entire selection. None of its jobs appear
in the background bar while that window is open.

**Background**, F2 and the close button hide the progress window and let the operation
continue without opening or raising Queue. Escape does the same by default.

Enable **Settings > Transfers > Cancel the copy with Escape** to have Escape ask
**Cancel this copy?** in the focused copy progress window or floating card.
Copying continues while you decide. Choose **Cancel copy** to cancel the entire
operation, including any remaining files. Choose **Keep copying** or press Escape
again to dismiss the question. Other operations are unaffected.

The bottom background bar shows a live progress bar and percentage even when collapsed.
For multiple unfinished jobs it combines their progress by bytes, or by file count when
there are no byte totals (such as moving items to Trash). `~` marks estimated progress
while some jobs are still being counted. Sending a job to the background expands the bar
to show one row per job with its progress and controls. Click **Show** on a row to reopen
that operation's progress window. Scroll to see jobs beyond the configured row limit.
Click the summary to collapse or expand the list.
The **Queue (F2)** button or F2 in the initial Copy/Move dialog opens the Queue window
after the operation is accepted into the queue.

When another operation in the same queue is writing the same destination file, Copy/Move
waits before checking whether that file exists or asking about an overwrite. Queue and the
progress window show **Waiting for destination**. The wait applies to the individual file:
if the third file of a multi-file operation is busy, its first two files finish, then that
operation waits before its third and later files. Other independent operations can continue,
including writes to different files in the same folder. Waiting does not require a prior
Background action or an otherwise occupied queue list.

After the writer releases the destination, the waiting operation rechecks it and applies the
normal overwrite/skip/rename choice. Pause and Cancel remain available; cancelling a waiter
leaves the current writer alone, and cancelling a writer lets the next waiter recheck its
destination after cleanup. Paused waiters yield to eligible later writers. The protection
covers participating jobs in eCommander's queue, not filesystem activity in other apps.

Use **Cmd+A** or **Ctrl+A** to select every row in the current Queue list.
Completed operations disappear automatically when there are no errors, including
copies where you chose **Skip** or **Skip All** at an overwrite prompt. Failed and
canceled operations remain listed. Select a **Partial** row to inspect errors and skipped items.
Once all queued work finishes successfully and the list is empty, the Queue window closes
automatically. Pending work in another list keeps it open. A manually opened empty Queue
window stays open. After answering an overwrite/error question for a background operation,
focus returns to Queue while it remains open.

Under **Settings > Folders**, the queue completion sound is on by default. It plays
once at 50% volume when the last job finishes, even if the Queue window is closed,
provided the queue was active for **more than 5 seconds**. Two consecutive 3-second
jobs trigger the sound. Two 3-second jobs that run entirely in parallel stay silent.
Time when all jobs are queued, paused or waiting for input does not count. Renames
and canceling the last job stay silent.

When dialogs use separate windows, overwrite and error questions are **modal**: answer or
cancel the question before interacting with the progress window, the main window or another
tool window. Background mouse and keyboard input is blocked. Tab/Shift+Tab navigates the
question. Arrow keys select the nearest enabled button in that screen direction, preferring
the same row or column and skipping text fields. If there is no button in that direction,
focus stays put. Tab/Shift+Tab keeps reading order and wraps. Enter/Space activates the focused button. Arrow keys in the
rename field continue to move its text cursor. The question's **Compare** action
opens a child comparison; close it to return to the question. The Copying/Moving progress
window is hidden while the question is open and returns when the foreground operation continues. Progress state is retained, and normal interaction
resumes once the question is answered.

### Administrator permission for local operations

When a local write, folder creation, move, deletion or metadata update fails because of
permissions, eCommander asks before retrying through a helper running as root. The
confirmation can cover all protected items in that operation; a new operation asks again.
macOS requests administrator authorization when the root helper first starts. Here,
**administrator** refers to the account authorizing the request; **root** is the system user
that runs the helper. The helper is reused until eCommander exits, so later approved
operations in that session do not need another password.

The interface and external editor continue running as your normal user. Newly created files
and folders belong to you. Protected Trash operations move items into your own Trash without
replacing existing items; a cross-volume failure remains an error, never a permanent delete.
macOS system protections and privacy restrictions still apply. Native authorization requires
an interactive macOS session.

### Selection and remembered selections

**Save Selection** stores one set of entry names in memory, shared by both panels and all
tabs. **Restore Selection** replaces the current selection with exact matching names in
the panel where it runs. The record contains no folder or backend identity, so the same
names can be restored in another folder.

Saving an empty selection clears the record. Restoring an empty record leaves the current
selection unchanged. Operations that use the panel's selection may update this same record
automatically. It is not persisted across application restarts.

The **Select/Unselect Group select folders too** setting is enabled by default and controls
whether matching folders participate in mask-based selection. Explicitly saved preferences
are respected.

### Escape and command-line focus

Escape follows the current UI context. Cancelling an open dialog or prompt, cancelling
pending work, and leaving quick search, filtering or command entry take priority over file
selection changes.

In an idle file panel, Escape defaults to **Deselect all** (`cm_clearall`), alongside
Ctrl+NumSubtract. Change or remove this binding in **Settings > Shortcuts**. Keys captured
by text fields or terminals do not trigger panel deselection.

Escape while entering a command clears the command-line draft and returns keyboard control
to the file list. To keep the draft while switching focus, use
`cm_togglecommandlineandlist` or assign it a shortcut. That action requires a visible
command line and a local file panel.

### Clipboard and drag and drop

| Action | Behavior |
|---|---|
| Copy and paste into the same local folder | Create a duplicate using the next available numbered name, such as `report (2).txt` or `folder (2)`. |
| Drop entries onto their existing folder | Skip entries already in that folder. A drop consisting only of those entries does nothing. |
| Cut and paste into the original folder | Leave those entries in place. |
| Cut in eCommander and paste elsewhere | Use process-local cut tracking to move the entries. After a successful paste, that cut intent is consumed. |
| Paste file paths supplied by Finder or another application | Copy the files; foreign clipboard contents do not inherit an earlier eCommander cut operation. |
| Paste an image with Cmd+V in the file list | Save it as `Clipboard.png` in the current folder, then `Clipboard (2).png`, and so on. File URLs take priority over image previews. |
| Paste plain text with Cmd+V in the file list | Save the text as UTF-8 in `Clipboard.txt`, then `Clipboard (2).txt`, and so on. Files and images take priority over text. |

Right-click an entry to **Copy** it or the current selection to the clipboard. For local files
and folders, **Cut** (Cmd+X) moves them when you paste into another folder. **Paste**
appears on entries and in empty list space when the clipboard contains files, an image, or plain text.
It targets the panel's current folder. **Copy to…** still opens the F5 dialog.

Clipboard duplication is a separate action from panel-to-panel Copy, so it can create a
sibling copy even when both panels show the same folder. Copying a directory this way also
copies its nested files and empty directories.

### Archive destinations and editing

| Action | Default destination |
|---|---|
| **Pack** / `cm_packfiles` | Opposite panel. |
| **Pack Here** / `cm_packfileshere` | Active panel. |
| **Unpack** / `cm_unpackfiles` | Opposite panel. |
| **Unpack Here** / `cm_unpackfileshere` | Active panel. |

These UI actions open dialogs before submitting their jobs. The destination includes its
backend identity, not just the path displayed in the field.

ZIP and 7z packing support optional passwords and numbered volumes. You can add or remove
entries in supported local ZIP, 7z, RAR and uncompressed TAR archives. Encrypted archives
and multipart sets remain read-only. Opening an archive entry in an external application
uses a read-only temporary copy.

Updates to the same archive run one at a time. If the archive changes while an
**F8** deletion is queued, reopen the archive and select the entries again.
When moving files into an archive, eCommander keeps any local source that changed
during packing. Updates preserve permissions, ownership, ACLs, Finder tags and
quarantine information.

#### Copy entries out of an archive

Open an unencrypted, single-volume archive in one panel. Select files or folders
inside it and press **F5** to copy them to the opposite panel. Choose **OK** to
start immediately or **Queue** (F2) to queue the copy. The archive stays unchanged.
Moving entries out with **F6** is unavailable. If the destination would overwrite
the archive itself, choose a different name or folder.

For multipart archives or archives containing any encrypted entries, use **Unpack**
instead. This restriction applies even when the selected file is unencrypted.

### RAR archives

#### Browse and extract

RAR reading and extraction are built in; they do not require the external `rar` program.
Both RAR4 and RAR5 archives are supported. Open an archive with **Ctrl+PageDown** (or
**Enter** when archive opening is enabled in Settings) to browse its
contents, then select the entries to extract, or select the archive itself to unpack it.
Use **Unpack** (**Option+F6** or **Option+F9**, `cm_unpackfiles`) for the opposite panel,
or **Unpack Here** (`cm_unpackfileshere`) for the active panel. Check the destination in
the extraction dialog before starting. Encrypted archives request their password when needed.

Multipart reading supports numbered RAR volumes and legacy `.rar`/`.r00` sets. Keep all
parts together in one folder; opening a part resolves the set. Missing parts prevent the
affected contents from being read. Browsing an archive does not change its contents.

#### Create a RAR archive

1. Install a macOS `rar` executable separately. In **Settings > Programs**, set the
   **RAR command path** to its full executable path and save with **Apply** or **OK**.
   Enter the executable path alone, without command-line arguments. This setting is needed
   for both creation and updates. Reading and extraction work without it.
2. Select the source files and folders. Open **Pack** (**Option+F5**, `cm_packfiles`)
   or **Pack Here** (`cm_packfileshere`), check the output path and choose **RAR** as the
   format. RAR output must be in a local folder, including a locally mounted volume.
3. Choose a compression level from **0** (store without compression) to **5**, and review
   the options below. Enter and confirm a password if encryption is wanted; leave it empty
   for an unencrypted archive.
4. Start packing and monitor it in the operations queue. Pause, resume and cancellation
   are available through the normal operation controls.

| Option | Effect |
|---|---|
| Include subfolders | Include files inside selected folders. |
| Keep folder paths | Preserve relative folder paths instead of flattening names. |
| Each entry into an archive of its own | Create separate archives for the selected sources. |
| Solid | Compress files together, which can improve compression but makes individual-file access more expensive. |
| Store links | Store symbolic links rather than following their contents. |
| Delete sources | Remove sources after successful packing; leave this off to keep the originals. |
| Part size (MiB, optional) | Split output into numbered RAR volumes; leave empty for one archive. Keep the resulting parts together. |

Password-protected RAR creation encrypts both contents and archive headers, including file
names. Passwords are not saved as settings.

#### Add or remove RAR entries

Open a local RAR archive in one panel and navigate to the desired folder. Select files
or folders in the other panel and press **F5** to add them. **F6** moves them after a
successful update. Inside the archive, select entries and press **F8** or **Delete**
to remove them permanently. Removing the last entry leaves an empty RAR5 archive.

eCommander edits a private copy using the configured RAR executable. It checks the
result against the requested changes before replacing the original. Allow space for
temporary copies and the files being added. Encrypted, locked and multipart archives
stay read-only. Updates are also refused if names cannot be addressed unambiguously.

### Viewing, editing and remote write-back

Enable **Settings > Folders > Open images in the internal viewer** to open JPEG, PNG,
GIF, WebP, BMP and ICO files with **Open**, **Enter** or a double-click. This setting
is off by default. When enabled, the viewer takes precedence over internal file
associations. To bypass it for one file, right-click the file and choose **Open with
Default Application**. To use the viewer with the setting off, run
`cm_openimageinternal` from **Commands > Execute internal command**.

The viewer centers smaller images at their original size and scales larger images down
to fit without changing their proportions. Click **Prev image** or **Next image** to browse
the folder. **Page Up** and **Up** go back, while **Page Down** and **Down** go forward.
Zoom resets on each change.

Use **+** and **-** or the scroll wheel to zoom, drag to pan, and press **0** or click
**Fit** to reset. The percentage is relative to the initial size. Press **Esc** or click
**Close** to return. Animated images show a single frame. The viewer accepts files up
to 256 MiB and may reduce the resolution of large images for display.

With the default shortcuts, **F3** uses the configured external viewer or the macOS default
application, **Option+F3** bypasses the configured viewer, and **F4** uses the configured
editor. Programs can be changed in Settings.

Opening a remote file through the viewer/editor workflow downloads a local working copy.
Changes to a watched copy can be uploaded back to its original server. The default
**remote edit upload** behavior asks before uploading; the automatic option uploads detected
changes without that prompt. Server-change checking is enabled by default and can prompt
when the remote file has changed since it was fetched.

The **Server files being edited** window manages these sessions. Modified working copies
are retained with session information when eCommander quits and can be recovered at the
next start. Archive temporary copies do not use this remote write-back workflow.

### rclone Sync

#### Set up and run

1. Install `rclone` separately and open **Settings > Programs**. Set **rclone executable
   path** to the full path of the executable, for example `/opt/homebrew/bin/rclone`.
   Supply the program path alone, without shell arguments.
2. Under **rclone exclusions**, enter one native rclone exclusion pattern per row. For
   example, use `node_modules/**`, `.git/**` and `*.tmp` on separate rows. Leave the field
   empty to apply no exclusions. These are rclone patterns, not eCommander's `|`-separated
   file masks. Spaces inside a row belong to that pattern.
3. Optionally enable **Clean macOS metadata after sync**, then save with **Apply** or
   **OK**. It is unchecked by default. These settings apply to newly started operations
   without restarting the application.
4. Show the source folder in the active panel and the destination folder in the opposite
   panel. Select the source files/folders, or place the cursor on one entry.
5. Choose **Commands > RClone sync**. Review the source and destination paths, selected
   entries and exclusions. Both lists scroll independently.
6. Edit **rclone exclusions** for this sync if needed. Add or remove patterns, one
   per line. **Enter** starts a new line in the editor. **Clear** removes all
   exclusions. **Reset to defaults** restores the global list loaded when the
   dialog opened.
7. Choose **OK** to start immediately, **Queue** (F2) to submit to the selected
   queue list, or **Cancel** (Escape) to discard the edits. A running queue can
   start the job as soon as its lane is free.

**OK** and **Queue** use the exclusions shown at confirmation. A queued job keeps
that list even if you later change **Settings > Programs**. Edits in this dialog
leave global settings unchanged. Each new sync starts with the current global list.

Removing an exclusion can allow rclone to delete previously protected files that
exist only in a mirrored destination folder. Review the patterns before confirming.

For example, with `/Source` active and `/Backup` opposite:

| Selected source | Target and behavior |
|---|---|
| `/Source/Photos/` | Sync into `/Backup/Photos/`, including removal of extra non-excluded destination contents. |
| `/Source/notes.txt` | Copy to `/Backup/notes.txt`; do not sync the whole `/Backup` folder. |
| An unselected `/Source/Music/` | No operation on `/Backup/Music/`. |

Folder synchronization can permanently delete destination-only files. The confirmation
shows the selected top-level entries before filtering. rclone compares folder contents
and determines individual copies and deletions when the job runs.

#### Scope, filters and cleanup

Run **Commands > RClone sync** (immediately after **Synchronize directories…**), use
**Commands > Execute internal command > cm_rclonesync**, assign that command a shortcut,
use it in a User Command/button bar, or choose **rclone Sync** in the Command Palette.
Configure the executable and exclusions in **Settings > Programs** first. An empty, missing,
non-executable or non-rclone program path shows a warning without starting a transfer.

The active panel supplies selected entries (or the cursor entry when nothing is selected);
the opposite panel supplies the destination folder. Both must be ordinary local folders,
including mounted external disks and network shares. Flat search/branch entries outside the
current folder, remote backends and archive backends are not supported by this workflow.

Each admitted selected folder uses `rclone sync` into its same-named destination: extra
non-excluded files there can be permanently deleted. Selected files use `rclone copyto`.
Unselected sibling folders are untouched. Each job uses its confirmed exclusions. Folder patterns are
relative to each selected folder.
Top-level selections are filtered with rclone too, so excluded individual files are skipped.
There are no fixed `.git`, `node_modules`, `vendor` or AppleDouble transfer exclusions.

The operation uses a two-second modification-time tolerance and creates admitted empty
folders. Enable **Clean macOS metadata after sync** below **rclone exclusions** in
**Settings > Programs** to run `dot_clean` within selected folders after successful transfers,
without recursively entering excluded directories. This checkbox is off by default. When off,
the cleanup phase is skipped; empty folders are still created. Cleanup also requires that
system tool to be available. rclone's own metadata behavior applies, including timestamps.

#### Progress and interruption

A Copy-style progress window keeps the selected entry's name visible separately from the
active child file. It shows completed/total file copies for that entry, selected-entry position,
discovered transfer bytes, checks, deletions, errors, speed and elapsed time. Copy totals update
as rclone scans, and counters reset for each selected entry. Pause/Resume, Background and Cancel use the
normal operation controls. The first rclone failure stops the remaining selections; details
stay in the operation queue. Cancellation stops further work without undoing completed
copies or deletions. Panels refresh when the operation ends. Jobs are not resumed after
restarting eCommander.

Long entry and file paths are shortened in the middle to fit their lines. Hover over either
line to see the full value in its tooltip.

### Multi-rename tool

Use **Ctrl+M** or `cm_multirenamefiles` to rename the active panel's selected files and
folders in one operation. If nothing is selected, the entry under the cursor is used.
The opposite panel is not the destination for this tool.

1. Select the entries, open **Multi-rename**, and inspect the **Old name** list. Its row
   order determines counter order; use **Up/Down** to adjust it before applying a rule.
2. Enter a **Rename mask** for the name and an **Extension** mask separately. The defaults
   `[N]` and `[E]` preserve both. The extension mask contains no leading dot; an empty
   extension mask removes the extension.
3. Adjust the counter, search/replace and case options as needed. The **New name** and
   **Conflict** columns preview the result before anything is renamed.
4. Resolve all reported conflicts, then choose **Start**. Invalid names and collisions
   block the operation. Use **Undo** to reverse the latest multi-rename run; it checks
   the current files and can refuse if later changes make reversal unsafe.

Masks combine literal text with case-sensitive placeholders:

| Placeholder | Meaning / example |
|---|---|
| `[N]`, `[E]`, `[A]` | Original name without extension, extension, or complete filename. |
| `[N2-5]`, `[N2-]` | Characters 2–5, or character 2 through the end of the original name; positions start at 1. |
| `[C]` | Counter using **Start at**, **Step by** and **Digits**. |
| `[C10+5:3]` | Independent counter starting at 10, stepping by 5, padded to three digits. |
| `[P]`, `[G]` | Parent or grandparent folder name. |
| `[YMD]`, `[hms]` | Modification date or time; `[Y]`, `[M]`, `[D]`, `[h]`, `[m]`, `[s]` can also be separated by literal punctuation. |
| `[U]`, `[L]`, `[n]` | Uppercase, lowercase, or original rendering for subsequent mask text. |
| `[[]`, `[]]` | Literal opening or closing square bracket. |

For example, select `lake.jpg` and `hill.jpg`, set the name mask to `Trip_[C]_[N]`,
keep extension `[E]`, and set the counter to start **1**, step **1**, digits **3**.
In that row order, the preview becomes `Trip_001_lake.jpg` and `Trip_002_hill.jpg`.
The placeholder buttons and **More placeholders** offer additional supported tokens,
including clipboard text and alternate date/time sources. Unsupported tokens are errors.

**Search for / Replace with** can replace parts of the generated names. Normal search
supports `*` and `?` wildcards and multiple terms separated by `|`; **RegEx** switches to
regular expressions. **Case**, **1x**, **[E]** and **Subst.** control case sensitivity,
first-match-only replacement, including the extension, and replacing the whole name on a
match. The separate **Upper/lower case** choice changes the resulting capitalization.
Always check the preview when combining these options.

Save frequently used rules as named **Presets**, recall **Last used**, or return to
**Default**. For individually supplied names, use the clipboard/name-list tools, with one
new name per row in the same order and exactly as many names as entries. The name-list
editor workflow lets you edit that list with the configured external editor and load it
back for preview. An optional **Write a log** records renames at the full file path entered
in the dialog.

### Synchronize folders

The built-in **Commands > Synchronize directories…** dialog (**Option+Shift+F2**,
`cm_syncdirs`) compares the two panel folders, lets you review a plan, then submits its
chosen actions to the operations queue. It does not require rclone. The roots are the
left and right panel folders, regardless of which panel is active or which entries are
selected; position both panels before opening the dialog.

1. Choose a mode, recursion and comparison options, and optionally enter **Files** masks.
2. Choose **Compare**. This phase only reads the folders; **Stop** interrupts the scan.
3. Review the differences and proposed row actions. Click a row's action or use **Space**
   to cycle through the actions valid for that row, including no action, copying either
   way and deletion on either side.
4. Choose **Synchronize** and review the confirmation counts, deletion choice and
   overwrite behavior before starting the queued operations.

| Mode | Proposed behavior |
|---|---|
| Both ways | Copy missing or newer files in either direction. This is the default. |
| Left to right | Copy left-only or newer-left files to the right. |
| Right to left | Copy right-only or newer-right files to the left. |
| Make right like left (asymmetric) | Mirror left to right: copy left versions of differing files and delete right-only entries. |
| Make left like right (asymmetric) | Mirror right to left, deleting left-only entries. |

Equal entries have no action. Differences without a clear newer side are not resolved
automatically in the non-mirror modes. File-versus-folder name conflicts also require
manual resolution outside the proposed automatic actions. Mirror modes can overwrite a
newer destination with the source version as well as delete destination-only entries.

| Comparison option | Meaning |
|---|---|
| Subdirectories | Compare recursively; enabled by default. Turn it off for the top level only. |
| By content | Compare same-sized files byte by byte; identical contents count as equal even if timestamps differ. Reads more data than the default size/time comparison. |
| Ignore date | Ignore modification times when classifying differences. Combine with content comparison when timestamps are unreliable. |
| Time tolerance (s) | Treat nearby timestamps as equal; default is two seconds. |
| Ignore 1 hour (daylight saving) | Also tolerate the one-hour daylight-saving offset. |
| Files | Limit participating names with eCommander masks, such as `*.jpg;*.png` or `*.* \| *.tmp`. A directory exclusion ends in `/`, for example `*.* \| cache/`. Empty means all names. |

The result filters (**Differences**, **All**, **Equal**, **Left only**, **Right only**)
only control what is displayed. Hidden rows retain their planned actions and are included
when synchronizing; set unwanted actions to none rather than hiding those rows.

The confirmation enables planned deletions by default; uncheck that choice to omit them.
Permanent deletion is off by default, and overwrite prompting is on. Trash deletion is
subject to the destination backend's support; review the permanent-delete choice before
changing it. After submission, follow progress and any conflicts in the normal operation
queue. Cancelling an operation does not undo already completed copies or deletions.

### Find files

Open **Find files** with **Option+F7** or `cm_searchfor`. Searching reads matching entries
and builds a results list; it does not rename, copy or delete them.

Each time you open **Find files**, the **Search for** field has focus and its entire
contents are selected. Start typing to replace the previous filename mask.

If you mark files or folders before opening **Find files**, **Selected directories
and files** starts checked and **Search in** is disabled. For example, mark folders
`A` and `B` and the file `notes.json`, then search for `*.json`. With unlimited depth,
the results include `notes.json` and matching files under `A` and `B`. Folder `C` and
other unmarked items alongside them are skipped.

Clear the checkbox to use **Search in** again. The field keeps any folders you
entered. With no marked items, the checkbox is disabled. Moving the cursor onto
a file or folder does not select it for this search.

1. On **General**, enter a filename mask in **Search for**, for example `*.rs` or
   `*.jpg;*.png`. Enable **Regular expression** to interpret the name as a regex instead;
   **Case sensitive** controls name matching.
2. To search by location, use **Search in**, initially the active folder. Separate multiple
   start folders with `;`. **Search depth** defaults to **Unlimited depth**. Choose **Current dir** to search
   only the start folders, or select **1 level** through **50 levels** to limit how many
   levels of subfolders to include.
3. Optionally enter **Find text** and configure the content options below. Leave it empty
   for a name/metadata search.
4. Set any **Advanced** filters, then choose **Start search**. Results arrive as the scan
   runs. **Stop** keeps the hits already found; unreadable entries and result limits are
   reported in the status.
5. Use the arrow keys to select a result, then press **Cmd+Enter**. This works just like
   double-clicking the result or choosing **Go to file**. The dialog closes and the panel
   shows the parent folder with the cursor on that entry. **Enter** starts another search.

Choose **Feed to listbox** to work with search results or duplicate groups in the
source panel. You can select and copy files to the other panel without leaving the
list. To give the button a shortcut, assign one to `cm_feedtolist` in
**Settings > Shortcuts**.

After file operations, the panel updates the original list of paths. **Ctrl+R** and
**F2** do the same. Missing paths drop out and the list stays open even when empty.
Run the search again to include new matches. Press **Backspace** to return to the
original folder.

Content searching offers case sensitivity, whole words, regular expressions and **Not
containing** for inverse matching. **Skip binary files** avoids scanning detected binary
content. Choose UTF-8, UTF-16 LE/BE or ANSI (Windows-1252) explicitly, or leave all encoding
choices off for automatic detection. **Follow links to folders** controls traversal of
folder links; **Skip hidden files and folders** controls hidden-entry traversal.

On **Advanced**, combine minimum/maximum sizes (bytes or `k`, `M`, `G` suffixes), modification
dates (`YYYY-MM-DD`), **Not older than** a number of days, and files/folders/both. The final
date includes that whole day. Attribute filters offer **Either**, **Set** and **Not set**
for hidden, read-only, system and archive attributes; availability depends on backend
metadata. Empty optional fields impose no constraint.

Enable **Search archives** to include entries inside supported archives on local drives;
this option is unavailable for server/device panels. **Go to file** can
navigate to an archive hit. When all fed hits belong to one archive, its matching entries
are shown in the panel; mixed results show each matching archive once alongside ordinary
files, rather than flattening entries from several archives into one panel.

Duplicate search can group matches by the selected same-name, same-size and same-content
criteria. Content comparison reads file data and can take longer than metadata matching.
Feeding duplicate results to the panel preserves their group information; the search does
not automatically remove any duplicate.

### Compare directories

Use **Mark > Compare directories** (**Shift+F2**, `cm_comparedirs`) to select differences
between the two panel folders. This is a quick top-level comparison, not the recursive
synchronization dialog and not a byte-for-byte file-content comparison.

1. Show the folders to compare in the left and right panels.
2. Run the command. It compares matching names using file size and modification time,
   with a two-second timestamp tolerance, and replaces the selections in both panels.
3. Review the selected entries on each side. Use ordinary Copy/Move commands if you want
   to act on them; comparing alone does not transfer or delete anything.

| Result | Selection |
|---|---|
| File exists on only one side | Select it on that side. |
| Left file is newer | Select the left file. |
| Right file is newer | Select the right file. |
| Files differ without a newer side | Select both. |
| Equal files, or a file/folder type mismatch | Select neither. |

Folders are not compared recursively. A folder present only on one side is selected when
**Settings > Folders > Select/Unselect Group select folders too** is enabled; matching
folder names do not imply that their contents are equal. Use **Synchronize directories**
for recursive planning or content comparison, and **RClone sync** for the configured
external transfer workflow over selected entries.

### Workspaces

Choose **Workspaces > Save current state as…** to save your current panel layout.
To edit a saved workspace or [choose its themes](#workspace-themes), open
**Workspaces > Manage** (**Ctrl+Shift+W**) and select it in the list.

- **Save** stores your edits and closes the window without applying the workspace.
  If saving fails, the window stays open with your edits intact.
- **Apply** saves your edits and applies the workspace. The window stays open
  so you can make further changes.
- To apply a workspace and close the window, double-click it or press **Enter**
  while the filter or list has focus.

Choose **Workspaces > Deactivate Workspace** or run **Deactivate Workspace**
from the Command Palette to return to the application theme. Your current tabs
and panel layout stay in place. The workspace remains saved. If **Call up when
eCommander starts** is enabled, the workspace will open again at the next launch.

You can also run `cm_deactivateworkspace` from the [internal command list](#internal-command-list)
or assign it a key in **Settings > Shortcuts**. It has no default shortcut.

### Settings and persistence

eCommander stores settings and application data separately for each macOS account.
In Finder, press **Cmd+Shift+G** (**Go > Go to Folder**), paste the following path
and press **Return**.

```text
~/Library/Application Support/org.ebolax.ecommander
```

The `~` stands for your home folder. For the macOS account `ebolax`, the full path is
`/Users/ebolax/Library/Application Support/org.ebolax.ecommander`.

#### What each file contains

| File | Contents |
|---|---|
| `ecommander.json` | Preferences such as the interface language, file-list formats, external program paths and shortcut overrides. |
| `themes.json`, `column_sets.json` | Theme definitions and file-list column layouts. |
| `button_bars.json`, `user_commands.json`, `start_menu_items.json` | Toolbar buttons, user commands and Start menu entries. |
| `workspaces.json`, `tabs.json` | Saved workspaces and folder tabs. |
| `hotlist.json`, `dir_history.json`, `dir_frequent.json` | Favorite folders, folder history and frequently visited folders. |
| `known_hosts.json`, `revoked_host_keys.json`, `tls_certificates.json` | Known and revoked SSH host keys and saved TLS certificate records. |
| `ecommander.db` | SQLite database for connections, encrypted credentials, vault metadata, login scripts, transfer jobs, queues and logs. |

Some files appear only after you use the corresponding feature. Copying
`ecommander.json` alone preserves preferences but leaves out custom themes,
commands, workspaces and saved connections.

#### Changing settings

Use **Settings** and click **Apply** or **OK** to save changes. Shortcut changes
take effect immediately after saving. Changing the [interface language](#interface-language)
requires quitting and reopening eCommander. Use the corresponding in-app editors
to manage themes, button bars, commands and workspaces.

To edit `ecommander.json` manually, quit eCommander first and make a copy of the
file. Each preference has a key and a JSON value. For example, `"columns.size_format": "binary"`
selects binary size units, and `keys.overrides` stores custom shortcut bindings.
Keep the existing value types and JSON syntax. eCommander reads the file at startup
and does not monitor it for changes while running.

#### Switching drives

Open **Configuration > Folders** and choose **When switching drives**. The drive
bar and drive menu use this choice on the next switch after **Apply** or **OK**.

- **Last visited folder** (default) returns to the last folder visited on that drive.
  If the panel has no saved folder there or the folder is gone, it opens the drive root.
- **Other panel's folder** opens the folder shown in the other panel if it is on the
  selected drive. Otherwise, it uses the last visited folder.
- **Drive root** opens the top level of the selected volume. For FTP, FTPS and SFTP
  connections, it opens `/` even if a different start folder is configured.

When upgrading to 1.1.8, a previously saved checkbox value of **On** selects
**Other panel's folder**. **Off** or no saved preference selects **Last visited folder**.
Once you save a new choice, `drives.switch_to` in `ecommander.json` takes precedence.

#### Program settings

Choose **Configuration > Programs** to open this page directly.

**Settings > Programs** includes **rclone executable path** (for example
`/opt/homebrew/bin/rclone`) and **rclone exclusions** directly below it. Add one rclone
exclude pattern per row, such as `node_modules/**`, `.git/**` or `*.tmp`; spaces within
a pattern are preserved. Both settings start empty, with no fixed exclusions. They are
saved with Apply/OK and are independent of normal Copy/Move filters and the panel ignore
list. Use `cm_rclonesync` to run the configured transfer workflow.

**Clean macOS metadata after sync** appears directly below the exclusions. It defaults to
unchecked; Apply/OK saves the choice for newly started sync operations without a restart.

### Interface language

Open **Settings > Appearance > Theme and window > Language** and choose **English**
(the default), **Deutsch**, **Español**, **Français** or **Türkçe**. Click **Apply**
or **OK**, then quit and reopen eCommander. The language applies to menus, dialogs
and messages. macOS controls the language of system dialogs.

### Custom column sets

A **column set** is a reusable file-list layout: choose the fields to display, their order,
header titles, widths and alignment. Sets can be selected independently in each panel or
chosen automatically when entering folders that match their rules. Creating or highlighting
a set in Settings edits its definition; it does not by itself select that layout in a panel.

#### Create and manage sets

Choose **Configuration > Columns** to open **Settings > Appearance > Columns**.
You can also use **View > Column sets** or right-click a file panel's column
header and choose **Configure**.

1. Click **New** to create a set, or select an existing set and click **Copy** to use its
   saved definition as a starting point.
2. Enter a descriptive **Name**, such as `Downloads`, `Development` or `All files`.
3. Edit the column rows. Use **Add column**, the column up/down buttons and **Remove** to
   arrange the fields from left to right.
4. Optionally enter **Folder masks** for automatic selection, as described below.
5. Click the column editor's **Save** button before selecting another set. Unsaved editor
   changes are replaced when you choose a different set.

The set list's **Up** and **Down** buttons change the order of whole sets, including their
priority for automatic selection. **Delete** removes the selected set. New, Copy, set
reordering and Delete operate directly on saved definitions; they are separate from the
settings dialog's general Apply/OK flow. Save stores the edited name, columns and masks.
Use **Apply** or **OK** for the automatic-selection and date/time settings on the same tab.

Each column row has these controls:

| Control | Behavior |
|---|---|
| **Field** | Select the information the column displays. Changing the field resets its width and alignment to that field's defaults. |
| **Title** | Set a custom header label. Leave empty to use the field's standard name. Changing a title does not change the data or sorting behavior. |
| **Width** | Set the column width, from 24 to 640 pixels at the default list font size. |
| **Alignment** | Choose Left or Right. Size fields default to right alignment. |
| **Column up / Column down** | Move the column earlier or later in the layout. |
| **Remove** | Remove the column; at least one column must remain. |

The file list always keeps **Name** first and lets it fill the remaining panel width, even
if the set omits a Name row. A Name row can customize its header title; its position, fixed
width and alignment do not override that file-list behavior. Other columns follow their
saved order, width and alignment.

The available fields are:

| Field | Displays |
|---|---|
| **Name** | Entry name. When the set also includes Extension, the name is displayed without its extension; otherwise it includes the extension. |
| **Extension** | The entry's extension in a separate column. |
| **Size** | File size, or a folder's size after it has been calculated. Adding this column does not calculate all folder sizes automatically. |
| **Packed size** | Compressed size for archive entries, when available. |
| **Modified** | Last modification date and time. |
| **Created** | Creation date and time, when available. |
| **Last access** | Last access date and time, when available. |
| **Attributes** | File attributes; on macOS these use the permissions representation. |
| **Rights** | Unix permissions, such as `rwxr-xr-x`, when available. |
| **Owner** | Owning user, when available. |
| **Group** | Owning group, when available. |
| **Git** | Git status text where panel Git-status support is enabled and information is available. |

Availability depends on the filesystem or backend. Adding a field does not make a remote
server or archive supply metadata it lacks. Date fields use the shared **DateTime format**
described in [File-list date and time format](#file-list-date-and-time-format). Size and Packed
size use the shared [Size format](#file-list-size-format) setting: 1024-based units, 1000-based
units or exact bytes without a unit. There is no per-set format or decimal-precision override.

#### Apply a set to a panel

Activate the target panel and open **View**. Saved custom column sets appear by name directly
below **Full view**, **Brief view** and **Thumbnails**, in the same order as the Settings list.
Select a set to apply it to that panel. The active panel's current set has a checkmark;
switching panels updates the mark. Creating, renaming, reordering or deleting sets updates
the menu without restarting. With no saved sets, only the built-in views are listed there.
Use **View > Column sets** to edit the definitions and automatic-selection rules.

You can also right-click a column header such as **Name** or **Size**, then select your set by name.
The menu also offers **Full view**, **Brief view** and **Configure**. The current view is
marked. Select a set separately in each panel if you want both panels to use it.

Alternatively, activate the target panel, open the Command Palette with the default
**Cmd+Shift+P** shortcut, and choose **Column set: Your set name**. To return to the standard
layout, select **Full view** from View or the header menu.

Drag a column divider in the file-list header to adjust its width. For a custom set, the
width is saved back to that set when the drag ends. The definition is shared, so other
panels using the same set also use its saved widths; duplicate the set if you need separate
layouts. Clicking Name, Extension, Size, Modified, Created or Last access headers selects
their sort order; clicking the same sortable header again reverses it. Packed size,
Attributes, Rights, Owner, Group and Git do not provide header sorting.

#### Select sets automatically by folder

In **Settings > Appearance > Columns**, enable **Switch to a column set by folder** and
apply the setting. It is enabled by default. **View > Automatic column sets** toggles the
same setting; the internal command is `cm_toggleautomaticcolumns`.

For each set, enter one or more **Folder masks**, separated by semicolons, and click **Save**.
Rules match the complete location shown in the panel's path line, including remote or archive
locations. They match folder locations, rather than filenames inside a folder.

| Folder mask | Matches |
|---|---|
| `/Users/emre/Downloads` | That Downloads folder. Replace `emre` with your macOS account folder. |
| `/Users/emre/Downloads/*` | That Downloads folder and all locations below it. |
| `/Users/emre/Projects/*;/Users/emre/Work/*` | Either folder tree, using one set for both. |
| `sftp://*` | Locations whose displayed path starts with `sftp://`. |
| `*` | Every folder location, including local, remote and archive locations. |

`*` matches any sequence of characters, including path separators; `?` matches one character.
Matching ignores case. The matcher checks the displayed location both as written and with
a trailing separator, so a rule ending in `/*` also matches its base folder. Use the full
displayed path; shell expressions such as `~` and `$HOME` are not expanded in masks.

When multiple sets match, **the first matching set in the Settings list wins**. Put specific
rules above a general `*` set if you want folder-specific layouts with a general fallback.
Put the `*` set first if you want it to take priority over every other rule. Leaving a set's
Folder masks empty keeps it available for manual selection without making it an automatic
match.

To use one layout everywhere:

1. Create and save the desired set with **Folder masks** set to `*`.
2. Move it to the top of the set list and enable automatic column sets.
3. Select it from the header menu in each currently open panel to apply it there immediately.
   Its rule then selects it as folders are entered, subject to manual view choices below.

Automatic selection is evaluated when entering a folder. A manually chosen set, Full view
or Brief view remains in effect while the same folder rule continues to match, and also
when no rule matches. Entering a folder matched by a different set allows automatic selection
to take over. In particular, a `*` rule is not a lock: if you manually choose another view
while that rule applies, select the desired set again to restore it.

**Where no folder mask matches** controls the fallback for automatically managed views:

| Choice | Behavior |
|---|---|
| **Unchanged** | Keep the current view; this is the default. A set can therefore remain visible after leaving its matching folder. |
| **Full view** | Use the standard full layout where no rule matches. |
| **Brief view** | Use the brief layout where no rule matches. |

A manual view choice takes precedence over this fallback. Turning automatic column sets off
stops folder rules from selecting layouts; it does not remove the saved sets.

#### Limits and saved definitions

You can save up to **64 sets**, with **1–16 columns** and **32 folder masks** per set.
Set names must be nonempty, unique without regard to case, and at most 64 characters.
Column titles may contain up to 64 characters; each mask may contain up to 1,024 characters.
The complete saved definition is limited to 16 KiB. Invalid values are rejected when saving.

Definitions are stored in `column_sets.json` in the application's data folder. Automatic
selection preferences are settings in `ecommander.json`. Saved changes are available without
restarting the app. If a panel references a deleted set, it falls back to Full view when
the folder rule is next evaluated.

### File-list date and time format

In **Settings > Appearance > Columns**, set **DateTime format** using `strftime` codes.
The default is `%Y-%m-%d %H:%M:%S`, which displays `2026-12-08 21:55:12`.
**Apply** or **OK** updates both panels immediately, including Modified, Created and Accessed
columns in custom column sets. Times use the Mac's current local time zone; sorting still
uses the original timestamps. Missing timestamps remain blank.

| Code | Meaning | Example |
|---|---|---|
| `%Y` | Four-digit year | `2026` |
| `%y` | Two-digit year | `26` |
| `%m` | Month, zero-padded | `12` |
| `%d` | Day, zero-padded | `08` |
| `%H` | Hour on a 24-hour clock | `21` |
| `%I` | Hour on a 12-hour clock | `09` |
| `%M` | Minutes | `55` |
| `%S` | Seconds | `12` |
| `%p` | AM or PM | `PM` |
| `%a` / `%A` | Abbreviated / full weekday name | `Tue` / `Tuesday` |
| `%b` / `%B` | Abbreviated / full month name | `Dec` / `December` |
| `%F` | Date, equivalent to `%Y-%m-%d` | `2026-12-08` |
| `%T` | Time, equivalent to `%H:%M:%S` | `21:55:12` |
| `%z` / `%:z` | Local UTC offset (example: UTC+03:00) | `+0300` / `+03:00` |
| `%%` | A literal percent sign | `%` |

Ordinary characters such as spaces, `/`, `-`, `.` and `:` are copied literally.
Weekday and month names are English.

| Pattern | Example output |
|---|---|
| `%Y-%m-%d %H:%M:%S` | `2026-12-08 21:55:12` |
| `%d.%m.%Y %H:%M` | `08.12.2026 21:55` |
| `%m/%d/%Y %I:%M:%S %p` | `12/08/2026 09:55:12 PM` |
| `%a, %d %b %Y` | `Tue, 08 Dec 2026` |
| `%F %T %:z` | `2026-12-08 21:55:12 +03:00` |

Invalid, empty or multiline formats cannot be saved. The pattern is stored as
`columns.datetime_format` in `ecommander.json`. Existing column widths are preserved;
drag a column divider to widen it if a longer pattern is clipped.

### File-list size format

In **Settings > Appearance > Columns**, **Size format** appears immediately below
**DateTime format**. Choose one of its three radio options, then click **Apply** or **OK**:

| Option | Behavior |
|---|---|
| **1024-based units (B, KiB, MiB, GiB, TiB)** | Default. Divide by 1024 for each larger unit, preserving the original display. |
| **1000-based units (B, KiB, MiB, GiB, TiB)** | Divide by 1000 for each larger unit. This option deliberately retains the same B/KiB/MiB/GiB/TiB labels. |
| **Bytes only (no unit)** | Display the exact integer byte count with dots separating groups of three digits, without a suffix or rounding: `4.194.304.000`. |

Both scaled options select the largest supported unit whose value is at least 1. Values
below the first scaling threshold show integer bytes with `B`; scaled values below 10 show
one decimal, and values of 10 or more round to whole numbers. The largest unit is TiB.

| Actual bytes | 1024-based | 1000-based | Bytes only |
|---|---|---|---|
| `999` | `999 B` | `999 B` | `999` |
| `1000` | `1000 B` | `1.0 KiB` | `1.000` |
| `10000` | `9.8 KiB` | `10 KiB` | `10.000` |
| `1000000` | `977 KiB` | `1.0 MiB` | `1.000.000` |

The choice updates **Size** and **Packed size** in both file panels immediately, including
custom column sets and folder sizes that have already been calculated. It does not calculate
folder sizes automatically. Sorting continues to use the original byte counts, and the
choice does not change file metadata or size formatting in progress dialogs and other tools.
Existing column widths are retained; widen a column if exact byte counts do not fit.

The preference is stored as `columns.size_format` in `ecommander.json`, using `binary`,
`decimal` or `bytes`. Missing or invalid stored values use the 1024-based default.

### File-name sorting

**Settings > Folders > Sort names** offers these orders:

| Order | Behavior |
|---|---|
| **Case Insensitive (with hyphens and apostrophes)** | Default. Ignores case, keeps accent folding, and compares hyphens/apostrophes as punctuation. All `rc-…` folders precede `rcommander`. |
| **Alphabetical** | Letter-first order with Turkish letters placed alphabetically: `c, ç, d`, `g, ğ, h`, `h, ı, i, j`, `o, ö, p`, `s, ş, t`, `u, ü, v`, and corresponding uppercase pairs. Compares the complete name before using case to break ties (uppercase first); uppercase letters stay beside their lowercase counterparts. |
| **Case-insensitive (Total Commander)** | Legacy order; hyphens and apostrophes only break otherwise equal comparisons. |
| **Byte order** | UTF-8 byte order. |
| **By the panel's target** | Byte order on macOS volumes and remote servers. |

**Sort numbers by their value** applies independently to every order (`file2` before
`file10` when enabled). Alphabetical treats composed/decomposed Unicode spellings alike
before final name tie-breaking. Apply/OK re-sorts both panels without restarting. Existing
saved order choices are preserved; the new default applies when no choice is saved.

### Keyboard and contextual shortcuts

Choose **Configuration → Shortcuts** to open **Settings → Shortcuts** directly.
You can still manage trusted host keys and certificates in **Settings → Host keys**.

In the file list, **F10** quits eCommander by default. To change or remove the
shortcut, find **Quit eCommander** in **Settings > Shortcuts**. Use **Esc** to
close a dialog.

Stateful menu items show a native macOS checkmark when enabled or selected. This includes
Automatic column sets, hidden files, the ignore list, button-bar visibility, file filters,
file-list views, sorting, folder trees, branch view and terminal view/maximization. Panel
choices follow the active panel; application-wide switches show their shared state. Marks
also update after keyboard shortcuts and settings changes. A sorting mark identifies the
selected column and remains checked when its direction is reversed. Separate tree is checked
for either its one-tree or two-tree mode, and unchecked when off. Commands that perform an
action, such as Copy, Refresh or opening Settings, have no state mark.

**Cmd** is the macOS Command key, **Ctrl** is Control, and **Option** is Alt. They are distinct
modifiers. Option+letter character input remains available in text fields.

Listed shortcuts, including Tab and Escape, can be changed, removed or reset in
**Settings > Shortcuts**. Conflicting assignments use the existing confirmation flow, and
saved overrides apply after Apply or OK. Dialog navigation, text editing and terminal input
retain their contextual priority. Removing a shortcut does not remove the underlying action
from its applicable menu or internal-command entry point.

## Current limitations

- **Platform:** eCommander supports macOS on Apple Silicon. Portable mode is unavailable on macOS.
- **External applications:** F3 and F4 use external applications. RAR creation and updates require a separately installed executable.
- **File and folder pickers:** theme import and export use native macOS dialogs,
  as do the viewer, editor and terminal application pickers. Other path fields
  without a Browse button require a typed or recalled path.
- **Clipboard images:** pasting an image from the clipboard into a terminal is not
  implemented. The corresponding command remains listed in the command catalogue.
- **Archive updates:** encrypted archives, multipart sets and locked RAR archives are read-only.
- **Native integration coverage:** Quick Look, native icon fidelity and native focus/menu
  behavior require interactive verification on macOS; headless tests cover only portions of
  those flows.

## Project status

Under active development. Features and behavior may change between releases.
See [CHANGELOG.md](CHANGELOG.md) for release history and notable changes.

The supported platform is **macOS on Apple Silicon** (`aarch64-apple-darwin`).
This fork has its own scope and release cycle. Features and
platforms available in upstream rCommander are not necessarily available in eCommander.

## Build and run

Build on an Apple Silicon Mac with Apple's command line developer tools and Rust installed
through [rustup](https://rustup.rs/). The project uses the `stable` channel and requires
Rust 1.101 or later. See [`rust-toolchain.toml`](rust-toolchain.toml) for the required
components and target.

```sh
git clone https://github.com/ebolax/eCommander.git
cd eCommander
scripts/release.sh cargo app
```

[`.cargo/config.toml`](.cargo/config.toml) sets the default target to
`aarch64-apple-darwin`, uses the Apple M1 CPU baseline and allows four parallel
build jobs. Cargo places debug builds in `target/aarch64-apple-darwin/debug/`.
Use `-j N` to override the job count for one build.

Run Cargo through `scripts/release.sh cargo` to coordinate builds when `flock` is
available. The first build needs network access to download dependencies. Add
`--offline` when they are already cached.

### Checks and tests

```sh
scripts/release.sh cargo check-app --offline    # Check the application
scripts/release.sh cargo check-all --offline    # Check all workspace targets
scripts/release.sh cargo repo-lints --offline   # Run repository checks
scripts/release.sh cargo test -p ecommander --offline
scripts/release.sh cargo test -p rc-engine --offline
```

Some native integration tests require macOS services or permissions that may be unavailable
in restricted environments. Headless tests do not replace interactive UI verification.

### macOS release packages

Build local packages for the current workspace version without publishing them.
Despite its name, `--dry-run` compiles the app and writes the files to disk.

```sh
scripts/release.sh --dry-run
```

Packages go directly into `artifacts/ecommander-<version>-macos-aarch64/`.
For example, version 1.1.9 produces the following files. GitHub releases and
asset replacements use the DMG and ZIP from this same directory.

```text
artifacts/ecommander-1.1.9-macos-aarch64/
├── eCommander.app
├── ecommander-1.1.9-macos-aarch64.dmg
└── ecommander-1.1.9-macos-aarch64.zip
```

| Output | Contents |
|---|---|
| `eCommander.app` | Application bundle for Apple Silicon |
| `*.zip` | Application bundle ZIP, preserving executable permissions and macOS metadata |
| `*.dmg` | Compressed disk image containing the app and an Applications folder shortcut |

Open the DMG, drag **eCommander.app** onto **Applications**, and eject the disk image
before launching the installed app. No additional disk-image packaging tools are required.

Use `--profile release-test` for the faster optimized test profile. Omitting `--profile`
selects `release`. The script signs the app ad hoc and does not notarize it.
The script protects existing packages from being overwritten by a different commit
or a build with uncommitted changes. To intentionally replace only the local packages
for the current version, run `RC_REPACK=1 scripts/release.sh --dry-run`.

#### Maintainer commands

- Run `scripts/set-version.sh` to print the workspace version or add `--check` to
  verify every workspace crate against `Cargo.lock`. Pass `X.Y.Z` to update the
  workspace and lockfile offline.
- Run `scripts/release.sh --dry-run X.Y.Z` with a higher version to test it in a
  temporary source copy. Use `scripts/release.sh --dry-run --profile release-test` for a
  faster local build of the current version.
- **Publishing** with `scripts/release.sh X.Y.Z` requires a clean `main` checkout,
  a matching changelog entry and an authenticated GitHub CLI. It commits any
  version bump, pushes the commit and tag, and creates the GitHub release.
  `RC_REPACK=1 scripts/release.sh X.Y.Z` replaces the existing DMG and ZIP on
  GitHub only when the remote tag points to the checked-out commit.
- Run `scripts/release.sh schema-change vX.Y.Z` to compare database migrations
  with the previous tag on the same release channel.
- Preview cache cleanup with `scripts/target-diet.sh --report` or `--dry-run`.
  Running it without flags removes older build outputs. Use `--help` for retention
  options and ensure Cargo is idle before deleting anything.

### First launch and Gatekeeper

Bundles produced by the packaging script are ad-hoc signed and are not notarized by Apple.
When opening a downloaded build, macOS may block the first launch because it cannot verify
the developer or check the app for malicious software.

For a copy you built yourself or obtained from a source you trust:

1. Move `eCommander.app` to your **Applications** folder.
2. Try opening it in Finder. If macOS blocks the launch with a developer-verification
   warning, dismiss the warning without moving the app to the Trash.
3. Open **System Settings > Privacy & Security**.
4. In the **Security** section, find the notice about eCommander and click **Open Anyway**.
5. Authenticate if requested, then confirm **Open** in the follow-up dialog.

The Open Anyway option appears after a blocked launch attempt. The exception applies to
that application, and subsequent launches normally work without repeating these steps.
Labels and dialog wording can vary with the macOS version.

See Apple's [Safely open apps on your Mac](https://support.apple.com/en-us/102445) for the
current instructions.

#### Terminal alternative

For a trusted copy installed in `/Applications`, you can also remove the app bundle's
quarantine attribute from Terminal, then try opening eCommander again:

```sh
xattr -dr com.apple.quarantine "/Applications/eCommander.app/"
```

`-d` deletes the named `com.apple.quarantine` attribute; `-r` applies it recursively to the
bundle's contents. Other extended attributes are preserved. This does not sign or notarize
the app. If you installed eCommander elsewhere, replace the path with its actual location.


### Recommended: Full Disk Access

For smoother file management across macOS-protected locations, we recommend granting
**Full Disk Access** to your trusted installation of eCommander. This helps avoid privacy
permission errors when browsing, searching, copying or moving files in protected locations.

1. Install `eCommander.app` in **Applications**.
2. Open **System Settings > Privacy & Security > Full Disk Access**.
3. Click **+**, select `/Applications/eCommander.app`, and enable its switch.
4. Authenticate if requested, then quit and reopen eCommander for the change to take effect.

Full Disk Access is optional for ordinary accessible folders. It does not override standard
file permissions or System Integrity Protection, so some locations may remain restricted.
You can revoke it in the same settings pane.

See Apple's [Full Disk Access guidance](https://support.apple.com/en-us/149699) for details.

## Contributing

Bug reports and focused improvements are welcome through the
[issue tracker](https://github.com/ebolax/eCommander/issues) and pull requests.

For bug reports, include the macOS version, reproduction steps and the expected and actual
behavior. Keep credentials and other private data out of reports.

## Credits and license

**eCommander development and maintenance:** [ebolax](https://github.com/ebolax).

**Original project:** [rCommander](https://github.com/degoya/rCommander), by
Alexander Herling / DEGOYA.digital and its contributors. Their work provides the foundation
for this fork. Original copyright and third-party notices remain applicable.

eCommander is licensed under the **GNU General Public License, version 3 or later**
(`GPL-3.0-or-later`). See [LICENSE](LICENSE) for the license text.

### Third-party licenses

For third-party license texts and attribution details, see [NOTICE](NOTICE).
Bundled third-party components retain their respective licenses.
