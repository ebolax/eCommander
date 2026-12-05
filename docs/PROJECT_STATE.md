# eCommander project state

This describes the implementation after removal of the internal viewer. Read the workspace version from `Cargo.toml`; keep any pending owner version bump and `YAPILACAK.md` edits separate from feature commits.

## Product and fork scope

- Retained: dual-panel local/archive/remote file management, queues, SSH/FTP/FTPS/SFTP, local and SSH terminals, login scripts, port forwarding, themes, workspaces, tabs, search, comparison, checksums and multi-rename/undo. Queue windows, saved selections, error logging and retention are still features.
- macOS Apple Silicon and English only. Windows/Linux platform code and packaging, WSL, plugins, self-update and the MCP server/CLI/grant UI were removed. Some engine `mcp_*` stubs and historical references remain. Inventory, secret-source and structure-compare subsystems were removed (migration 0034); ordinary comparison remains.
- Settings moved to JSON, alongside thirteen separate table files; SQLite still holds relational, secret-bearing and bulk data. Legacy adoption drops the moved SQLite tables only after copying. Older builds cannot read an adopted folder. Backup/restore and settings export/import are removed; portable-data copying remains internal, and macOS refuses portable mode.
- OpenSSH config import and Total Commander button-bar/user-command imports remain. Total Commander connection/hotlist/tab and Remote Desktop Manager imports were removed. Shared import parsing, including foreign paths, remains useful. About, Plugins and Vault settings pages are gone; vault storage and locking still exist.

## Implemented in the current tree

- **External viewing only:** internal Lister, Quick View, Appearance → Viewer, viewer fonts, internal commands and bindings were removed, including the old default Ctrl+Q and Shift+F3 bindings. F3 uses **Settings → Programs → External viewer** (`files.viewer`) or the macOS default if unset; Alt+F3 always uses the macOS default. Archive temporary copies and remote watched copies are still supported. Thumbnails, EXIF in Properties, bounded `files.read_*` engine commands, shared decoding and SSH command output remain. Standalone `rc-cert` is no longer linked by the app or engine.
- **Native drag-out:** local selections, including folders and multiple items, use AppKit file URLs and Finder icons; the drag pasteboard has an aggregate compatibility payload for winit drops. External destinations are offered copy only. Drops returning to the opposite panel use the copy dialog (Shift for move); dropping back on the source does nothing. Remote drag uses the temporary-fetch workflow.
- **Native context menus:** eligible local selections keep eCommander commands and add Open With, Show in Finder, Get Info in Finder, Share and Services. Open With intersects compatible apps for the captured selection. Services temporarily install a responder and accept file/path input without returned content. Invalid/remote/archive selections, more than 500 entries or native setup failure use the drawn menu. No Finder Sync menus, Finder tag editing or arbitrary app chooser.
- **Appearance and keyboard:** selectable Regular/Medium/Semibold weight and Enhanced/Automatic shaping for shared labels and lists (defaults Regular + Enhanced), with draft previews. `appearance.row_height_padding` (`-8..=24`, default `0`) changes both panels' row spacing live without changing font or icon size. `web-colors` is off for gamma-correct GPU text blending. Cmd and Ctrl are distinct; file copy/cut/paste and same-folder duplication use the existing engine flow. `COMMANDS.md` lists current `cm_*` mappings.

## Validation and remaining gaps

- Latest viewer-removal checks: `cargo check --workspace --all-targets --offline`, `cargo test -p rc-engine -p ecommander --offline` (19 engine, 27 app and 36 repo-lint tests passed; 24 live-server tests skipped), `git diff --check`, and `scripts/set-version.sh --check`. The transitive `block v0.1.6` future-incompatibility warning remains.
- Live macOS verification remains outstanding: F3/Alt+F3 launching, Finder drag/drop including cancellation/repeat and remote timing, native context-menu actions and focus restoration, and text rendering. Headless checks do not establish native behavior or visual parity with another file manager.
- Native file/folder picker, colour picker and image clipboard remain stubs. Native panel icons and shell/Quick Look thumbnails are absent; app-decoded thumbnails and Finder icons in native drags/menus are separate. System file-copy helper can fall back to streaming. Clipboard cuts are process-local; Finder-origin cuts paste as copies.
- The engine permits multiple chords per action, but shortcut UI still presents one chord per row (`keymap/edit.rs`, `app/settings/shortcuts{,_view}.rs`). `app/palette/reach.json` still has entries for deleted subsystems, and reachability, dynamic catalogue keys and settings-tab coverage are not exhaustive. Some fuzz targets and release material still reference upstream or removed areas. CI/release execution has not been verified here.
- Foreign file metadata and parsing remain intentionally. macOS's device hub returns no devices; no app entry point for portable mode. The backlog's terminal/Ghostty, shell execution, folder comparison, copy/move mask and User Command shortcut reports are not confirmed bugs without reproduction.

## Next steps

1. Verify the recent behavior interactively on Apple Silicon before packaging. Fix reproduced issues in the owning module.
2. Review the pending diff, including new/moved `file_content` and thumbnail decoder files. Keep the owner's version and backlog edits separate when staging.
3. Pick the next feature or reproduced bug with the owner. Before release, review stale reachability/fuzz/release references and run the relevant workspace checks and live tests.
