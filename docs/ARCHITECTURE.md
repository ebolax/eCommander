# eCommander architecture

Rust 2024 workspace, pinned toolchain in `rust-toolchain.toml`. The Iced 0.14 app is `ecommander`, in `crates/rcommander`. Supported target: `aarch64-apple-darwin`.

## Workspace ownership

| Crate | Responsibility |
|---|---|
| `ecommander` (`rcommander/`) | Iced app, dialogs, views, themes, i18n, native macOS bridges. |
| `rc-engine` | GUI-independent panels, sessions, command dispatch, settings schema, coordination of backends and persistence. |
| `rc-vfs` / `rc-ops` | Paths, entries and local/archive/device backends; queued file operations, progress, conflicts, cancellation and verification over VFS. |
| `rc-remote` | FTP/FTPS/SFTP, SSH/agents, host-key/certificate trust, login scripts. |
| `rc-term` / `rc-term-widget` | Local PTY and SSH terminals, shell/folder synchronization; Iced terminal widget. |
| `rc-db` / `rc-vault` | SQLite and JSON persistence; encryption, vault lock/rekey. Vault uses `rc-db`. |
| `rc-rename` / `rc-checksum` | Rename masks, preview, conflicts and undo; checksums and split/combine over VFS. |
| `rc-text` / `rc-recover` | Streaming text decoding; shared lock and joined-panic recovery. |
| `rc-cert` | Standalone certificate/key parser, no longer a dependency of the app or engine. |

Use manifests for the exact dependency graph. Core file operations stay below the app; lower crates do not depend on the engine.

## Event flow and entry points

1. `rcommander/src/main.rs` chooses the data location. `app/startup.rs` opens persistence, restores state and starts the Iced daemon.
2. Keys, widgets, platform events and async results become `Message`s. `App::apply` runs the intercept chain (`app/intercepts.rs`) and returns `Vec<Effect>`.
3. `app/effects.rs` executes effects. `JobQueue` and the subscription stream serialize engine work (`app/message.rs`, `app/subscription.rs`); cursor moves can coalesce.
4. `Engine::dispatch` updates engine state and emits `EngineEvent`s. They come back as `Message::Engine`; `Pane`s hold UI snapshots and presentation state, such as scrolling and the synthetic `..` row.

Paths below are relative to `crates/`:

| Area | Entry points |
|---|---|
| Commands | `rc-engine/src/registry.rs::command_groups!`, `registry/<group>.rs`, `dispatch/arms/<group>.rs`, `commands/` |
| Engine state and events | `rc-engine/src/{state,dispatch,event}.rs` |
| Keyboard | `rc-engine/keymap/default.json`, `rc-engine/src/keymap{.rs,/edit.rs}`; app `src/keymap.rs`, `app/keys.rs` |
| Panels, icons and thumbnails | `rcommander/src/app/{panel,file_list,icons,thumbnails}.rs` and adjacent submodules; native icon adapter in `app/icons/native.rs` |
| Dialogs | `rcommander/src/app/dialog_windows/`: window identity and behavior in `dialog_window.rs`, `kinds.rs`, `own.rs` and related tables |
| Settings and appearance | `rc-engine/src/settings/schema/`; app `app/settings/{page,tabs,view,draft,save,apply}.rs`; `theme/{fonts,typography,fit}.rs` |
| Menus | `rcommander/src/app/context_menu/`, `app/palette/menu_bar/spec.rs`, `platform/menu_bar.rs`, `platform/shell_menu/` |
| Toolbars | Defaults/upgrades: `rc-db/src/button_bars.rs`; engine specs/execution: `rc-engine/src/button_bars/`; UI: `rcommander/src/app/button_bar{.rs,/view.rs,/glyphs.rs,/activate.rs,/menu.rs}` |
| File inspection | `rc-engine/src/file_content/` for bounded reads, decoding, EXIF and image signatures; `commands/file_read.rs` exposes file reads and `open_file_window` for thumbnails |
| External viewing/editing | `rc-engine/src/commands/file_ops.rs`, `rc-engine/src/remote_edit/` |
| Native bridges | `rcommander/src/platform/{mod,file_icons,clipboard_files,drag_out,shell_menu,menu_bar}.rs` and adjacent submodules |
| Tests | Adjacent `*_tests.rs`, `rcommander/src/app/harness.rs`, `rcommander/tests/repo_lints/`, `rc-engine/tests/live/` |

