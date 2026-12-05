# eCommander architecture

Rust 2024 workspace, Iced 0.14 GUI, English only; supported target `aarch64-apple-darwin`.
The pinned toolchain is in `rust-toolchain.toml`. The workspace version is inherited from
root `Cargo.toml`; the app package/binary is `ecommander` in `crates/rcommander`.

## Workspace responsibilities

| Crate directory | Responsibility |
|---|---|
| `rc-recover` | Shared poisoned-lock recovery and joined-panic logging. |
| `rc-text` | Streaming text decoding and BOM handling, including foreign encodings. |
| `rc-vfs` | File-system abstraction, local/archive/device backends, entries and paths. |
| `rc-rename` | Rename masks, preview, conflicts, ordering and undo support; uses `rc-text`. |
| `rc-checksum` | Checksums, checksum files and split/combine; uses VFS/rename/recovery. |
| `rc-ops` | Queued file operations, progress, conflicts, pause/cancel and verification over VFS. |
| `rc-db` | SQLite, settings JSON, per-table JSON stores, adoption, retention and error logging. |
| `rc-vault` | Password derivation, encrypted fields, vault locking/rekeying; depends on `rc-db`. |
| `rc-remote` | FTP/FTPS/SFTP, SSH sessions/agents, host-key/certificate trust and login scripts. |
| `rc-term` | Local PTY and SSH terminal backends, shell integration and folder synchronization. |
| `rc-term-widget` | Iced terminal widget fork over `rc-term` / `alacritty_terminal`. |
| `rc-cert` | Certificate and key parsing/inspection. |
| `rc-engine` | GUI-independent panels/state, command registry/dispatch, sessions and coordination. |
| `rcommander` | Iced application, dialogs, effects, views, i18n, themes and macOS integrations. |

The app consumes the engine and terminal widget. The engine coordinates VFS, operations,
persistence, remote connections, vault and terminals. Lower crates do not depend on the engine.
`rc-vault` depends on `rc-db`; `rc-checksum` depends on `rc-rename` / `rc-vfs`. Use manifests for
exact dependencies rather than assuming a simple linear layering.

## Runtime and event flow

1. `src/main.rs` chooses the installation/data location and calls `app::run`.
   `app/startup.rs` opens persistence, initializes theme/engine and restores state before booting
   the Iced daemon. There is no MCP CLI/server in this fork.
2. Keys, widgets, platform events and async replies become `Message`s. `App::apply` passes them
   through the intercept chain (`app/intercepts.rs`) and produces `Vec<Effect>`.
3. `app/effects.rs` executes effects. Engine work is serialized through `JobQueue` and the
   subscription stream (`app/message.rs`, `app/subscription.rs`); cursor moves can coalesce.
4. `Engine::dispatch` updates authoritative state and emits `EngineEvent`s. These return as
   `Message::Engine`; panel `Pane`s hold UI snapshots plus presentation state such as scrolling.

Ordinary actions use `rc_engine::Command`. Native drag/menu gestures and system actions may run
through the platform layer directly; eCommander menu choices return to the existing app command
path. File mutations performed by the app still use `rc-ops` / `rc-vfs`.

## Extension points and important files

Paths below are relative to `crates/` unless marked otherwise.

| Area | Main source locations |
|---|---|
| Commands | `rc-engine/src/registry.rs::command_groups!`, `registry/<group>.rs`, `dispatch/arms/<group>.rs` |
| Engine state/events | `rc-engine/src/state.rs`, `state/`, `dispatch.rs` |
| Key bindings | `rc-engine/src/keymap.rs`, `keymap/edit.rs`, `keymap/default.json`; app conversion in `rcommander/src/keymap.rs` |
| App messages/effects | `rcommander/src/app.rs`, `app/message.rs`, `effects.rs`, `subscription.rs`, `intercepts.rs` |
| Panels and lists | `rcommander/src/app/panel.rs`, `file_list.rs`, `file_list/` |
| Dialog windows | `rcommander/src/app/dialog_windows/`; enum in `dialog_window.rs`, behavior tables in `kinds.rs` and related modules |
| Settings | `rc-engine/src/settings/schema/`; UI `rcommander/src/app/settings/{page,tabs,view,draft,save,apply}.rs` |
| Text appearance | `rcommander/src/theme/{fonts,typography,fit}.rs`, `app/settings/fonts_page.rs` |
| Menus | `rcommander/src/app/context_menu/`, `app/palette/menu_bar/spec.rs`, `platform/menu_bar.rs`, `platform/shell_menu/` |
| Persistence | `rc-db/src/{lib,settings,json_store,migrate,private_file,retention,copy}.rs` |
| Terminal integration | `rc-term/src/{shell_paths,cwd_sync,osc,shells,integration}.rs`, `local_pty/` |
| Tests | Adjacent `*_tests.rs`, app `harness.rs`, `rcommander/tests/repo_lints/` |

A new command needs matching metadata, variant and dispatch arm under the shared group list.
A setting needs a schema row, catalogue keys and the correct UI tab mapping/live-apply path.
New dialogs must update the `DialogWindow` behavior tables. English strings are compiled from
`rcommander/locales/en.json`; dynamic key families need manual consistency checks too.

## Persistence

