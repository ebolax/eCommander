# eCommander project state

Source and the working diff are authoritative. This is a handoff snapshot, not evidence that every native interaction has been tested.

## Working tree at handoff

- Workspace version is `0.1.4`; `scripts/set-version.sh --check` passes. The version/lockfile edits, app icon replacement, README logo removal, `RELEASE-NOTES.md` deletion and `YAPILACAK.md` edits remain uncommitted owner work. Preserve them; backlog entries are not confirmed bugs.
- Native icons and toolbar/input changes are also uncommitted. New files remain untracked: app `icons/{native,native_tests,key_tests}.rs`, platform `{file_icons,file_icons_tests}.rs`, app `button_bar/{activate,activate_tests,glyphs_tests}.rs`, and engine `button_bars/default_bar_tests.rs`. Include the relevant files with each feature; avoid blanket staging.
- Nothing is staged. Commit attempts in this session failed because the environment refused writes to `.git/index.lock`; no commit was created. Recheck access in the next environment rather than deleting a presumed stale lock.

## Product scope and changes from rCommander

- Retained: dual-panel local/archive/remote file management, operation queues and queue windows, SSH/FTP/FTPS/SFTP, local/SSH terminals, login scripts, port forwarding, themes, workspaces, tabs, search, ordinary comparison, checksums, multi-rename/undo, saved selections, error logging and retention.
- Target is macOS Apple Silicon, English only. Windows/Linux implementations and packaging, WSL, plugins, self-update, MCP server/CLI/grant UI, inventory, secret-source and structure-compare subsystems were removed. Some compatibility stubs and historical names/comments remain; do not infer feature availability from them. Migration 0034 removes plugin/inventory/secret-source tables.
- OpenSSH config and Total Commander button-bar/user-command imports remain. Total Commander connection/hotlist/tab and Remote Desktop Manager imports were removed; shared foreign-path parsing remains intentional. About, Plugins and Vault settings pages are gone; vault storage and locking remain.
- Internal Lister, Quick View, viewer settings/fonts/commands and the old default Ctrl+Q/Shift+F3 bindings were removed. F3 uses `files.viewer`, falling back to the macOS default; Alt+F3 always uses the default. Archive temporary copies, remote watched copies/write-back, thumbnails, EXIF Properties and bounded `files.read_*` engine commands remain. `rc-cert` remains standalone and is not linked by the app or engine.

## Recent implemented behavior

- **Toolbar and View menu:** view buttons and menu entries are Full → Brief → Thumbnails. The selection group is Select All → Unselect All → Select Group → Unselect Group → Invert Selection. `rc-db::DEFAULT_BUTTON_BAR_ROWS` is shared with the engine; opening the database refreshes only id 1 named `Default` with an exact recognized old seed. Customized bars remain unchanged. Glyph mappings and source ownership are in `docs/ARCHITECTURE.md`.
- **Selection prompts/defaults:** group toolbar buttons (including overflow/sub-bars and single-row Total Commander aliases) call the same `run_bound` mask-prompt path as the Mark menu. Selection changes only after submission. Programs and command sequences keep their existing engine path. `selection.space_moves_down` now defaults to `false`; explicit saved preferences remain authoritative.
- **Brand assets:** `resources/brand/eCommander-icon.png` is the remaining brand image, embedded by `app/settings/logo.rs` and used by macOS packaging. The three obsolete logo/icon PNGs are deleted in the working tree; the README logo reference is removed.
- **Native panel icons:** `appearance.file_icons = "native"` now enables the existing worker and bounded 1,024-entry cache. `platform/file_icons.rs` uses NSWorkspace, a Core Graphics representation and PNG conversion to produce straight 32×32 RGBA for 16-point rows. Local files, folders and app bundles use actual paths; remote/archive entries use extension/folder icons without local path access. Generic/Off and loading/failure fallbacks remain. Startup and `SettingChanged` reload the mode.
- **Native drag-out:** local files/folders and multiple selections use AppKit file URLs/Finder icons, plus an aggregate compatibility payload for winit drops. External destinations receive copy only. Returning to the other panel uses the copy dialog (Shift for move); returning to the source does nothing. Remote drag retains temporary fetching.
- **Native context menus:** eligible local selections retain app commands and add Open With, Show in Finder, Finder Get Info, Share and Services. Open With intersects compatible apps. Services temporarily install a responder and consume file/path input without returned content. Invalid/nonlocal selections, more than 500 entries or setup failure use the drawn menu. No Finder Sync menus, Finder tag editing or arbitrary app chooser.
- **Appearance/input:** Regular/Medium/Semibold weight and Enhanced/Automatic shaping apply to shared labels/lists with draft previews (defaults Regular + Enhanced). `appearance.row_height_padding` (`-8..=24`, default `0`) applies live to both panels without changing fonts/icons. Iced `web-colors` is disabled for gamma-correct blending. Cmd and Ctrl are distinct; same-folder paste duplicates through the existing engine flow. `COMMANDS.md` maps `cm_*` names.

