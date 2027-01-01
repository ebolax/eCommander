# Changelog

Notable changes to eCommander are documented here.

## 1.1.9 - 2027-01-01

### Added

- **Settings > Transfers > Cancel the copy with Escape** is off by default.
  Turn it on to have Escape ask **Cancel this copy?** in the focused copy
  progress window. Copying continues while you decide. Choose **Cancel copy**
  to stop the operation, or **Keep copying** to dismiss the question.
  F2 and the close button still send the operation to the background.

### Changed

- Copying, moving or deleting a selection now creates one queue job by default.
  To manage items individually, enable **Settings > Transfers > One queue job
  per file or folder**. Existing saved preferences are preserved.
- Raised the minimum file size for APFS cloning from 1 MiB to 8 MiB after
  local tests showed that buffered copying was faster for smaller files.
  Copies below 8 MiB now use separate storage from the start.

### Fixed

- When a selection has one queue job per item, the background bar no longer
  lists the remaining items while their progress window is open. Background
  controls now leave the entire foreground operation alone.

### Maintenance

- Removed obsolete Windows-specific checks and comments from the copy path.
  Added tests for the cloning threshold, queue grouping and Escape confirmation.
  The archive name validation test now uses a real ZIP file.

## 1.1.8 - 2026-12-30

### Changed

- **Settings > Folders > When switching drives** replaces the checkbox for
  following the other panel. Choose **Last visited folder** (the new default),
  **Other panel's folder** or **Drive root**. The choice takes effect on the
  next drive switch after **Apply** or **OK**.
- eCommander preserves an explicitly saved checkbox preference. If you previously
  relied on the old default, select **Other panel's folder** to keep following
  the other panel when it shows the drive you select.

### Maintenance and documentation

- Switched to the stable Rust channel with Rust 1.101 as the minimum. Cargo now
  targets Apple Silicon with an M1 baseline and four parallel build jobs.
  Added the `app`, `check-app`, `check-all` and `repo-lints` Cargo aliases
  and removed the unused Nextest configuration.
- Consolidated build and release tools into `release.sh`, `set-version.sh` and
  `target-diet.sh`. Local packages now go directly into
  `artifacts/ecommander-<version>-macos-aarch64/`. GitHub releases and asset
  replacements use the DMG and ZIP from that directory.
- Documented how to find the macOS data folder and which files store
  preferences, customizations and connections.

## 1.1.7 - 2026-12-30

### Added

- Right-click local files or folders and choose **Make Alias** just below
  **Get Info in Finder**. eCommander creates a Finder alias beside each selected
  item and adds a number to the name if needed to preserve existing files.
- Run `cm_makealias` from the Command Palette, a toolbar button, a user command
  or the Start menu. It uses the selection or, if nothing is selected, the item
  under the cursor. Assign a shortcut in **Settings > Shortcuts**. There is no
  default shortcut.

### Changed

- Updated `reedsolomon-rs` from 0.6.1 to 0.6.2 in `Cargo.lock`.

## 1.1.6 - 2026-12-29

### Changed

- Updated `bitflags` from 2.13.2 to 2.13.3, `data-encoding` from 2.11.1 to 2.12.0,
  and both `num_enum` and `num_enum_derive` from 0.7.6 to 0.7.7 in `Cargo.lock`.

### Fixed

- Pressing **Space** to deselect a folder now keeps its displayed size without
  recalculating it. Selecting the folder again with **Space** recalculates its size.

## 1.1.5 - 2026-12-28

### Added

