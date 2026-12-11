# eCommander architecture

Reviewed 2026-12-06. macOS Apple Silicon (`aarch64-apple-darwin`) only; Rust 2024 with pinned Rust 1.100.0. Iced 0.14 app package/binary: `ecommander`, directory `crates/rcommander`. English only. Current manifests/source override historical comments.

## Workspace responsibilities

| Crate | Responsibility |
|---|---|
| `ecommander` (`rcommander/`) | Iced windows, views, dialogs, i18n, themes and macOS bridges |
| `rc-engine` | GUI-independent state, panels/sessions, commands, settings and backend/persistence coordination |
| `rc-vfs` | Paths, entries and local/archive/device backend interfaces |
| `rc-ops` | Queued file operations, conflicts, cancellation, verification, archive pack/extract/update |
| `rc-remote` | FTP/FTPS/SFTP, SSH/agents, trust and login scripts |
| `rc-term` / `rc-term-widget` | Local/SSH terminals, shell/folder synchronization and Iced terminal rendering |
| `rc-db` / `rc-vault` | SQLite/settings/per-table JSON; encrypted secrets, locking/rekey |
| `rc-rename` / `rc-checksum` | Rename preview/execution/undo; checksums and split/combine over VFS |
| `rc-text` / `rc-recover` | Streaming decoding; lock/panic recovery |
| `rc-cert` | Standalone certificate/key parser, not an app/engine dependency |

Lower crates do not depend on the engine. Keep filesystem operations below the app and store access inside `rc-db`.

## Event flow and source map

1. `rcommander/src/main.rs`, `portable.rs` and `app/startup.rs` choose the data location, open stores, restore state and start Iced's daemon.
2. Input, native callbacks and async results become `Message`s. `App::apply` / `app/intercepts.rs` route them and return `Vec<Effect>`.
3. `app/effects.rs`, `message.rs` and `subscription.rs` execute effects and serialize engine jobs; cursor moves can coalesce. `Engine::dispatch` returns outcomes and publishes `EngineEvent`s, consumed as `Message::Engine`.
4. App `Pane`s hold snapshots plus scrolling/presentation state, including synthetic `..`. UI-owned dialogs gather input before dispatching/submitting operations; queue events drive progress, conflicts and refresh.
5. Native progress windows use `DialogWindow::Progress(progress_id)` and per-window widget
   scopes; `file_ops/jobs.rs` carries a stable identity across batch members. Modeless progress
   does not block panel commands. Existing AT_ONCE operations run independently of scheduled
   queue lanes; conflict/error questions retain the application-modal barrier.


Paths below are relative to `crates/` unless noted; app paths are under `rcommander/src/`.

