# eCommander project state

Handoff reviewed against source and working diff on 2026-12-06. Source/diff are authoritative; implemented native code is not proof of verified native behavior.

## Working tree

- Workspace version is `0.1.5`; the manifest/lockfile bump appeared during this documentation review and remains uncommitted owner work. `scripts/set-version.sh --check` passes for it. Nothing is staged; no commit was attempted in this session.
- Pending tracked work covers archive dialogs/commands, menu/context-menu/toolbar routing, default-toolbar upgrades, aliases/catalogue/tests, Quick Look integration, `COMMANDS.md` and documentation. Preserve the owner's modified `YAPILACAK.md`.
- New untracked source/tests must accompany their features: `crates/rcommander/src/app/archive_ops/archive_ops_tests.rs`, `app/context_menu_tests.rs`, `app/palette/menu_bar_tests.rs`, `app/user_commands/update_tests.rs`, and `platform/shell_menu/{quick_look,quick_look_tests}.rs` (the shorter paths are relative to `crates/rcommander/src/`).
- Earlier untracked-icon/selection-toolbar lists are stale; those files are now tracked. Branding is not in the current diff. Recheck Git state before staging anything.

## Product scope

- Retained: dual-panel local/archive/remote file management, queues, FTP/FTPS/SFTP and SSH, local/SSH terminals, login scripts, forwarding, workspaces/tabs/themes, search, ordinary comparison, checksums, multi-rename/undo, saved selections and log retention.
- This macOS ARM/English fork removed Windows/Linux implementations/packaging, WSL, plugins, self-update, the MCP server/CLI/grant UI, inventory, secret-source and structure-compare subsystems. Migration 0034 drops the removed plugin/inventory/secret-source tables. Historical comments and compatibility helpers still mention removed features.
- OpenSSH config and Total Commander button-bar/user-command imports remain. TC connection/hotlist/tab and Remote Desktop Manager import UIs are removed; shared parsing helpers are not evidence those features remain. About, Plugins and Vault settings pages are absent; vault storage/locking remains. `rc-cert` is standalone, not an app/engine dependency.
- Internal Lister/Quick View and viewer settings/fonts/commands were removed. F3 uses `files.viewer` or the macOS default; Alt+F3 always uses the default. Archive temporary files, remote watched-copy/write-back, decoded thumbnails, EXIF properties and bounded file-read commands remain.

## Current behavior

| Action | Internal alias | Initial destination |
|---|---|---|
| Pack | `cm_packfiles` → `archive.pack` | Opposite panel |
| Unpack | `cm_unpackfiles` → `archive.extract` | Opposite panel |
| Pack Here | `cm_packfileshere` → `archive.pack_here` | Active panel |
| Unpack Here | `cm_unpackfileshere` → `archive.extract_here` | Active panel |

- All four use the existing options dialogs and wait for confirmation. Here commands are registered `GuiOnly` actions. Dialogs retain `target_panel`; submitted ordinary pack/extract commands use it to resolve the target backend. Omitting it preserves the engine's opposite-panel default.
- File menu order is Pack → Pack Here → Unpack → Unpack Here. Default toolbar archive buttons use the Here variants with the existing pack/unpack icons. Exact untouched historical defaults are refreshed on DB open; customized/renamed/other bars stay intact, and migration 0033 is unchanged.
- Direct/overflow/sub-bar toolbar clicks, Commands → Execute Internal Command, User Commands and internal archive sequences now reach the app's dialog path. Engine internal archive rows emit `WindowRow`; the app handles these through `run_bound`. Direct registry pack/extract calls remain executable operations.
- Entry context menus offer Pack Here/Unpack Here through the new aliases, without requiring shortcut bindings. Native and drawn fallback menus use the same choices; background menus do not offer them. Right-clicking another panel activates it; an unselected clicked entry replaces the old selection before the dialog opens.
- Internal `CommandRef.params` is still ignored; parameters/placeholders and `?` prompting apply to Program actions. Internal actions support comma-separated command rows.
- Existing selection toolbar buttons retain Mark-menu mask prompts. View order is Full → Brief → Thumbnails; selection order is Select All → Unselect All → Select Group → Unselect Group → Invert Selection. `selection.space_moves_down` defaults to false; saved preferences win.
- Native context menus add Open With, Show in Finder, Finder Get Info, Quick Look, Share and Services to app actions for eligible local paths. Nonlocal/oversized selections or native setup failure use the drawn menu. Native Quick Look is separate from app-decoded thumbnails.
- Native icons use a bounded worker/cache, real paths locally and type icons remotely/in archives, with Generic/Off fallbacks. Row-height padding and shared text weight/shaping apply live. Iced `web-colors` stays disabled; Cmd/Ctrl are distinct. File clipboard and native drag keep the established same-folder paste/drop behavior.

