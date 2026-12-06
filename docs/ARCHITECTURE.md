# eCommander architecture

Rust 2024 workspace; Rust 1.100.0 is pinned in `rust-toolchain.toml`. Iced 0.14 app package/binary: `ecommander`, directory `crates/rcommander`. Supported target: `aarch64-apple-darwin` only. Source/manifests override historical comments.

## Workspace ownership

| Crate | Responsibility |
|---|---|
| `ecommander` (`rcommander/`) | Iced windows, views, dialogs, i18n, themes and native macOS bridges |
| `rc-engine` | GUI-independent state, panels/sessions, registry/dispatch, settings, backend and persistence coordination |
| `rc-vfs` / `rc-ops` | Paths/entries and local/archive/device backends; queued file operations, conflicts, cancellation, verification |
| `rc-remote` | FTP/FTPS/SFTP, SSH/agents, trust and login scripts |
| `rc-term` / `rc-term-widget` | PTYs/SSH terminals and shell/folder synchronization; Iced terminal rendering |
| `rc-db` / `rc-vault` | SQLite and per-table JSON persistence; encryption, lock/rekey (vault uses DB) |
| `rc-rename` / `rc-checksum` | Rename preview/execution/undo; checksums and split/combine over VFS |
| `rc-text` / `rc-recover` | Streaming decoding; shared lock/panic recovery |
| `rc-cert` | Standalone certificate/key parser, not linked by app/engine |

Lower crates do not depend on the engine. File operations stay below the app. Check manifests for exact dependencies; removed MCP/plugin subsystems may still appear in stale comments.

## Event flow and source map

1. `rcommander/src/main.rs` parses the minimal CLI, chooses data location through `portable.rs`, and runs the app. `app/startup.rs` opens stores, restores state and starts Iced's daemon.
2. Input, native callbacks and async results become `Message`s. `App::apply` / `app/intercepts.rs` route UI work and return `Vec<Effect>`.
3. `app/effects.rs`, `app/message.rs` and `app/subscription.rs` execute effects and serialize engine jobs; cursor moves can coalesce. `Engine::dispatch` returns outcomes and publishes `EngineEvent`s, fed back as `Message::Engine`.
4. `Pane`s hold UI snapshots plus scrolling/presentation state, including the synthetic `..` row. Confirmed archive dialogs submit `Effect::Ops` and use normal queue progress/conflict/refresh handling.

Paths below are relative to `crates/` unless stated otherwise.

| Area | Entry points |
|---|---|
| Commands | `rc-engine/src/registry.rs::command_groups!`, `registry/<group>.rs`, `dispatch/arms/<group>.rs`, `registry_samples*.rs` |
| State/events | `rc-engine/src/{state,dispatch,event}.rs`; app `app/events.rs` |
| Keyboard/UI routing | `rc-engine/keymap/default.json`, `rc-engine/src/keymap/`; app `src/keymap.rs`, `app/keys.rs::run_bound` |
| Internal commands | `rc-engine/src/user_commands/{model,run,tc_names}.rs`; app `app/internal_command.rs`, `app/user_commands/update.rs` |
| Archive actions | `rc-engine/src/registry/archive_ops.rs`, `commands/archive_ops.rs`; app `app/archive_ops/{mod,add,password,view}.rs` |
| Toolbars | `rc-db/src/button_bars.rs`; `rc-engine/src/button_bars/`; app `app/button_bar/{activate,menu,view,glyphs}.rs` |
| Menus | App `app/context_menu{.rs,/menu.rs,/view.rs}`, `app/palette/menu_bar{.rs,/spec.rs}`, `app/palette/reach.json` |
| Settings | `rc-engine/src/settings/schema/`; app `app/settings/{page,tabs,draft,save,apply,view}.rs` |
| Panels/images | App `app/{panel,file_list,icons,thumbnails}.rs` and submodules; `platform/file_icons.rs` |
| File inspection/viewing | `rc-engine/src/file_content/`, `commands/{file_read,file_ops}.rs`, `remote_edit/` |
| Native bridges | App `platform/{mod,clipboard_files,file_icons,drag_out,shell_menu,menu_bar}.rs` and submodules |
| Tests | Adjacent `*_tests.rs`, app `app/harness.rs`, `rcommander/tests/repo_lints/`, `rc-engine/tests/live/` |