| Area | Entry points |
|---|---|
| Command catalogue/dispatch | `rc-engine/src/registry.rs::command_groups!`, `registry/<group>.rs`, `dispatch/arms/<group>.rs`, `registry_samples*.rs` |
| Engine state/events | `rc-engine/src/{lib,state,event,dispatch}.rs`; app `app/events.rs` |
| Keyboard/Escape | `rc-engine/keymap/default.json`, `rc-engine/src/keymap/{edit,overrides,internal_keys}.rs`; app `keymap.rs`, `app/keys.rs::run_bound` |
| Internal commands | `rc-engine/src/user_commands/{model,run,tc_names}.rs`; app `app/internal_command.rs`, `app/user_commands/update.rs` |
| Program authorization | `rc-engine/src/user_commands/{launch,elevation}.rs`; shared app `app/user_commands/view/command.rs`; command-line `commands/elevate.rs` |
| Selection | `rc-engine/src/commands/selection.rs`, shared `State::remembered_selection` in `lib.rs` |
| File filters/ignore list | `rc-engine/src/file_filter.rs`, `commands/{file_filters,panel_list_settings}.rs`, `settings/schema/panel_lists.rs`; app `app/cmdline/view.rs` |
| Copy/Move masks | App `app/file_ops/{dialog,view,mask_history}.rs`, `app/mru.rs::TRANSFER_MASKS` (15 saved entries); `rc-ops/src/job.rs::JobOptions::file_mask`, `mask.rs::Mask::matches_transfer`, `walk.rs`; rename safeguards in `fast_move.rs`, `copy_dirs.rs` and `runner.rs` |
| Local copy acceleration | `rc-ops/src/system_copy.rs` selects fresh, unverified local files >=1 MiB; `rc-vfs/src/local/system_copy.rs` normalizes clone metadata and cleans only owned output. Private `system_copy/native.rs` isolates the reason-scoped unsafe `fclonefileat`/xattr boundary. Unsupported/custom-metadata sources retain the resumable stream. Staged publication remains in `rc-ops/src/staging.rs`; no old-target creation-time transfer is applied |
| Destination ownership | Queue-local `target_write.rs::TargetWrites` leases destinations before conflict checks. Copy/Move and extraction hold a per-file lease through publication and move cleanup; Pack groups lease their declared output, and rclone entries/whole-directory fast moves use file/subtree leases. Waiters publish `Progress::waiting_for_target` without opening a question or changing queue lists. Overlapping requests use FIFO eligibility, independent paths proceed, and paused/cancelled waiters yield. Local existing parent aliases are canonicalized when accessible; path normalization and backend case rules form the key. RAII releases waiting/active leases. |
| Local file publication | `rc-vfs/src/local/volume.rs` reads Darwin volume capabilities. For fresh local files on a volume known to lack exclusive rename, `rc-ops/src/publication.rs` selects one-pass CreateNew copying through `Vfs::copy_file_direct`. The native helper supports pause/cancel, optional read-back verification, 8 MiB flush intervals and descriptor-owned cleanup. CopyWatch identifies real sync waits so TimeoutFs uses its finite long deadline rather than treating them as stalled transfer bytes. Overwrites use the same native writer into a unique stage before normal settlement. Unknown volumes keep staged exclusive rename and `Vfs::publish_no_replace` compatibility fallback. APFS publication remains unchanged; creation timestamps follow filesystem copy/rename behavior. |
| rclone Sync | Engine `commands/rclone.rs` snapshots panels and Programs settings; `registry/ops.rs` registers `rclone.sync` / `cm_rclonesync`. `rc-ops/src/rclone{.rs,/}` validates local placement, runs shell-free children with JSON stats and handles process groups/cleanup. App `file_ops/rclone_view.rs` supplies the progress body inside the standard tracked-job window/queue lifecycle. Exclusions use rclone syntax independently of panel/Copy masks. |
| Inline rename | App `app/file_ops.rs`, `file_ops/dialog.rs::InlineRename`, `file_ops/window.rs::focus_task`, `file_ops/view.rs::rename_editor` |
| Transient status | App `app/status_bar.rs::{show_info,expire_info,info_subscription}`, `app/subscription.rs`, `Message::InfoExpired` |
| Archive UI/operations | App `app/archive_ops/{mod,add,password,view}.rs`; engine `registry/archive_ops.rs`, `commands/archive_ops.rs`; ops `job.rs`, `extract/`, `pack/`, `update/` |
| Content comparison | Engine `commands/compare_edit.rs` announces file pairs for the built-in diff window in app `app/compare.rs`; overwrite-conflict and sync-row comparisons use the same route. External compare-program settings and process launching are removed |
| RAR reading | `rc-vfs/src/archive/rar_format.rs`: RAR4/RAR5 over seekable VFS sources, bounded entry pipe, shared safety budget, password errors and native volume attachment; no external unpacker; creation is a separate configured writer |
| RAR creation | Engine `commands/rar_command.rs` resolves Programs `archive.rar_command` per invocation; task-only setup reaches `rc-ops/src/pack/{rar,rar_output}.rs`. Private VFS staging, shell-free execution, process-group pause/cancel, stdin-only passwords and native RAR volume names |
| Archive volumes | `rc-ops/src/pack/{volume_writer,volumes}.rs` write seekable staged ZIP/7z parts; publication also handles native RAR parts/single files and rolls back complete sets; `rc-vfs/src/archive/{volumes,zip_volumes,cache}.rs` discover parts on the original backend, concatenate streams, normalize native ZIP disk/ZIP64 offsets and validate cached part metadata |
| Direct gzip output | `rc-ops/src/pack/gzip.rs`: a single-file gzip stream through the existing pack feed and temporary placement; no TAR container or directory recursion; multiple files use separate outputs |
| Pack encryption | App `archive_ops/pack_edit.rs` validates optional password confirmation; engine `archive.pack` has an ephemeral `password` command field, passed to `Queue::submit_with_pack_tools` in task setup rather than serialized settings; ZIP AES-256, 7z content/header encryption and RAR header/content encryption through stdin (never argv) |
| Menus/toolbars | App `app/palette/menu_bar{.rs,/spec.rs}`, `palette/reach.json`, `context_menu{.rs,/menu.rs,/view.rs}`, `button_bar/`; `rc-db/src/button_bars.rs` |
| Settings/shortcuts | `rc-engine/src/settings/schema/`; app `app/settings/{page,tabs,draft,save,apply,view,shortcuts,shortcuts_view}.rs`, `shortcuts/internal.rs` |
| Panels/images | App `app/{panel,file_list,icons,thumbnails}.rs` and submodules; `platform/file_icons.rs` |
| File inspection | `rc-engine/src/file_content/`, `commands/{file_read,file_ops}.rs`, `remote_edit/` |
| Tests | Adjacent `*_tests.rs`, app `app/harness.rs`, `rcommander/tests/repo_lints/`, `rc-engine/tests/live/` |