## Architectural decisions

- Keep Iced and the app → engine → operation/backend boundaries. Native window/menu/drag work runs through `window::run`; icon extraction uses its own worker without windows/views.
- Settings live in `ecommander.json`; thirteen table files are owned/cached only by `rc-db`. Relational, secret-bearing and bulk-written data stays in SQLite. UI settings changes use existing live-apply paths; manual JSON edits require restart. No settings watcher.
- Legacy JSON adoption precedes dropping moved SQLite tables in `migrate::cross_over`, after SQL migrations. Older builds cannot use an adopted folder. Never move these drops into SQL migrations. Backup/restore and settings export/import are removed; `Db::copy_data_to` is internal copying, and macOS refuses portable mode.

## Validation and unresolved work

- Session validation (2026-12-05, before the latest version bump): `scripts/cargo.sh test -p ecommander --offline` passed 33 app and 36 repo-lint tests, with 1 native-icon test ignored. This includes toolbar/Mark prompt parity, deferred selection and mask filtering for both direct and overflow clicks. After the final glyph changes, both targeted glyph tests passed; they check availability, not visual fidelity or every exact mapping.
- Targeted `rc-db` toolbar tests passed (10), as did the engine default-spec/keymap test (1). The Space default change passed `cargo check -p rc-engine --offline`. Earlier native-icon validation recorded a workspace/all-target check, version consistency and target-cache report; these were not repeated after all toolbar changes. The existing transitive `block v0.1.6` future-incompatibility warning remains. No release build/package or CI execution was verified in this session.
- The command environment returned identical placeholder icons for different files/types, also reproduced in Swift. The live IconServices test is ignored with an explicit reason; key-isolation and raster color/alpha/orientation tests pass. Actual Finder icon fidelity, scrolling performance and live Native/Generic/Off switching still need interactive verification. This does not establish a production icon bug.
- Other native checks still outstanding: F3/Alt+F3, Finder drag/drop cancellation/repeat and remote timing, context-menu actions/focus restoration, and text rendering.
- File/folder picker, colour picker and image clipboard remain stubs. Shell/Quick Look thumbnails are absent; app-decoded thumbnails are separate. The macOS device hub exposes no devices. System copy can fall back to streaming. Clipboard cuts are process-local; Finder-origin cuts paste as copies.
- Engine keymaps allow multiple chords, while shortcut rows show one. `app/palette/reach.json` retains deleted inventory/MCP entries; `fuzz/Cargo.toml` still references removed `rc-mcp`. Registry reachability, dynamic catalogue keys and settings-tab coverage are not exhaustive. Release/upstream references need review before release.
- Backlog reports concerning terminal/Ghostty, Shell Execute, folder comparison, copy/move masks, User Command shortcuts, external RAR use and context-menu Quick Look need reproduction/scope agreement; they are not confirmed regressions.

## Recommended next steps

1. Run the app on an unrestricted Apple Silicon Mac; verify native icons and mode switching, then the other pending AppKit interactions. The opt-in icon test command is in `AGENTS.md`.
2. Verify toolbar order, selection prompts and glyph appearance in the running app; review the persisted-default upgrade before committing. Preserve custom bars and saved settings. Resolve Git write access and include the appropriate untracked files; keep owner changes separate.
3. Pick the next feature or reproduced issue with the owner. Before packaging, address relevant stale reachability/fuzz/release references and rerun affected-crate/workspace checks on the final version. Release builds/packaging require a request.