Engine settings pages: Appearance, Folders, Terminal, Programs, Transfers, Keyboard. App `Page::ALL` also has Shortcuts, Host Keys and Retention. Appearance tabs: Window, Fonts, Themes, Lists, Columns, Thumbnails; no Viewer tab. `settings/schema/layout.rs` owns row-height padding. English strings compile from `rcommander/locales/en.json`.

## Commands, archive dialogs and menus

| Internal alias | Registry ID | Default target |
|---|---|---|
| `cm_packfiles` | `archive.pack` | Opposite panel |
| `cm_unpackfiles` | `archive.extract` | Opposite panel |
| `cm_packfileshere` | `archive.pack_here` | Active panel |
| `cm_unpackfileshere` | `archive.extract_here` | Active panel |

- Ordinary pack/extract commands are executable operations. `App::run_bound` intercepts those without a target to open the options dialog. Here variants are `GuiOnly` dialog actions: engine dispatch publishes `WindowRow`; direct app routing opens the same dialogs.
- `app/archive_ops/mod.rs` fixes the selection/cursor sources, chooses the destination, and retains its `target_panel`. Confirmation submits ordinary `ArchivePack`/`ArchiveExtract` commands with that panel and the edited path. `commands/archive_ops.rs` resolves the path/backend against `target_panel`, defaulting to the opposite panel when omitted. Operations still run through `rc-ops`.
- Toolbar `activate.rs` sends recognized single-row selection/archive actions (including TC aliases) through `run_bound`, for direct, overflow and sub-bar picks. Programs and multi-row actions use engine execution. The engine's internal archive resolver emits `WindowRow`; app `user_commands/update.rs` handles the four archive IDs without requiring a shortcut.
- Commands → Execute Internal Command has its own routing in `internal_command.rs`; bound commands use `run_bound`, and Here actions have explicit handling because they have no default key. Keep this path aligned when adding UI-owned commands.
- Context-menu `menu.rs` adds `Choice::Internal` aliases for Pack Here/Unpack Here on entry selections, not folder-background targets. `context_menu.rs` resolves aliases through `tc_names::row_of` and the app's `window_row`. Native menu indices and drawn picks use the same choices. Right-click setup activates the panel and adjusts selection/cursor first.
- `WindowRow` has a name but no panel or dialog-completion token. UI handling uses the active panel at event delivery; internal sequence execution does not wait for a published dialog to finish. Program parameters/placeholders are separate: Internal actions split command names on commas and ignore `CommandRef.params`.

`app/palette/menu_bar/spec.rs::MENUS` owns menu order. The File archive group is Pack → Pack Here → Unpack → Unpack Here → Test archives. `palette/reach.json` registers both Here actions for the palette; labels use `keys.*` / `menubar.*` catalogue keys.

`rc-db::DEFAULT_BUTTON_BAR_ROWS` is the single toolbar seed, consumed by engine `default_bar.rs`. Default archive buttons use Here actions. `Db::open` runs `refresh_default` after JSON adoption; only id 1 named `Default` matching the exact migration-0033, `PRE_SELECTION_ROWS` or `PRE_HERE_ROWS` seed is refreshed. Customized/renamed/other bars remain intact; applied migrations are unchanged.

View order: Full → Brief → Thumbnails. Selection order: Select All → Unselect All → Select Group → Unselect Group → Invert Selection. An explicit stored icon overrides command glyphs. `glyphs.rs` maps both archive variants to the existing Pack/Unpack icons; selection collection symbols are `select_all_on`, `select_all_off`, `checkbox_checked`, `checkbox_unchecked`, `note`. Thumbnails uses `image_multiple`. Small action and collection fonts remain separate (`theme/icon.rs`, `theme/symbols.rs`).

## Persistence

Default data folder: `~/Library/Application Support/com.ebolax.eCommander`; bundle ID: `com.ebolax.ecommander` (preserve casing). `rc-db` alone owns store access/caches: `lib.rs`, `settings.rs`, `json_store.rs`, `migrate.rs`, `private_file.rs`, `retention.rs`, `copy.rs`.

| Store | Contents |
|---|---|
| `ecommander.json` | Settings, loaded at startup; supported UI edits apply live, manual edits require restart; no watcher |
| Per-table JSON | `themes`, `button_bars`, `column_sets`, `workspaces`, `tabs`, `dir_history`, `dir_frequent`, `hotlist`, `known_hosts`, `revoked_host_keys`, `tls_certificates`, `user_commands`, `start_menu_items` (each `.json`) |
| `ecommander.db` | Connections/credentials/session preferences/forwards, vault metadata, queues/transfer jobs, login scripts/secrets, rename/error logs and legacy settings-adoption marker |