## Command and UI routing

`tc_names::TC_NAMES` is a sorted, case-insensitive alias map. Internal actions split comma-separated rows; `CommandRef.params` belongs to Program actions and is ignored for Internal actions. Adding an alias does not automatically add dispatch/selector/shortcut support.

| Action | Alias | Registry ID / destination |
|---|---|---|
| Shell Execute | `cm_shellexecute` | `file.shell_execute`, cursor entry handed to macOS; application bundles launch |
| External Terminal | `cm_externalterminal` | `terminal.external`, active local panel folder |
| Pack | `cm_packfiles` | `archive.pack`, opposite panel |
| Unpack | `cm_unpackfiles` | `archive.extract`, opposite panel |
| Pack Here | `cm_packfileshere` | `archive.pack_here`, active panel |
| Unpack Here | `cm_unpackfileshere` | `archive.extract_here`, active panel |
| Save Selection | `cm_saveselection` | `panel.save_selection`, shared name set |
| Restore Selection | `cm_restoreselection` | `panel.restore_selection`, target/active panel |
| Compare Directories | `cm_comparedirs` | `compare.select_differences`, both panels; standard Shift+F2 |

- `App::run_bound` intercepts UI pack/extract calls without a target and the Here actions. Dialogs retain `target_panel` and submit ordinary pack/extract operations through `Effect::Ops`; the engine resolves destination paths against that panel's backend. Explicit engine operations can enqueue directly.
- Toolbar direct/overflow/sub-bar selection/archive actions use `run_bound`; programs/multi-row commands use engine execution. Internal archive rows publish `WindowRow`; app `user_commands/update.rs` opens their dialogs. The event has no panel/completion token, so UI delivery uses the then-active panel and does not pause internal sequences.
- Execute Internal Command has separate routing in `app/internal_command.rs`: Here actions, Save/Restore Selection and Compare Directories have explicit handling independent of assigned shortcuts. Engine internal execution resolves no-default-key Save Selection as well as standard keymap and toolbar-toggle rows. Compare Directories uses the existing alias/command, not a new registry ID.
- Entry context menus use Here aliases for native and drawn choices. Right-click activates the target panel and adjusts selection/cursor; background menus omit archive actions.
- File archive order is Pack, Pack Here, Unpack, Unpack Here. Mark places Save Selection immediately before Restore Selection. Edit Comment, Test Archives and selection file/clipboard import/export are removed. File comment reading, display, columns and sorting are removed as well. Commands > Load list file, `panel.load_list` and their reader/picker routing are removed. `commands/panel_list_settings.rs` retains shared ignore-list settings; search-result flat views remain.
- Mark places Copy names immediately before Copy names with path. `palette.rs` adds `copy_names` as `Action::Bound(Command::CopyNames { format: Names, .. })`; `run_bound` reaches the same properties/clipboard operation as context-menu Copy name. This app palette row is not a new engine command or default key.

