# eCommander project state

As of 2026-12-05. This describes the **working tree**, including untracked source files,
against HEAD `c771944` (macOS-only platform cleanup). Workspace version currently reads `0.1.0`.
The owner's version bump and `YAPILACAK.md` edits predate the feature work; preserve them.
Native drag, font and context-menu changes described below are not committed yet.
The owner updated the version to `0.1.0` during this documentation pass; those edits were preserved.

## Product and modifications from rCommander

The fork retains two-panel local/archive/remote file management, queued operations, connections,
SSH/FTP/FTPS/SFTP, local/SSH terminals, themes, workspaces, tabs, button bars, user commands,
search, checksums and multi-rename/undo. macOS Apple Silicon and English are the only supported
platform/language. The package is `ecommander`, while its crate directory is still `rcommander`.

| Removed or changed area | Current implementation |
|---|---|
| Branding/platforms | eCommander branding and bundle id; Windows/Linux platform modules, WSL and their packaging removed. Foreign path parsing and saved data shapes remain where still needed. |
| Plugins/self-update | Plugin crates/runtime/admin and self-update removed. `rc-text` supplies the shared decoder. A vestigial Plugins settings page remains. |
| MCP/AI server | Server crate, CLI, tools and grant UI removed. Small `mcp_*` stubs still support existing engine command code. |
| Inventory/secret sources/structure compare | Subsystems and their UI/commands removed; migration 0034 removes their tables. Ordinary comparison capabilities/backlog must be assessed separately. |
| Lister/Quick View | Disabled in `app/viewer.rs::viewer_intercept`; substantial dormant viewer code remains. Do not assume F3/Quick View opens it. |
| Storage | Settings moved to `ecommander.json`; thirteen agreed table names use their own JSON files. Relational, secret-bearing and bulk data remains SQLite. |
| Backup/settings exchange | Backup/restore and settings export/import removed. Internal portable-data copying remains; macOS portable mode is refused. |
| Imports | OpenSSH config and Total Commander button bars/user commands remain. Total Commander connection/hotlist/tab and Remote Desktop Manager imports were removed. Shared TC parsing helpers remain in use. |
| Interface | English catalogue only, native menu bar/macOS look; old About settings page and inactive cursor outline removed. |

Login scripts, port forwarding, queue windows, saved selections, error logging, retention and
multi-rename undo are retained features; do not remove them as incidental cleanup.

## Recent completed implementation

### Native drag-out

- `platform/drag_out.rs` now enables AppKit drag sessions in `drag_out/native.rs`.
- Local files/folders and multi-selection are offered as file URLs with Finder icons. A retained
  source and completion callback keep native lifetime/refresh handling on the event-loop thread.
- Native content-view coordinates handle view orientation and Retina scaling. A legacy aggregate
  filename payload supports winit's inbound drops without altering the general clipboard.
- `app/drag/own.rs` recognizes returning selections: copy dialog to the opposite panel, Shift for
  move, nothing on the source panel. Remote selections keep their temporary-fetch workflow.
- **External drag offers copy only**; external move/delete is not implemented.

### Text appearance

- Appearance → Fonts contains `appearance.text_weight` (Regular/Medium/Semibold) and
  `appearance.text_shaping` (Enhanced/Automatic). Defaults: **Regular + Enhanced**.
- Shared labels/file lists use these settings through `theme/typography.rs`, `fonts.rs` and
  `fit.rs`; the Fonts tab has draft previews and the existing live Apply flow.
- The workspace selects Iced features explicitly with defaults disabled, keeping `web-colors`
  off for gamma-correct GPU text compositing. Cargo feature unification has a regression test.
  The lockfile consequently drops unused default-feature dependencies; it also includes native
  interop dependencies and the pre-existing owner version bump.
- Existing saved font choices are preserved. This does not use a CoreText rasterizer; software
  fallback blending and terminal/viewer weights remain unchanged. Visual parity with Double
  Commander has not been established.

### Finder options in context menus

- Local file/folder menus now use AppKit with existing eCommander commands and remapped shortcuts.
- Added Open With, Show in Finder, Get Info in Finder, Share and the dynamic Services submenu.
  Open With lists applications compatible with the entire captured selection.
- A temporary Services responder exposes file/path input and restores the previous responder and
  application Services menu after tracking. Services requiring returned content are not accepted.
- Finder info uses its built-in `Finder/Show Info` service, without AppleScript. Service pasteboard
  writes stay in `clipboard_files.rs` and refuse to replace the general clipboard.
- Native setup failures fall back to the drawn menu; action failures appear on the panel.
  Remote/archive contexts and selections over 500 entries retain the drawn menu.
- Finder Sync extension menus and Finder tag editing are **not** implemented. Service availability
  depends on installed/enabled providers. Open With has no arbitrary application chooser yet.