`JsonStore` caches rows and atomically writes private (`0600`) files. Format: `{ "version": 1, "rows": [...], "next": n }`; omitted `next` is recovered from rows. Table modules own validation/order. Malformed files are moved to `.rejected` and defaults/empty state used. Separate table writes are not a multi-table transaction.

SQL migrations are pinned in `migrations.sha384` and precede `migrate::cross_over`. Adoption respects existing JSON, copies legacy rows, then drops moved SQLite tables children-first. These drops must not become SQL migrations; older builds cannot read an adopted folder. Retention dispatches through `is_file_backed`. `Db::copy_data_to` is internal copying without overwriting destinations, not a restored backup feature; macOS portable mode is refused.

## macOS integrations

- **Lifecycle:** `objc2`, Foundation/AppKit, `block2` and raw-window-handle bridge Iced's windows. Window/menu/drag/Quick Look work uses `window::run` on the event-loop thread without replacing winit delegates/views. `muda` owns the menu bar; title-bar double-click zoom is `app/zoom_strip.rs`. Cmd is Meta; Option+letters type characters.
- **Context menu:** `platform/shell_menu/native.rs` combines app entries with Open With, Finder reveal/Get Info, Quick Look, Share and Services. `open_with.rs` intersects compatible applications. `services.rs` temporarily installs/restores the file-selection responder. Get Info uses Finder's Show Info Service; Service pasteboards are separate from the general clipboard. Eligibility is local direct-entry paths and at most 500 names; failures/nonlocal selections use the drawn menu.
- **Quick Look:** `platform/shell_menu/quick_look.rs` links QuickLookUI directly and uses the shared `QLPreviewPanel`. A retained `PreviewResponder` supplies retained NSURLs and accepts first-responder/preview control; begin/end callbacks set/clear the unretained data source. `ACTIVE` holds the scope beyond menu tracking. Replacing a session detaches the old chain and updates control while the old data source is alive. Presentation requires a usable key/main AppKit window. There is no remote/archive preview path or Quick Look thumbnail generator; live preview behavior remains unverified.
- **Clipboard/drag:** `platform/clipboard_files.rs` handles file/Service pasteboards; cut state is process-local. `platform/drag_out/native.rs` retains its source and exposes URL-backed items plus a legacy aggregate payload for inbound winit drops. External drag advertises copy only. `app/drag/own.rs` handles returning drags; `dropped.rs::Origin` distinguishes drop from paste. Same-folder paste duplicates; same-folder drop does nothing.
- **Icons/thumbnails:** `app/icons.rs` requests visible rows through a 1,024-entry LRU/loader worker; `icons/native.rs` calls `platform/file_icons.rs`. NSWorkspace/Core Graphics/PNG conversion produces straight 32×32 RGBA for 16-point rows. Local paths include folders/app bundles; nonlocal keys use types. AppKit objects stay on the worker; owned pixels return. Generic/Off and failure fallbacks remain, with startup/live mode changes. App thumbnail decoding is `app/thumbnails/picture.rs`, separate from Quick Look.
- **External programs/rendering:** F3 uses `files.viewer` or the default app; Alt+F3 bypasses configuration. Archive copies are temporary/read-only; remote copies retain watched write-back and launch guards. Shared text weight/shaping uses Iced typography helpers, not terminal fonts/CoreText. Iced defaults and `web-colors` stay off.
- **Terminals/drives:** `rc-term/src/{shell_paths,cwd_sync,osc,shells,integration}.rs` and `local_pty/` handle shells, local/SSH sessions and OSC 7 validation. Local shutdown escalates SIGHUP → SIGTERM → SIGKILL. Network-share mounts/unmounts remain. `rc-vfs/src/device.rs::system_hub` exposes no portable devices on macOS. File/colour pickers and image clipboard remain stubs in `platform/`.

## Build and assets

`scripts/cargo.sh` applies lock/job settings (serialization needs `flock`); `set-version.sh` checks/updates versions; `target-diet.sh` reports cache usage. Dev incremental compilation is disabled. See `AGENTS.md` for commands and release restrictions.

The brand PNG is **`crates/rcommander/resources/brand/eCommander-icon.png`**, embedded by `app/settings/logo.rs`. Packaging converts it through `scripts/lib/icns.py`. `scripts/package-macos.sh` stages and ad-hoc signs `.app` bundles under `artifacts/macos/`; no zip or notarization.