Save/Restore Selection is ephemeral engine state shared across panels/tabs: exact entry names only, with no directory/backend identity. Restore replaces the target selection with current matching entries when the record is nonempty; an empty record is a no-op. Saving empty clears the record. Implicit-source file operations can snapshot nonempty selections into the same record. No per-panel selection memory remains.

`rc-db::DEFAULT_BUTTON_BAR_ROWS` is the single toolbar seed, also consumed by engine `default_bar.rs`. Default archive actions are Here variants. Compare directories (`compare.select_differences`) follows Synchronize folders and uses the `branch_compare` glyph (`Icon::Compare`). After JSON adoption, `refresh_default` upgrades only id 1 named Default matching an exact historical seed; customized/renamed/other bars stay intact. Never edit migration 0033. Explicit stored icons override glyph mappings.

## Settings and shortcut editing

All panels, tabs and local/SSH terminals use the application theme. Connection-specific theme rendering, the Appearance switch and connection-form theme pickers are removed. Legacy connection theme columns remain for storage compatibility and do not affect rendering.

View > Programs and its Ctrl+F11 filter are removed. File filters retain All and Mask; legacy stored program-only filters fall back to All. Settings > Programs still owns external tool configuration.

Engine schema pages: Appearance, Folders, Terminal, Programs, Transfers, Keyboard. App pages also include Shortcuts, Host Keys and Retention. Appearance tabs: Window, Fonts, Themes, Lists, Columns, Thumbnails. Keyboard has `Tab::Keys`; Shortcuts has `Tab::Shortcuts` on its own `Page::Shortcuts`.

`shortcuts.rs` owns draft keymap edits, recording, conflicts and keyboard handling. `shortcuts/internal.rs` resolves known aliases/assignable row names and feeds that recorder. Engine `keymap/internal_keys.rs` builds no-default-key Save Selection, Here and toolbar-toggle bindings; standard templates preserve parameters/context. Every listed command and window-action shortcut is editable, including Tab and Escape. Command and window rows share chord replacement/removal/reset and persisted overrides. The recorder accepts Escape; its Cancel recording button stops capture. Removing every key retains a menu/palette action. Contextual dialog controls, text editing and terminal input keep priority. OK/Apply stores `keys.overrides` through `keymap.set`; app `settings/apply.rs` installs changes live. User Command/Start menu/Workspace Add Key routes select the standalone Shortcuts page and preselect the target.

| Folders setting | Default | Runtime owner |
|---|---|---|
| `selection.include_folders` | true | Engine mask selection and Compare Directories; explicit stored false is preserved |

Escape defaults to `panel.deselect_all` in the standard keymap, alongside Ctrl+NumSubtract. Normal shortcut editing, removal and persisted overrides control it; there is no separate Escape preference or fallback. Prompt, I/O/count cancellation, command-line/search, dialog and terminal input routing retain priority.

Name sorting lives in `rc-engine/src/sort.rs` and `sort/{ascii,fold,alphabetical}.rs`.
`settings/schema/sort.rs` registers the Folders choices; unset/invalid `sort.names` defaults
to `with_punctuation`. The legacy `windows` order still ignores hyphens/apostrophes until
tie-breaking; the default compares them as punctuation with the existing case/accent folding.
`alphabetical` compares NFC-normalized letter identities with Turkish I/dotless-i and
dotted-I/i pairs and alphabetic positions; case only breaks whole-name ties, uppercase first.
Both preserve the independent numeric-value switch. Stored legacy choices remain unchanged. `commands/view.rs::name_order_changed` refreshes both
panels and clears cached trees when either sorting setting changes.