- Choose English (the default), German, Spanish, French or Turkish under
  **Settings > Appearance > Theme and window > Language**. Save the change
  and restart eCommander to apply the [interface language](README.md#interface-language).
- [Find files](README.md#find-files) now checks **Selected directories and files**
  automatically when you open it with items marked in the active panel. Clear the
  checkbox to search the folders in **Search in**. With no selection, the checkbox
  is disabled.
- Run **Deactivate Workspace** with `cm_deactivateworkspace` or assign it a shortcut
  in **Settings > Shortcuts**. It has no default shortcut.

### Changed

- Updated the pinned Rust toolchain to 1.101.0 and the minimum Rust version to 1.101.
- Updated locked dependencies, including `flate2`, `unrar-rs`, `tokio` and `thiserror`.

### Fixed

- Fixed a macOS crash that could occur when context menus queried the clipboard
  at the same time.
- Repeated status messages and panel warnings now get a fresh five-second timeout
  even when they arrive in the same clock tick. An earlier timeout can no longer
  clear the replacement.

## 1.1.4 - 2026-12-27

### Added

- Choose **Workspaces > Deactivate Workspace** or run **Deactivate Workspace**
  from the Command Palette to return to the application theme. Your current tabs,
  panel layout, saved workspace and startup preference stay unchanged.
- Try the [ebolax dark theme](ebolax_dark.ectheme) with the
  [import instructions](README.md#try-the-ebolax-dark-theme).

### Changed

- In **Settings > Appearance > Themes**, **Import…** and **Export…** now open
  the native macOS Open and Save dialogs. Export suggests a filename based on
  the theme name and mode, such as `Mac Light.ectheme`.
- Theme files now use `.ectheme`. To import an older `.rctheme` file, change
  its extension to `.ectheme`. The file contents are compatible.
- Renamed **The window's** to **Use application theme** in both workspace
  theme selectors. Each mode can follow the application theme independently.
- Updated the locked versions of `async-trait`, `curve25519-dalek`, `error-code`
  and `proc-macro2`.

### Fixed

- The Save dialog no longer suggests a filename with two `.ectheme` extensions.

## 1.1.3 - 2026-12-26

This maintenance release leaves app behavior, default shortcuts and bundled
license notices unchanged.

### Removed

- Removed obsolete keyboard reference files and an unused snapshot of engine
  error codes and messages.
- Removed unused scripts for documentation generation, plugin manifests,
  repository exports, packaging templates and development tool versions.
- Removed the dependency inventory, overrides and license templates used by
  the retired license generator.

## 1.1.2 - 2026-12-25

### Added

- Type `cm_` in the **Command Palette** (**Cmd+Shift+P**) to browse all internal
  commands. Type a name such as `cm_swappanels` and press **Enter** to run it,
  even if its shortcut has been changed or removed.
- The **Commands** menu now includes **Swap panels with tabs**, **Next tab**
  and **Previous tab**. Each shows its current shortcut.
- `cm_settingsthemes` and `cm_settingscolumns` open the **Themes** and **Columns**
  tabs in **Settings > Appearance**.

### Changed

- **Swap panels** (**Ctrl+U**) moves each active folder's view and running terminal
  sessions to the other panel. Inactive tabs stay in place. **Swap panels with tabs**
  (**Ctrl+Shift+U**) moves all tabs and sessions. Both menu actions work while a
  terminal has focus.
- **Next tab** and **Previous tab** now work in the embedded terminal. Their default
  shortcuts are **Ctrl+Tab** and **Ctrl+Shift+Tab**. Changes to terminal shortcuts
  take effect in open sessions immediately.
- **Workspaces > Manage > Save** closes the window after a successful save without
  applying the workspace. **Apply** saves and applies changes with the window open.

### Removed

The following internal command names no longer work. Update saved user commands,
Start menu entries, toolbar buttons and file associations that use them.

| Removed name | Use instead |
|---|---|
| `cm_exchange` | `cm_swappanels` |
| `cm_exchangewithtabs` | `cm_swappanelswithtabs` |
| `cm_exchangeselection` | `cm_invertselection` |
| `cm_configurecolumns` | `cm_settingscolumns` |
| `cm_settingsappearance` | `cm_settings` |

## 1.1.1 - 2026-12-24

### Added

- Four new entries follow **Shortcuts** in the **Configuration** menu.
  **Themes** and **Columns** open their tabs in **Settings > Appearance**.
  **Folders** and **Programs** open their respective Settings pages.

### Changed

- Removed the separate **F10** preference from **Settings > Keyboard**.
  **F10** still defaults to **Exit**. Change or remove the binding in
  **Settings > Shortcuts**. F10 no longer acts as Escape in dialogs.

### Fixed

- In **Workspaces > Manage**, **Apply** now saves and applies changes without
  closing the window. Pressing **Enter** in the filter or list, or double-clicking
  a workspace, still applies it and closes the window.

## 1.1.0 - 2026-12-21

### Added

- Each folder tab now remembers its own **embedded terminal** sessions and whether
  it shows the terminal or the file list. New tabs start with the file list. You can
  keep separate shells running even in two tabs open to the same folder.
- Monitor multiple file operations at once and keep browsing the panels. Each
  operation has its own progress window with independent **Pause**, **Resume**,
  **Cancel** and **Background** controls.
- With **Settings > Appearance > Dialogs in windows of their own** turned off,
  progress windows appear as floating cards inside the main window. Drag a card
  by its title bar, click it to bring it forward or close it to send the operation
  to the background.

### Changed

- Pressing **F2** in a progress window now expands the background bar and shows
  each job on a separate row. Scroll to see jobs beyond the configured row limit.
  **Show** moved from the summary to each job's row so you can reopen the exact
  progress window you want.
- Updated the dialog setting's help text to explain both window modes and when
  a question requires an answer before you can continue.

### Fixed

- Returning to the file list after switching tabs no longer takes you to the
  previous tab's terminal directory. Folder synchronization follows only the
  current tab's shell.
- Reduced delays in file list updates and brief pauses when switching panels
  after copy, move or delete dialogs closed in separate macOS windows.

## 1.0.17 - 2026-12-20

### Added

- In **Find files**, press **Cmd+Enter** to go to the selected result, just like
  double-clicking it. The dialog closes and the panel shows the parent folder with
  the cursor on that entry. The **Go to file** button shows the shortcut.
  **Enter** still starts a search.

### Changed

- **Search depth** in **Find files** is now a dropdown. Choose **Unlimited depth**
  (the default), **Current dir** to search only the start folders, or **1 level**
  through **50 levels** to limit how far to search into subfolders.
- Updated the README to cover both search changes and removed outdated documentation
  references from the README, source comments and scripts.

## 1.0.16 - 2026-12-20

### Added

- An optional **internal image viewer** for JPEG, PNG, GIF, WebP, BMP and ICO files.
  Enable **Settings > Folders > Open images in the internal viewer** to use it with
  **Open**, **Enter** and double-clicks. The setting is off by default.
  Use `cm_openimageinternal` to open a single image without changing the setting.
- The viewer keeps small images at their original size and fits larger images to the
  window while preserving their proportions. Zoom, pan and browse neighboring images
  with the viewer controls or keyboard. Press **Esc** to close the viewer.
- **Open with Default Application** in the file-list context menu opens the current
  entry with macOS, bypassing the internal viewer and file associations in eCommander.

### Changed

- **Refresh** (**Ctrl+R** or **F2**) now updates **Feed to listbox** results in place.
  It removes missing paths without rerunning the search. Use **Backspace** to return
  to the original folder.
- Removed unnecessary ellipses from menu items and standardized the remaining
  ellipses in menus, buttons and status messages on the Unicode character (…).

### Fixed

- Copying files and other operations that refresh a panel no longer close fed search
  results or duplicate groups. The cursor stays on the current result when possible,
  and copying clears only the marks on successfully copied files.
- Disabled macOS window tabbing to prevent **Show Tab Bar** and **Show All Tabs**
  from appearing in **View** after closing a dialog. Panel tabs are unaffected.

## 1.0.15 - 2026-12-19

### Fixed

- **Rename in place (Shift+F6)** no longer falls back to copying and deleting
  local files or folders, including when renaming multiple entries with a mask.
- Renaming a file to an existing file name again opens the **Overwrite** dialog.
  **Skip** and **Cancel** keep both files. If the new name belongs to an existing
  folder, eCommander reports an error without moving or merging anything.
- **Move (F6)** now tries to rename files and folders directly between directories
  on the same exFAT volume. Lack of exclusive rename support no longer triggers
  a full copy. Moves between volumes still copy the data before removing the source.
- The **Multi-Rename Tool** and **Rename existing** conflict option now support
  exFAT volumes that lack exclusive rename.
- Fixed failures when saving new archives or restoring previous archive parts on
  exFAT. If a multipart archive operation fails, rollback checks for changed or
  replaced parts before removing them.

## 1.0.14 - 2026-12-18

### Changed

- **Find files** now selects all text in **Search for** whenever the dialog opens.
  Typing replaces the previous filename mask, whether the dialog opens in the main
  window or in a separate window.
- **Configuration → Shortcuts** replaces **Configuration → Host keys...** and opens
  **Settings → Shortcuts** directly. **Settings → Host keys** remains available.

### Fixed

- eCommander now registers the **Window** menu after installing the main menu so
  macOS can provide its native **Fill** command without a duplicate entry.

## 1.0.13 - 2026-12-17

### Added

- **eCommander properties** (`cm_properties`) now counts folder sizes
  automatically when the window opens, including for multiple selected folders.
  To count only when you click **Count sizes**, turn off **Automatically count
  folder sizes when eCommander Properties opens** in **Settings → Folders**.

### Changed

- The properties form stays visible during automatic and manual counts.
  The **Size** row shows **Counting...** until the results arrive. Editing is
  disabled during the count. Closing the window stops the count.

## 1.0.12 - 2026-12-16

### Added

- The context menu now includes **Cut**, **Copy** and **Paste** for files and
  folders. **Cut** is available only for local items.
- **Paste** saves clipboard images as `Clipboard.png` and plain text as
  `Clipboard.txt` in the destination folder.
- In **eCommander properties** (`cm_properties`), choose **Extended attributes**
  to list attribute names for a local file or folder. Choose **Delete** beside
  a name and confirm the deletion. Use **Back** to return to the form.

## 1.0.11 - 2026-12-13

### Added

- **Commands > Count the size of every folder** appears directly below
  **Compare by content...**. It runs `cm_countdircontent` in the active panel.
  The default shortcut is **Option+Shift+Enter**.

### Changed

- Sorting by **Size** now orders folders by their calculated sizes in either
  direction. Folders stay above files. Folders with unknown sizes follow the
  measured folders in alphabetical order. The list updates as results arrive
  and keeps the cursor and selection on the same entries.

### Fixed

- The test for temporary files now checks the `.local.ecpart` name used by
  local copies. It verifies that active copies stay hidden, cancellation removes
  the temporary file and unrelated files remain visible.

## 1.0.10 - 2026-12-12

### Added

- **RAR editing** supports adding files and folders with **F5**, moving them into
  an archive with **F6** and removing entries with **F8** or **Delete**. Set the
  **RAR command path** in **Settings > Programs**. Encrypted, locked and multipart
  RAR archives remain read-only.
- **F5** copies selected files and folders from an open archive to the opposite
  panel, immediately or through **Queue**. Use **Unpack** for encrypted or
  multipart archives. **F6** cannot move entries out of an archive.
- **rclone Sync** lets you edit exclusions for one job. **Clear** removes all
  patterns and **Reset to defaults** restores the list loaded when the dialog
  opened. Queued jobs keep their own patterns. Global settings stay unchanged.
- The macOS menu bar and the **Feed to listbox** button in **Find Files** show
  the assigned shortcut beside the command name.

### Changed

- The queue completion sound plays once only when the queue has been active for
  more than five seconds. Concurrent jobs count once. Pauses and time spent
  waiting for input do not count when no other job is active.

### Fixed

- Archive updates to the same destination run one at a time. If an archive
  changes after an **F8** deletion is queued, eCommander stops the deletion
  before it can remove a different entry.
- Moving files into an archive keeps local sources that changed or were replaced
  during packing. Copying entries out with **F5** cannot overwrite the source
  archive or rename it out of the way.
- Archive updates preserve macOS file permissions, ownership, ACLs and extended
  attributes, including Finder tags and the original quarantine record.

## 1.0.9 - 2026-12-12

### Added

- **Settings → Folders → Play an alert sound when the queue finishes** is on by
  default. The alert plays once at 50% volume when the last job across all Queue
  lists finishes, even with the window closed. This includes F2 jobs, direct F5/F6
  transfers and rclone Sync. Renames and canceling the last job stay silent.
- **Cmd+A** selects every row in the current Queue list. **Ctrl+A** still works.
  The shortcut guide now shows both combinations.

### Changed

- **rclone Sync** now asks for confirmation before syncing. Review the source
  and destination paths, scroll through selected entries and exclusion patterns,
  and check the warning about permanent deletions in destination folders.
  Choose **OK** (Enter) to start immediately, **Queue** (F2) to use the selected
  queue list, or **Cancel** (Escape) to exit without submitting a job.
  The job uses the paths, selection and exclusions shown at confirmation.
- Closing the main window or quitting with **Cmd+Q** always asks for confirmation
  when local copies or moves are running or waiting. Choose **Cancel** to keep
  working or **Quit** to exit. The optional quit warning still covers other jobs.
- Interrupted local copies and moves appear as **Canceled** in Queue on the next
  launch. Partial files remain on disk. A new local transfer starts from byte zero
  without a resume prompt. Pause and Resume still work within the same session,
  and FTP and SFTP transfers retain resume support across restarts.
- Queue automatically removes completed jobs with no errors, including those
  where you chose **Skip** or **Skip All** at an overwrite prompt. Failed and
  canceled jobs and partial results with errors remain available for inspection.

### Fixed

- On exFAT volumes, macOS can list a file but report it as missing during
  deletion. eCommander retries with the alternate Unicode form (NFC or NFD)
  only after verifying that both names identify the same entry. This covers
  files, empty folders and moves to Trash. A failed Trash move never triggers
  permanent deletion.
- Local transfers use separate `.filename.local.ecpart` files to avoid conflicts
  with FTP and SFTP downloads. If eCommander cannot verify that a temporary file
  belongs to the transfer, it leaves the file untouched.
- Moves recheck the local source before deleting it. If the source changed or
  was replaced during the transfer, eCommander keeps it and reports the change.
- Moving folders on volumes such as exFAT no longer reports a missing AppleDouble
  (`._*`) file when macOS removed it along with its successfully moved owner.
- Folder operations preserve original filename bytes so distinct local names
  that look identical in the panel keep their own paths.

### Maintenance and documentation

- Updated the README with transfer recovery, Queue behavior and the rclone Sync
  confirmation steps. Added a Buy Me a Coffee link.
- Added regression tests for quit confirmation, interrupted transfers, file
  identity checks, Queue cleanup, keyboard selection, completion alerts,
  exFAT filename handling and rclone Sync confirmation and queueing.

## 1.0.8 - 2026-12-12

### Added

- Per-operation Copy speed limits in KB/s for local filesystem and FTP transfers.
  Set the limit in the Copy dialog or change it while copying from the progress
  window. An empty value means unlimited; invalid, zero and oversized values are
  rejected. Queued files from the same operation share its limit.
- Open an active operation's progress window from Queue by double-clicking its row
  or choosing **Open** from the context menu. Background copies can be brought
  forward to adjust their speed limit without restarting the transfer.

### Fixed

- Successful completed folder operations are automatically removed from Queue when
  automatic cleanup is enabled. Operations completed with skipped items or errors
  remain visible, with details explaining the partial result.
- Permanent deletion of local folder trees handles AppleDouble sidecars removed
  automatically with their owner files on macOS volumes such as exFAT. A missing
  sidecar is accepted only after its corresponding sibling was successfully removed.
- Compact **This file failed** windows, with scrollable error details and action
  buttons kept visible. Former oversized saved heights are migrated.
- Native forms and confirmation windows fit their measured contents, including
  Copy/Move, new files and folders, properties, archive operations, quick connections,
  network drives, checksum forms, SSH commands, passwords and security prompts.
  Long contents remain scrollable, manually chosen heights are respected, and
  obsolete oversized saved defaults are replaced.
- Archive creation measures its options separately from the fixed action buttons,
  allowing the window to follow changes in its contents.

### Maintenance and documentation

- Added regression coverage for speed-limit validation and pacing, shared queued
  limits, Queue operation access and completion details, AppleDouble deletion,
  compact dialog geometry and preservation of manual window sizes.

## 1.0.7 - 2026-12-11

### Added

- Independent progress windows for concurrent operations. Return to the main window
  and start another Copy or Move with F5/F6 while existing operations, including
  Rclone Sync, keep their progress windows visible. Background (F2) remains optional.
- Running operations and waiting jobs remain visible together in Queue. Additional
  jobs can be queued while other operations run; each progress window's Pause,
  Background and Cancel controls apply to its own operation.
- Per-file destination waiting for overlapping Copy/Move operations. A new writer
  shows **Waiting for destination** until the existing writer releases that file,
  then rechecks normal conflict choices. Multi-file jobs wait only when they reach
  the busy file; independent copies can continue in the same destination folder.
  Waiting supports pause/cancel and does not require sending an operation to Background.
- **Finishing...** in Copy/Move progress and Queue while file bytes are complete but
  disk synchronization, verification or metadata work is still pending.

### Changed

- Removed custom Created-time preservation for Copy/Move replacements. Existing
  destination creation times are no longer explicitly transferred to replacement
  files, and modification-time updates no longer explicitly pin creation time.
  Creation timestamps follow filesystem behavior. Eligible local Move overwrites
  use the rename path again; source modification-time and permission options remain.

### Fixed

- Compact permanent-delete and Move to Trash confirmations, including migration of
  old oversized saved geometry. Copy/Move progress windows now default to 240 px high;
  Rclone retains the space needed for its additional progress details.
- Pack files options use two columns, with action buttons kept outside the scrollable
  content. Unpack files has an independent, shorter default window size.
- Local file publication on mounted volumes without exclusive-rename support,
  including FSKit exFAT. Capability checks select one-pass copying into an exclusively
  created destination, avoiding a second full write after progress reaches 100%.
  Overwrites retain staged replacement safety; existing or concurrently created
  destination files remain protected by the conflict policy.
- Publication and cancellation cleanup compare paths against live file descriptors
  instead of identity snapshots taken before writing, and leave replacements untouched.
- Native writes synchronize in 8 MiB intervals. Actual filesystem synchronization
  uses a longer, bounded timeout instead of the short transfer-silence deadline,
  preventing premature timeout errors during slow external-drive flushes.

### Maintenance and documentation

- Added regression coverage for concurrent operation windows, independent controls,
  dialog geometry, archive layouts, publication races, cancellation and sync deadlines.
- Added opt-in external-volume tests using application timeout wrappers. Confirmed
  concurrent 717 MiB copying and 16 MiB moving, directory refresh during the large
  copy, overwrite retry and full content comparisons on an actual exFAT volume.
- Stabilized access-time test fixtures before measurement and checked each metadata
  operation separately. Cross-snapshot listing comparisons allow access-time values
  to change while retaining other fields and timestamp-presence checks; dedicated
  local timestamp tests continue to check exact values.
- Updated administrator lifecycle test expectations to the current status messages,
  and refreshed README and project documentation for the final behavior.

## 1.0.6 - 2026-12-10

### Added

- **RClone sync** in Commands, immediately after Synchronize directories, and the
  `cm_rclonesync` internal command. Also available through the Command Palette,
  User Commands, Start menu, button bars and assignable shortcuts.
- Selected-entry synchronization through a configured rclone executable: selected
  folders use `sync` and selected files use `copyto`, targeting the opposite panel's
  folder. Folder sync mirrors its destination, including deleting extra non-excluded
  files; unselected sibling folders remain untouched. Supports local folders and
  mounted disks/shares, with a two-second modification-time tolerance and empty-folder
  creation.
- **rclone executable path** and global **rclone exclusions** in Settings > Programs.
  Exclusions accept one rclone pattern per row and default to empty, with no fixed
  exclusions. Missing, invalid or non-rclone executable paths show a warning before
  starting a transfer.
- A Copy-style rclone progress window with Pause/Resume, Background and Cancel.
  Shows the selected entry's name separately from the active child file, selected-entry
  position, completed/total copies for that entry, bytes, checks, deletions, errors,
  speed and elapsed time. Copy totals update as rclone scans; counters reset for each
  selected entry. Long names are shortened in the middle and expose their full text
  in a tooltip.
- **Clean macOS metadata after sync** below rclone exclusions. This checkbox is off
  by default; enabling it runs `dot_clean` in selected destination folders after
  successful transfers. When disabled, the cleanup phase and its extra directory
  scan are skipped. Apply/OK saves the preference for new sync operations.

### Fixed

- Local Move overwrites now preserve the existing destination file's Created time,
  including files inside merged directories, independently of the timestamp/permission
  preservation option. They use Copy's staged replacement flow; creation-time failures
  or cancellation before publication retain both original files. Moves into unused
  names retain the fast rename path.
- rclone progress updates are delivered after throttling even when no further output
  arrives, keeping isolated statistics updates visible promptly.

### Maintenance and documentation

- Added regression coverage for move creation times, rclone settings and persistence,
  command routing, selected-entry scope, exclusions, progress counters and identity,
  process pause/resume/cancellation, and optional metadata cleanup. Verified transfers
  with an installed rclone executable.
- Updated README and project documentation with rclone configuration, synchronization
  behavior, progress controls, metadata cleanup and local-folder limitations.

## 1.0.5 - 2026-12-10

### Added

- Native macOS checkmarks for stateful menu items, including file-list views, sorting,
  hidden files, file filters, the ignore list, folder trees, branch view, terminal
  view/maximization, button-bar visibility and automatic column sets. Panel-specific
  marks follow the active panel and update after shortcuts and settings changes.
- Saved custom column sets directly below Full view, Brief view and Thumbnails in the
  View menu, in their configured order. Selecting a set applies it to the active panel;
  the current set is marked. Creating, renaming, reordering or deleting sets updates
  the menu without restarting. The existing Column sets... entry opens the editor.
- **Size format** below DateTime format in Settings > Appearance > Columns, with
  three radio options: the existing 1024-based scaling, 1000-based scaling using the
  same B/KiB/MiB/GiB/TiB labels, and exact bytes without a unit. Bytes only groups digits
  with dots, such as `4.194.304.000`, without rounding or losing integer precision.
  Apply/OK updates Size and Packed size columns in both panels and custom column sets,
  including already calculated folder sizes. The 1024-based format remains the default;
  sorting and existing column widths are preserved.

### Fixed

- Returning from the embedded terminal to the file list now refreshes that panel when
  its folder has not changed. Files copied into the folder by Finder while the terminal
  was visible appear without a manual Refresh, independently of watcher and focus-refresh
  settings. Surviving selections and the cursor entry are retained. Following the shell
  to another folder already reads that folder and does not add a second read.
- Native menu state stays consistent when a selection does not change the application's
  state, including cancelled or failed commands. Checkmarks are retained across menu
  relabeling and rebuilding.

### Maintenance and documentation

- Added regression coverage for terminal-to-file-list refresh, external file changes,
  menu state and active-panel routing, custom-set menu order and lifecycle, size-format
  thresholds and rounding, exact byte grouping, persistence and live application.
- Expanded README with column-set creation and editing, manual and automatic selection,
  folder masks and rule priority, applying one set everywhere, field behavior, limits,
  native menu state indicators and the three size formats.

## 1.0.4 - 2026-12-09

### Added

- **Case Insensitive (with hyphens and apostrophes)** in Settings > Folders >
  Sort names. Retains the existing case/accent folding while comparing hyphens and
  apostrophes as punctuation, placing all `rc-...` folders before `rcommander`.
- **Alphabetical** name sorting with Turkish letter positions and the `I`/`ı` and
  `İ`/`i` case pairs. Composed and decomposed Unicode filenames sort consistently.
  The existing **Sort numbers by their value** option applies to both new orders.

### Changed

- The default name order is now **Case Insensitive (with hyphens and apostrophes)**.
  Existing saved choices are preserved; the new default applies when no valid choice
  is stored. The legacy Total Commander, Byte order and By target options remain available.
- New App Icon

### Fixed

- Alphabetical compares the complete name by letter before using case to break ties,
  uppercase first. Uppercase `İ` stays with lowercase `i`, after the `I`/`ı` group and
  before `j`, instead of appearing above names beginning with lowercase `a`.

### Maintenance and documentation

- Added regression coverage for punctuation, Turkish letters and case pairs, mixed-case
  filenames, Unicode normalization, numeric sorting, legacy choices and schema defaults.
- Updated sorting help, README and project documentation to describe the new orders.

## 1.0.3 - 2026-12-09

### Added

- A root helper for protected local file operations, including file and
  folder creation, copying, moving, renaming, deletion, links and metadata changes.
  Permission failures open a confirmation before requesting macOS administrator authorization
  to start the helper as root.
- Session reuse of the root helper: macOS asks for a password on first use, and
  later approved operations reuse the helper until eCommander exits. Each new operation
  asks for confirmation; **Do this for all protected items in this operation** applies
  only to that operation or queue batch. Passwords are handled by macOS and are not stored.

### Changed

- Authorization waits no longer consume the normal file-access timeout. Cancelling a
  pending authorization stops the operation without opening another file-error question
  or submitting its privileged request afterward.
- Newly created files and folders belong to the requesting user. Protected Trash operations
  move items into that user's private Trash without replacing existing items or falling
  back to permanent deletion. The interface and external editors retain normal user rights.

### Fixed

- A successful deletion through the root helper could be followed by **This file failed** because
  the helper connection did not wait for its reply on macOS. The connection now waits
  for the result and remains available for subsequent operations.
- Local no-replace moves now use an atomic exclusive rename, protecting existing
  destinations when another process creates a conflicting item during the operation.

### Maintenance and documentation

- Added regression coverage for operation-scoped consent, cancellation, helper replies,
  session reuse, file descriptor transfer, literal paths, ownership and Trash collisions.
- Updated README and project documentation with macOS authorization and root helper
  behavior, session lifetime and macOS verification limits.

## 1.0.2 - 2026-12-09

### Added

- Cmd+click toggles file selection in both panels, alongside the existing Ctrl+click
  support. Cmd+Shift+click adds a range to the selection, matching Ctrl+Shift+click.
  These selection gestures do not start a drag.

### Changed

- Find files opens or reopens on the General tab with the **Search for** field focused,
  preserving the previous search text and results.
- Standardized panel and disk-usage refresh labels to **Refresh**.
- Escape now defaults to **Deselect all** through the editable shortcut map, alongside
  Ctrl+NumSubtract. Removed the separate Folders preference and its special handling;
  dialog cancellation, command entry and terminal input retain priority.

### Fixed

- Arrow-key navigation in the Find files **Recent** control now moves through search
  history relative to the current search text instead of repeatedly choosing the first item.

### Maintenance and documentation

- Added regression coverage for Cmd/Ctrl selection toggling, additive ranges, both panels,
  parent-row protection and unchanged plain-click/Shift-click behavior.
- Added a screenshot near the top of README; clicking it opens the full-size image.

## 1.0.1 - 2026-12-09

### Added

- **DateTime format** in Settings > Appearance > Columns, shared by the Modified,
  Created and Accessed columns. The default is `%Y-%m-%d %H:%M:%S`, using local time
  with seconds. Changes apply immediately; invalid formats are rejected, and invalid
  stored values fall back to the default. Increased the default date-column width.
- Live progress bars and percentages in the collapsed background-operation strip.
  Multiple unfinished jobs are combined by bytes, with a file-count fallback and an
  estimate marker while totals are still being counted. Individual progress remains
  available when the strip is expanded.
- APFS copy-on-write acceleration for eligible fresh, unverified local copies of at
  least 1 MiB. Unsupported filesystems, custom source attributes or flags, verification
  and partial-file continuation retain the buffered, resumable copy path.

### Changed

- Overwrite and file-operation error questions are application-modal: background
  windows cannot accept input until the question is answered. Copying/Moving progress
  windows are hidden during the question and restored for foreground operations.
  Compare opens as an interactive child and returns to the unanswered question when closed.
- Tab/Shift+Tab navigates enabled controls and input fields within the active dialog
  or tool window, including Copying/Moving. Overwrite/Retry receives initial focus;
  Enter/Space activates the focused button. Main-panel Tab still switches panels.
- Arrow keys in overwrite/error questions follow button positions, preferring the
  same row or column. Focus stays put at an edge without a directional neighbor;
  text inputs retain their cursor keys, and Tab navigation keeps its reading-order wrap.
- Queue/F2 in the initial Copy/Move dialog automatically opens or raises Queue after
  successful submission. Background/F2/Escape in a running operation only dismisses
  its progress window and lets the operation continue.
- Fully successful operations disappear from Queue automatically. Failed, cancelled
  and partially completed operations remain available for inspection. Queue closes
  once its list is empty and all queued work has succeeded; outstanding or unsuccessful
  work in other lists prevents closure. Manually opening an empty Queue keeps it open.
- Copy staging files now use `.filename.ecpart`; native-copy and archive staging use
  `.filename.job.ecpart`. Only exact temporary paths owned by active writers are hidden,
  including with hidden files enabled. Orphaned `.ecpart` and legacy `.rcpart` files
  remain visible in ordinary file lists for recovery or cleanup. Legacy copy parts
  can be migrated and resumed without replacing an existing new-format part.

### Fixed

- Overwrite questions appearing behind progress windows or retaining keyboard focus
  in another window. Focus traversal is scoped to the active window, preserving
  existing dialog-specific keyboard handling and shortcut recording.
- Queue dropping behind the main window after answering an overwrite/error question
  for a background operation. Focus returns to Queue while it remains open and avoids
  windows that are closing or taking focus away from another application.
- Local overwrites now preserve the existing target's Created time regardless of
  **Keep timestamps and permissions**. That option controls source Modified time and
  permissions; newly created targets retain their own creation time. Applying an older
  Modified time no longer implicitly changes Created time. Preservation failures leave
  the original target intact.
- Native clones now receive normal fresh-copy timestamps and permissions before the
  existing preservation policy is applied. Cancellation received with the final native
  progress report is honored before replacing the old target; cleanup removes only
  the temporary inode created by that copy.

### Removed

- **Dim the files git ignores** and **Git branch in the status line** from Settings >
  Folders, together with their status collection, models and presentation code. Git
  file-change badges and deleted-file counts remain available.

### Maintenance and documentation

- Resolved compiler/Clippy warnings in `rc-text` decoding and `rc-vfs` ZIP-volume handling.
- Expanded regression coverage for date formatting, distinct file timestamps, overwrite
  metadata, modal focus, keyboard navigation, queue lifecycle, temporary-file ownership,
  legacy-part recovery and native-copy safety. Added an opt-in local-copy benchmark.
- Updated README and project documentation for the new settings, keyboard behavior,
  queue and background progress, temporary files, timestamp preservation and APFS copying.

## 1.0.0 - 2026-12-08

### Initial release

eCommander's first major release, developed and maintained by
[ebolax](https://github.com/ebolax). Based on
[rCommander](https://github.com/degoya/rCommander), originally developed by
Alexander Herling / DEGOYA.digital, and distributed under GPL-3.0-or-later.

### Features

- Two-panel file management for macOS on Apple Silicon, with an English interface.
- Tabs, folder trees, thumbnails, Git status, custom column sets and workspaces.
- Local and remote file operations over SFTP, FTP and FTPS, with queues, transfer masks,
  conflict handling and copy verification.
- SSH connection management, encrypted credential storage, and embedded local and SSH terminals.
- Archive browsing, packing and extraction, including optional encryption and numbered volumes
  for supported formats. RAR creation uses a separately configured executable.
- File search, duplicate detection, directory synchronization, built-in content comparison,
  checksums and multi-rename.
- Configurable shortcuts, internal commands, User Commands, Start menu entries and button bars.
- External viewer and editor integration, with watched local copies for remote editing.
- Native macOS context menus with Open With, Finder reveal, Get Info, Quick Look, Share
  and Services for eligible local items.
- macOS file icons, file clipboard integration, native drag and drop, application pickers
  and a native theme color panel.
- Copy and Move protection when both panels show the same folder on the same backend.
- Command-line/file-list focus switching that preserves the command draft.

### Documentation

- English README covering installation and build instructions, macOS integrations,
  working behavior and current limitations.
- Complete internal-command catalogue and Start menu Program parameter reference.
- Gatekeeper first-launch instructions and an app-specific quarantine-removal command.