Other retained completed work: distinct Cmd/Meta bindings, file copy/cut/paste, same-folder paste
renaming, Execute Internal Command (`cm_*` mappings in `COMMANDS.md`), double-click new-tab strip
(visible when multiple tabs are shown), JSON adoption/retention and the build-cache diet script.

## Validation and pending interactive checks

Latest development checks in this session, before the documentation handoff:

- `cargo check -p ecommander --all-targets --offline`: passed.
- `cargo test -p ecommander --offline`: **25 unit tests + 36 repo-lint tests passed**.
- Changed-file formatting checks and `git diff --check`: passed.

Coverage includes app layout, tabs, paste/drop behavior, returning native drags, typography,
font-setting tab placement, context-command/shortcut preservation, native path/anchor/modifier
handling and Objective-C responder selector registration. It does not prove interactive AppKit
behavior. These test results predate the latest version-only bump. The complete workspace suite and strict
CI clippy gate were not rerun for this batch; no builds/tests were rerun for this docs-only pass.

**Live checks remain necessary:** native drag to Finder/other apps, multi-selection/folders,
cancellation/repeated drags, remote fetch timing, returning drops, native menu placement/keyboard
use, Open With, Finder Get Info, Share, Services and focus/menu restoration. Desktop automation
could not access the development executable; an offscreen Metal renderer was unavailable.
The native additions and font appearance therefore remain interactively unverified.

## Known issues and constraints

- Native file/folder chooser, colour picker, clipboard-image reading, native panel icons and
  native shell/Quick Look thumbnails remain unimplemented. File copying still falls back to
  streaming when the native system-copy helper reports unsupported.
- Two-shortcuts-per-command presentation is not implemented: `KeymapRow.keys` is one chord per
  row, although the engine can bind several chords to an action. Relevant files are
  `rc-engine/src/keymap/edit.rs` and `app/settings/shortcuts{,_view}.rs`.
- The Plugins settings page/tab/menu slot remains despite removal of the plugin system.
- `app/palette/reach.json` has 19 stale entries for removed MCP/inventory/plugin/secret-source
  commands. Broad command reachability, dynamic catalogue keys and complete settings-tab
  coverage are not tested; the new tab test only covers the new text settings.
- Inherited formatting drift remains. Many comments still reference removed upstream design
  documents or platform/subsystem code. Treat those references as historical context.
- `scripts/migration-pin.sh` is referenced but absent. Existing migration checksums are immutable.
- Old data-folder adoption drops moved SQLite tables after copying; older builds cannot then
  read that folder. This is intentional, not an invitation to restore removed features.
- Clipboard cut state is process-local: other applications see copies, and Finder-origin cuts
  paste as copies. The known successful clipboard read can emit a system libsandbox warning.
- Foreign-file models (`WindowsFlags`, shortcut/junction kinds, zone metadata, naming rules) and
  the OS-neutral device backend remain. macOS `system_hub()` returns no devices. Removing saved
  shapes or dormant functionality needs an explicit scope decision.
- `app.make_portable` has no current UI entry point; macOS refuses portable mode.
- CI/release workflows target macOS 15; their remote execution status is not verified here.
  Some fuzz targets still reference removed parsers. Release notes/manifests contain upstream
  wording and need review before publishing.
- The existing transitive `block v0.1.6` future-incompatibility warning remains; older dev runs
  also reported the linker `__eh_frame` size warning.

## Decisions to preserve

Keep the engine/GUI boundary, existing VFS/operations infrastructure, per-table storage split,
private atomic writes, immutable SQL migrations, English-only catalogue and Cmd/Ctrl separation.
Do not restore plugins, updater, MCP, other platforms, backup/restore or settings exchange.
Native additions fill platform faces and do not replace Iced or winit's delegate. Releases/version
bumps belong to the owner. `AGENTS.md` contains the operational rules.

## Recommended next steps

1. Verify the native integrations and font rendering in a real macOS run before declaring them
   finished or packaging a release; fix confirmed issues within the existing platform modules.
2. Review the pending diff, including untracked `platform/drag_out/`, `platform/shell_menu/`,
   typography and adjacent test files. Keep the owner's bump/backlog edits separate when staging.
3. Consult `YAPILACAK.md`: terminal/Ghostty and shell-execution work, folder comparison, copy/move
   mask behavior and reported User Command shortcut navigation. These are backlog reports, not
   newly reproduced bugs. Its Finder Get Info/Open With item now has code pending live verification.
4. Address two-shortcut UI and the vestigial Plugins page when requested. Viewer deletion is a
   separate behavior/scope decision, even though the subsystem is currently dormant.
5. Clean stale reachability/fuzz/doc references and strengthen targeted app coverage. Run strict
   workspace clippy/tests and review release notes/workflows before the next release.