## UI state with timers or text selection

- Status messages: `App::show_info` replaces `info` and sets a five-second `Instant` deadline. `subscription.rs` includes a one-shot subscription keyed by that deadline; `Message::InfoExpired` clears only the matching message. Identical replacements restart timing. Startup `notice` and right-side indicators are separate; producers must not assign `info` directly.
- Inline rename: `InlineRename` keeps original/draft text, row/panel identity, selection offsets and a three-phase selection state. Open selects all; repeat Rename actions cycle full name → stem → extension over the current draft's last dot. Dotless text always selects all. `file_ops_intercept` recognizes assigned rename bindings even as captured keys; `open_file_dialog` cycles an existing editor instead of reopening it. `focus_task` focuses the field and applies `select_range`. Submit still validates and creates the existing move operation; multi-selection rename-mask dialogs are unchanged.
- File-filter persistence: `FileFilter` retains All and Mask. `from_stored` falls back to All for removed program-only filters; Ctrl+F11, its keymap row and `filters.programs` schema are removed. Saved mask filters, ignore lists and Settings > Programs remain.

## Persistence

Data folder: `~/Library/Application Support/eCommander`; app bundle ID: `org.ebolax.ecommander` (casing differs intentionally). `rc-db/src/{lib,location,settings,json_store,migrate,private_file,retention,copy}.rs` own storage.

| Store | Contents |
|---|---|
| `ecommander.json` | Settings only; startup load, live supported UI edits, manual edits require restart, no watcher |
| Per-table JSON | `themes`, `button_bars`, `column_sets`, `workspaces`, `tabs`, `dir_history`, `dir_frequent`, `hotlist`, `known_hosts`, `revoked_host_keys`, `tls_certificates`, `user_commands`, `start_menu_items` |
| `ecommander.db` | Connections/credentials/session preferences/forwards, vault metadata, queues/transfer jobs, login scripts/secrets, rename/error logs and legacy settings-adoption marker |

`JsonStore` owns caching and atomic private-file writes. Table modules own validation/order. JSON envelopes contain version, rows and next-id state; malformed files move to `.rejected`. Separate table writes are not a multi-table transaction.

Pinned SQL migrations precede `migrate::cross_over`, which adopts legacy rows into JSON before dropping moved SQLite tables children-first. Respect existing JSON; never put those drops in SQL migrations. Older builds cannot reopen adopted data. Retention includes file-backed tables. `Db::copy_data_to` is internal copying, not user-facing backup/restore. macOS portable mode is refused.

## macOS integrations

Settings > Terminal exposes `terminal.external_app` as an application path with a native `.app` picker (`platform/application_picker.rs`, on Iced `window::run`). `commands/external_terminal.rs` reads it on each invocation and passes the local panel folder to `/usr/bin/open -a <app> -- <folder>` without shell interpolation. Empty/unset uses `/System/Applications/Utilities/Terminal.app`. Nonlocal backends are rejected. The selected application must support opening folders. The alias, palette, internal selector, user commands, toolbars and assigned shortcuts share engine dispatch; no default shortcut is added.