The engine schema has six `SettingPage` variants: Appearance, Folders, Terminal, Programs, Transfers and Keyboard. GUI `Page::ALL` additionally includes Shortcuts, Host Keys and Retention with their own views. Appearance tabs: Window, Fonts, Themes, Lists, Columns and Thumbnails; no Viewer tab. `settings/schema/layout.rs` owns `appearance.row_height_padding`. English strings compile from `rcommander/locales/en.json`.

## Menus and toolbars

`app/palette/menu_bar/spec.rs::MENUS` determines menu order. `rc-db/src/button_bars.rs::DEFAULT_BUTTON_BAR_ROWS` determines initial toolbar order (`None` separates groups); the engine's `button_bars/default_bar.rs` builds its typed spec from the same rows. `Db::open` runs `refresh_default` after JSON adoption. Only id 1 named `Default` with the exact migration-0033 seed or pre-selection-button seed is rewritten; renamed, edited and other bars remain intact. Applied SQL migrations are unchanged.

Toolbar view buttons and the View menu start Full → Brief → Thumbnails. Selection buttons are Select All → Unselect All → Select Group → Unselect Group → Invert Selection. `app/button_bar/view.rs` prefers an explicit button icon, then command glyphs; `glyphs.rs` resolves the selection commands through the existing symbol font:

| Command | Collection symbol |
|---|---|
| `panel.select_all` | `select_all_on` |
| `panel.deselect_all` | `select_all_off` |
| `panel.select_by_mask` | `checkbox_checked` |
| `panel.deselect_by_mask` | `checkbox_unchecked` |
| `panel.invert_selection` | `note` |

Thumbnails uses `image_multiple`. The small action font (`theme/icon.rs`) and larger collection (`theme/symbols.rs`, engine `user_commands/symbols.tsv`) are distinct. An explicit stored button icon overrides these defaults.

Direct toolbar clicks and overflow/sub-bar picks use `button_bar/activate.rs`. For a single internal group-selection row (including its Total Commander alias), it calls `App::run_bound` in `app/keys.rs`, opening the same mask prompt as the Mark menu. Prompt submission dispatches the entered mask to the engine. Direct engine calls with no mask intentionally apply `*.*`; programs and multi-row sequences still use `button_bar.run`. `selection.space_moves_down` defaults to false in the engine schema; an existing saved value overrides it.

## Persistence

Default data directory: `~/Library/Application Support/com.ebolax.eCommander`. The app bundle identifier is `com.ebolax.ecommander`; preserve the casing distinction. `rc-db` alone owns persistence (`lib.rs`, `settings.rs`, `json_store.rs`, `migrate.rs`, `private_file.rs`, `retention.rs`, `copy.rs`).

| Store | Contents |
|---|---|
| `ecommander.json` | Settings only, read at startup. UI edits use live-apply paths where supported; no watcher. SQLite's legacy `settings` table records adoption. |
| Per-table JSON | `themes.json`, `button_bars.json`, `column_sets.json`, `workspaces.json`, `tabs.json`, `dir_history.json`, `dir_frequent.json`, `hotlist.json`, `known_hosts.json`, `revoked_host_keys.json`, `tls_certificates.json`, `user_commands.json`, `start_menu_items.json`. |
| `ecommander.db` (SQLite) | Connections and related folders/forwards/session preferences/credentials, vault metadata, saved queues and transfer jobs, login scripts/secrets, rename/error logs and legacy settings marker. |