Default data folder: `~/Library/Application Support/com.ebolax.eCommander`.
The database filename is **`ecommander.db`**; its settings file is **`ecommander.json`**.
The bundle identifier is separately spelled `com.ebolax.ecommander`; preserve existing casing.

| Storage | Contents and rules |
|---|---|
| `ecommander.json` | Settings only; sorted pretty JSON, private atomic writes. Read at startup; manual changes require restart. App edits can apply live. Legacy adoption is tracked in the SQLite `settings` table. |
| Per-table JSON | `themes.json`, `button_bars.json`, `column_sets.json`, `workspaces.json`, `tabs.json`, `dir_history.json`, `dir_frequent.json`, `hotlist.json`, `known_hosts.json`, `revoked_host_keys.json`, `tls_certificates.json`, `user_commands.json`, `start_menu_items.json`. |
| SQLite | Connections and related folders/forwards/session preferences/credentials; vault metadata; saved queues and entries; transfer jobs; login scripts and secrets; rename/error logs; legacy settings marker. |

`JsonStore` caches rows in memory and writes changes through `write_private_file` (`0600`,
atomic replacement). Format: `{ "version": 1, "rows": [...], "next": n }`; the id counter is
recovered from rows if omitted. Table modules retain their validation, ordering and APIs.
Malformed JSON is moved to a `.rejected` file; settings fall back to defaults, table stores to
empty state. Separate table-file writes are not a multi-table transaction.

`migrate::Tables::ALL` defines legacy adoption. `cross_over` copies existing SQLite rows to the
agreed files before dropping the moved tables, children first. Existing files remain authoritative.
SQL migrations deliberately still create/seed the legacy schema; dropping it in a migration would
lose upgrade data before adoption. Retention branches through `is_file_backed`, pruning by age then
lowest ids. Applied migrations are pinned in `rc-db/migrations.sha384`.

`Db::copy_data_to` carries SQLite, settings and table files without overwriting destinations.
It remains an internal portable-mode facility; portable mode is refused on macOS and has no UI offer.

## macOS integrations

- **Threading:** native AppKit work runs in Iced `window::run`. `objc2` / Foundation / AppKit,
  `block2` and raw-window-handle bridge the existing window; native objects stay on the main thread.
- **Keys/window/menu bar:** Cmd maps to `Chord.meta`, separately from Ctrl; Option+letters type
  characters. `muda` installs the system menu bar. The macOS look uses a transparent full-content
  title bar; `app/zoom_strip.rs` handles double-click zoom beside the traffic lights.
- **File clipboard:** `platform/clipboard_files.rs` uses `arboard` with plain paths. `last_cut`
  tracks only this process's cut selection. Same-folder paste duplicates; same-folder drop is ignored.
- **Drag-out:** `platform/drag_out/native.rs` creates URL-backed `NSDraggingItem`s and a retained
  `NSDraggingSource`. AppKit owns images/cursors/cancellation; a oneshot completes on session end.
  Its separate drag pasteboard includes the aggregate legacy filename format winit 0.30 receives.
  `drag/own.rs` recognizes drops back into the app and keeps copy/Shift-move dialogs. External
  destinations are offered **copy only**. Remote items use the existing temporary-fetch path.
- **Context menu:** `platform/shell_menu/native.rs` composes eCommander commands and native Open With,
  Show in Finder, Get Info, Share and Services. `open_with.rs` intersects Launch Services application
  lists for multi-selection and reports launch errors. `services.rs` temporarily installs a
  file-selection responder and Services menu, restoring both afterward. It accepts file/path input
  services with no returned content. `clipboard_files.rs` writes service-specific pasteboards;
  Finder Get Info calls the `Finder/Show Info` service without AppleScript. Remote/archive panels,
  invalid paths, failed native setup and selections above 500 entries use the drawn fallback.
  Finder Sync extensions and Finder tag editing are not imported.
- **Fonts/rendering:** Appearance → Fonts exposes `appearance.text_weight` (`regular`, `medium`,
  `semibold`; default `regular`) and `appearance.text_shaping` (`advanced`, `auto`; default
  `advanced`). Shared labels and file lists use them; explicit emphasis/icons and terminal/viewer
  weights remain separate. Draft previews precede Apply. Iced's `web-colors` feature is disabled
  for gamma-correct GPU text compositing; software fallback blending is unchanged. This is Iced
  text rendering, not a CoreText rasterizer or a configurable MSAA font-smoothing mode.
- **Terminals/drives:** local `portable-pty` openpty or SSH channels; shutdown escalates
  SIGHUP → SIGTERM → SIGKILL. Shells use absolute macOS paths; OSC 7 validates the local hostname.
  Network-share mount/unmount uses the existing macOS drive integration.
- **Remaining stubs:** native file/folder dialogs and colour picker report unavailable; image
  clipboard reading returns `None`. Native panel icons and shell/Quick Look thumbnails are absent.
  Finder drag/menu application icons do not implement native panel icons.

Root `scripts/` contains `cargo.sh` (build lock), `set-version.sh`, `target-diet.sh`,
`package-macos.sh`, helpers and script tests. Packaging generates the `.icns` from the PNG brand
asset and ad-hoc signs a staged `.app`. It does not produce a zip or perform notarization.