- Window/menu/drag/Quick Look bridges use `objc2`, Foundation/AppKit and Iced `window::run` on the event-loop thread. Retain callback targets; do not replace winit delegates/views. `muda` owns the menu bar; title-bar double-click zoom is `app/zoom_strip.rs`. Cmd is Meta; Option+letters remain character input.
- `platform/shell_menu/` supplies Open With, Finder reveal/Get Info, Quick Look, Share and Services for eligible local selections (at most 500 entries), with drawn fallback. Service pasteboards do not replace the general clipboard.
- `shell_menu/quick_look.rs` uses shared `QLPreviewPanel`, retained responder/URLs and a restored responder chain. Begin/end control callbacks set/clear its unretained data source; `ACTIVE` retains the scope beyond menu tracking. It needs a usable key/main window. Live preview remains unverified; no remote/archive preview or Quick Look thumbnail generator exists.
- `platform/clipboard_files.rs` owns file/Service pasteboards; own file paths and cut intent are retained by native pasteboard ownership generation. Own pastes skip redundant AppKit URL imports; changed ownership uses arboard and invalidates cut intent. `platform/drag_out/native.rs` retains the drag source, URL items and compatibility payloads. `app/drag/dropped.rs::Origin` distinguishes drop/paste: same-folder copy-paste duplicates, same-folder drop does nothing.
- `app/icons/` runs a bounded visible-row worker with a 1,024-entry LRU. `platform/file_icons.rs` keeps AppKit objects on that worker and returns owned straight 32x32 RGBA for 16-point icons. Local requests use real paths; remote/archive requests use types. Generic/Off modes remain. App-decoded thumbnails are separate.
- F3/configured viewer, Alt+F3/default app, read-only archive temporary copies and remote watched write-back live in engine/app file-opening paths. Iced defaults and `web-colors` stay disabled for native rendering; typography helpers do not replace terminal fonts.
- `rc-term/src/{shell_paths,cwd_sync,osc,shells,integration}.rs` and `local_pty/` own terminal integration; shutdown escalates SIGHUP to SIGTERM to SIGKILL. File/folder dialogs and image-clipboard reading are stubs; the device hub exposes no portable devices.

Local operation authorization lives in `rc-vfs/src/privileged{.rs,/}`. The GUI enables it
after startup and handles `Prompt`s through `platform/admin.rs` using an AppKit modal alert
on `window::run`. Only local permission failures within an engine command or queue operation
can request escalation. Queue batches share ephemeral consent; later operations start fresh.
`TimeoutFs` suspends its I/O deadline during authorization while retaining cancellation.

The first approved retry starts the same binary's hidden `--privileged-file-helper` mode
as root through macOS administrator authorization. The authorizing administrator account
is distinct from the root user running the helper. The helper enters before GUI/database
initialization, accepts only typed filesystem requests, validates absolute paths, and exits
on connection EOF.
A private Unix socket authenticates the user/PID on the helper side and root credentials on
the GUI side. Open file descriptors pass over SCM_RIGHTS; transfer streams, staging,
conflicts, metadata and progress remain in the ordinary operation pipeline. Helper requests
are serialized, never replayed after disconnect, and cancelled callers cannot submit work
after waiting for authorization. Shutdown closes the socket without waiting for a UI prompt.
The helper creates files/folders for the invoking user, uses atomic exclusive renames, and
never follows final symlinks when opening privileged files. Protected Trash fallback only
renames into the user's private Trash; it does not fall back to permanent deletion or copy
across volumes. This does not grant external editors or bypass SIP/privacy enforcement.

Theme colors use `platform/colour_picker.rs`: an independent modal `NSColorPanel`
opened on the event-loop thread via `window::run`, initially in wheel mode. Native
buttons/delegate stay retained until completion, close/Escape cancel, and accepted
colors are converted to sRGB bytes. `settings/themes_page/editor_view.rs` makes
swatches clickable and uses the existing `editor.rs` Pick/Picked draft flow. The
shared-panel and winit delegates are left alone.

## Build and assets

The root `[patch.crates-io]` routes legacy `block` 0.1.6 consumers in wgpu 27/metal to
`vendor/block`. It fixes the uninhabited extern static without changing the graphics stack;
`vendor/block/PATCH.md` records the source, production changes, tests and removal condition.

Use `scripts/cargo.sh` for compiling commands and format edited files only; see `AGENTS.md` for checks and release restrictions. The wrapper needs `flock` for serialization; dev incremental compilation is disabled.

Brand image: `crates/rcommander/resources/brand/eCommander-icon.png`, embedded by `app/settings/logo.rs`. `scripts/package-macos.sh` uses `scripts/lib/icns.py` and stages/ad-hoc signs `.app` bundles under `artifacts/macos/`; no zip/notarization. Version updates use `scripts/set-version.sh`. No release build or package without a request.