## Validation recorded this session

- The test/build results below precede the current `0.1.5` version bump and were recorded on `0.1.4`; only version consistency was rechecked after the bump.
- Final app test run: `scripts/cargo.sh test -p ecommander --offline` passed **42 app tests + 36 repo lints**, with **1 live icon test ignored**. Covers File-menu order, toolbar/menu/selector/User-Command parity, active-panel destinations on both sides, context-menu native-result/drawn-fallback routing, deferred job submission and an actual same-folder ZIP pack/unpack round trip.
- DB toolbar tests: **11 passed**, including exact old-default adoption, idempotence and preservation of customized/renamed/other bars. Engine default-spec test: **1 passed** after the default-toolbar change.
- Full `rc-engine` tests passed **20**, with **24 live SFTP tests ignored**, during the archive implementation. Workspace/all-target checking passed after archive command/target-panel changes, before the final File-menu/default-toolbar/context-menu additions. Do not describe those earlier checks as a full final-workspace run.
- Version check passes. Existing transitive `block v0.1.6` future-incompatibility warning remains. The wrapper warned that `flock` is unavailable. No release build/package, notarization or CI run was verified.

## Known issues and limits

- **Quick Look needs live verification.** A JPG preview initially reported unavailable. Current code uses a retained first responder, defers control negotiation to AppKit and no longer rejects the hidden panel prematurely. The command environment could not create a key/main AppKit window; the selector-registration test passes, but JPG display, multiple items, repeat/open/close and focus restoration are unconfirmed. Do not mark the reported failure resolved without a running-app check.
- IconServices placeholders in this environment do not establish a production icon bug. Finder icon fidelity, scrolling performance and live Native/Generic/Off switching remain interactive checks. Also pending: F3/Alt+F3, native drag cancellation/repeat/remote timing, native menu actions and text rendering.
- File/folder and colour pickers and image-clipboard access remain stubs; the macOS device hub lists no portable devices. Quick Look thumbnail generation is absent. Clipboard cuts are process-local; Finder-origin cuts paste as copies. System copy may fall back to streaming.
- `WindowRow` carries only a name and uses the app's active panel at delivery. Publishing a UI action does not suspend a multi-row internal sequence until dialog confirmation. Execute Internal Command still does nothing for window-key-only rows outside its explicit handling. Shortcut rows show one chord although engine keymaps support several.
- `app/palette/reach.json` still contains removed inventory/MCP entries; `fuzz/Cargo.toml` references removed `rc-mcp`. Registry reachability, dynamic catalogue keys and settings-tab coverage are not exhaustive. Release/upstream references need review.
- Owner backlog reports (terminal/Ghostty, Shell Execute, folder comparison, copy/move masks, User Command shortcuts, external RAR) require reproduction and scope agreement; they are not confirmed regressions.

## Decisions and next steps

- Keep app → engine → VFS/ops ownership and the SQLite/settings/per-table-JSON split. Adoption must copy JSON rows before dropping legacy tables; older builds cannot reopen adopted data. No backup/restore, settings export/import or portable UI.
- First verify Quick Look on an unrestricted Apple Silicon Mac, then File/context menus, toolbar defaults and Here dialogs with real selections. Live remote/backend behavior has not been established by the local ZIP test.
- Before committing, inspect the current diff, include relevant untracked files, preserve owner work and review default upgrades without overwriting custom bars. Git write permission has not been tested here.
- Pick the next owner-requested feature/reproduced issue. Before a requested release, address relevant stale references and rerun affected tests plus final workspace/all-target checks. Do not package without a request.