Settings and table caches belong to `rc-db`; do not add parallel persistence caches in the app or engine. `JsonStore` caches rows and writes private (`0600`) atomic replacements. Table format is `{ "version": 1, "rows": [...], "next": n }`; omitted `next` is recovered from rows. Table modules own validation and ordering. Malformed files are moved aside as `.rejected` and fall back to defaults/empty state. Separate writes are not a multi-table transaction. Retention dispatches through `is_file_backed`.

SQL migrations, pinned in `rc-db/migrations.sha384`, precede `migrate::cross_over`. Adoption copies legacy rows, defers to existing JSON files, then drops the moved tables children-first. Do not add a SQL migration to drop them. `Db::copy_data_to` is internal copying without overwriting destinations, not a backup feature.

## macOS integrations

- **AppKit lifecycle:** `objc2`/Foundation/AppKit, `block2` and raw-window-handle bridge the existing Iced window. `window::run` keeps window/menu/drag work on the event-loop thread; the icon provider separately uses a worker without windows or views. `muda` provides the system menu bar. The transparent title bar's double-click zoom is in `app/zoom_strip.rs`. Cmd maps to Meta; Option+letters type characters.
- **Clipboard and drag:** `platform/clipboard_files.rs` uses `arboard` and plain paths, plus separate Service pasteboards. `platform/drag_out/native.rs` provides URL-backed AppKit items, a retained source and a completion callback. A separate legacy aggregate filename payload supports inbound winit drops. `app/drag/own.rs` handles returning selections and `app/drag/dropped.rs` distinguishes drops from pastes. External drag offers copy only.
- **Context menu:** `platform/shell_menu/native.rs` composes app commands and native actions. `open_with.rs` intersects compatible applications; `services.rs` temporarily installs and restores the selection responder/menu. Finder Get Info calls the built-in `Finder/Show Info` Service, not AppleScript. Native setup failure and ineligible selections fall back to the drawn menu.
- **External programs:** F3 uses `files.viewer` if configured, otherwise macOS's default application. Alt+F3 bypasses the configured viewer. Archive entries open as read-only temporary copies; server entries use watched local copies with the existing remote write-back controls and system-launch guard. No in-app viewer. Thumbnail decoding is in `app/thumbnails/picture.rs`; it is not Quick Look.
- **Panel icons:** `app/icons.rs` requests visible rows through a 1,024-entry LRU and `icons/loader.rs` worker; `icons/native.rs` adapts the platform output. `platform/file_icons.rs` obtains NSWorkspace icons and converts a Core Graphics representation through PNG into straight 32×32 RGBA for 16-point rows. Local keys use paths, including folders and app bundles; nonlocal keys use extensions or `public.folder`, never local paths. AppKit objects stay on the worker inside autorelease pools; only owned pixels return. Generic icons cover loading/failure. Startup and the `FILE_ICONS_KEY` event arm in `app.rs` load/apply the mode live.
- **Rendering:** Iced defaults are off to keep `web-colors` disabled. `appearance.text_weight` and `appearance.text_shaping` affect shared labels and lists through app typography helpers, not terminal fonts. This is Iced rendering, not CoreText rasterization.
- **Terminals and drives:** `rc-term/src/{shell_paths,cwd_sync,osc,shells,integration}.rs` and `local_pty/` handle local/SSH sessions, absolute macOS shell paths and OSC 7 local-host validation. Local shutdown escalates SIGHUP → SIGTERM → SIGKILL. Existing macOS drive integration mounts/unmounts network shares.

`scripts/cargo.sh` applies build-lock/job settings (serialization requires `flock`), `set-version.sh` maintains version consistency, and `target-diet.sh` diagnoses cache duplication. `resources/brand/eCommander-icon.png` is embedded by `app/settings/logo.rs` and converted by `scripts/lib/icns.py` for packaging. `package-macos.sh` ad-hoc signs a staged `.app` under `artifacts/macos/`; no zip or notarization.
