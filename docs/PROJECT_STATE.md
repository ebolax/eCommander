# eCommander project state

Reviewed against current source, manifests and working diff on 2026-12-06. Source and diff are authoritative. Automated tests do not establish working native UI behavior.

## Working tree at handoff review

- Workspace version: `0.1.5`. No current manifest/lockfile diff; version consistency was rechecked during this documentation update. This is the pre-commit handoff snapshot; recheck Git status in a new session. No release was requested.
- Pending implementation changes cover internal-command shortcuts, Shortcuts navigation, shared Save/Restore Selection, aliases/menu order and the removals below. Earlier archive-dialog, native-icon and Quick Look implementations are already tracked; do not reuse old untracked-file lists.
- Include these currently untracked files with their features: `crates/rc-engine/src/commands/{archive_tests,selection_tests}.rs`, `crates/rc-engine/src/comments_tests.rs`, `crates/rc-engine/src/keymap/{internal_keys,internal_keys_tests}.rs`, `crates/rcommander/src/app/settings/shortcuts/{internal,internal_tests}.rs`, `crates/rcommander/src/app/settings/shortcuts_tests.rs`.
- Tracked deletions are intentional: engine `commands/selection_files.rs`, ops `src/archive_test.rs` and `tests/ops/archive_test.rs`. Shared selection behavior now lives in `commands/selection.rs`.
- Preserve the owner's modified `YAPILACAK.md`; its reports are not verified bugs. Recheck status before staging and avoid blanket staging.

## Product scope and fork changes

- Retained: dual-panel local/archive/remote management, queues, FTP/FTPS/SFTP and SSH, terminals, login scripts, forwarding, workspaces/tabs/themes, search, ordinary comparison, checksums, multi-rename/undo and log retention.
- This macOS ARM/English fork removed Windows/Linux implementations/packaging, WSL, plugins, self-update, the MCP server/CLI/grant UI, inventory, secret-source and structure-compare subsystems. Migration 0034 drops removed subsystem tables. Historical comments/helpers still mention them.
- OpenSSH config and TC button-bar/user-command imports remain; TC connection/hotlist/tab and Remote Desktop Manager import UIs do not. About, Plugins and Vault settings pages are absent; vault locking/storage remains. `rc-cert` is standalone.
- Internal Lister/Quick View is removed. F3 uses `files.viewer` or the macOS default; Alt+F3 bypasses configuration. Archive temporary copies, remote watched write-back, decoded thumbnails, EXIF properties and bounded file reads remain.

## Current implementation

### Shortcuts and internal commands

- Settings > Shortcuts is a standalone page. User Command, Start menu and Workspace Add Key actions open it with the target preselected. Its Enter/Escape/list-key handling checks `Page::Shortcuts`.
- “Add Key for a Internal Command...” accepts supported `cm_*` aliases or assignable canonical keymap row names. Record key uses the existing locked-key checks, conflict confirmation, Escape cancellation and draft; OK/Apply persist `keys.overrides` and apply the keymap. Unsupported/window-only names are rejected; this is not a general arbitrary-command binder.
- `keymap/internal_keys.rs` supports no-default-key Save Selection, Pack Here, Unpack Here and toolbar-toggle rows. Standard templates retain their parameters/context.
- Internal actions accept comma-separated rows and ignore `CommandRef.params`; Program actions own parameters/placeholders and `?` prompting. Keep engine execution, Execute Internal Command and toolbar routing aligned.

### Selection

| Alias | Registry command | Behavior |
|---|---|---|
| `cm_saveselection` | `panel.save_selection` | Replace the shared in-memory name set |
| `cm_restoreselection` | `panel.restore_selection` | Restore matching entries in the target/active panel |

- Mark menu places Save Selection immediately before Restore Selection. Both aliases work through Execute Internal Command, User Commands and shortcuts; Save has no invented default key, Restore defaults to NumDivide.
- One engine `State::remembered_selection` serves both panels/all tabs. It stores exact entry names, not full paths/backend identities; flat-view names may contain relative paths. It is not persisted across application restarts.
- A nonempty record replaces the target selection with its intersection with current entries; missing names are skipped, and no matches clears the selection. An empty record leaves the target selection alone. Saving an empty selection clears the record.
- File-operation snapshots can overwrite the same record when sources are implicit and the source selection is nonempty. Panel/tab/folder switches do not own or reset the record.

### Removed features

- File > Edit Comment: `file.set_comment`, `cm_editcomment`, Ctrl+Z, editor dialog and comment-writing/encoding-preservation code are removed. Existing `descript.ion` comments still display in Properties and comment columns through read-only parsing.
- File > Test Archives: `archive.test`, `cm_testarchive`, Alt+Shift+F9, `JobKind::TestArchive`, runner/reporting and feature-specific tests are removed. Ordinary archive reading/packing/extraction and their integrity/error handling remain.
- Mark > Save Selection to File, Load Selection from File and Load Selection from Clipboard: menu/dialog routes, engine commands, selection import/export code and selection-loaded/written results/events are removed. The separate `panel.load_list` command remains; its bounded reader/parser is still needed, but its menu uses the unavailable native file picker.

### Existing archive/native behavior

| Action | Alias | Initial destination |
|---|---|---|
| Pack / Unpack | `cm_packfiles` / `cm_unpackfiles` | Opposite panel |
| Pack Here / Unpack Here | `cm_packfileshere` / `cm_unpackfileshere` | Active panel |

- All four UI actions open options dialogs and retain `target_panel` through submission. File menu archive order: Pack, Pack Here, Unpack, Unpack Here. Direct registry pack/extract operations can enqueue without prompting.
- Toolbar, internal selector, User Commands and entry context menus route archive UI actions appropriately; engine internal rows publish `WindowRow`. Native/drawn entry menus share Here actions. Background menus do not offer them.
- Default toolbar uses Here actions; only exact untouched historical Default bars are upgraded. Customized/renamed/other bars remain untouched; migration 0033 is unchanged.
- Native context-menu actions, worker-loaded file icons, live row padding/text styling, file clipboard and native drag are implemented. Local icon requests use real paths; remote/archive requests use types. Native/Generic/Off fallbacks and disabled Iced `web-colors` remain.

## Validation and limits

Latest implementation validation before this documentation-only edit, on version `0.1.5`:

- `scripts/cargo.sh test -p rc-engine --offline`: **28 passed**, **24 live SFTP tests ignored**.
- `scripts/cargo.sh test -p ecommander --offline`: **50 app tests + 36 repo lints passed**, **1 live IconServices test ignored**. Includes cross-panel selection, menu order, internal selector/User Command/shortcut parity, shortcut recording/navigation and existing archive round trips.
- `scripts/cargo.sh check --workspace --all-targets --offline`: passed. `scripts/set-version.sh --check`: passed again during documentation review.
- Earlier affected ops validation: **166 unit tests passed**; **2 native trash tests failed with permission errors**. Memory-profile tests: **2 passed**. Ops integration: **203 passed, 2 ignored**; **16 FTP/SFTP tests failed because local test-server socket binds were denied**, then were excluded in a passing rerun. This was not an unrestricted full ops-suite pass.
- The wrapper lacks `flock` here; builds were run sequentially. Existing transitive `block v0.1.6` future-incompatibility warning remains. No release/package, notarization, CI or live app verification was performed in this session.

## Known issues and next steps

- Quick Look's previously reported JPG failure remains unverified. The retained responder/data-source lifecycle is implemented, but selector tests do not prove preview display, multiple items, repeated open/close or focus restoration. Verify on an unrestricted Mac with a usable key/main window.
- Verify Finder icon fidelity/scrolling/live modes, F3/Alt+F3, native menu actions, drag cancellation/repeat/remote timing and text rendering interactively. IconServices placeholders in the command environment are not proof of a production bug.
- Native file/folder and colour dialogs and image-clipboard reading remain stubs; the macOS device hub exposes no portable devices. Quick Look thumbnail generation is absent. Cut tracking is process-local; Finder-origin file pastes are copies.
- `WindowRow` carries only a name; the app uses the active panel at delivery. Multi-row internal execution does not wait for dialog confirmation. Window-key-only rows outside explicit selector handling may do nothing.
- Stale inventory/MCP entries remain in `app/palette/reach.json`; `fuzz/Cargo.toml` still references removed `rc-mcp`. Historical source comments also mention removed platforms/features. Do not infer active functionality from those references.
- Backlog items for Terminal/Ghostty, folder comparison, Shell Execute, copy/move masks and external archivers/rclone need reproduction and scoped follow-up. The Add Key-to-Keyboard report is addressed in source/tests even though it remains in the backlog.
- Next: pick the owner's next feature/reproduced issue, preserve the current diff, include new tests/modules when committing, and perform unrestricted native/network checks before a requested release. Keep the established crate ownership and SQLite/settings/per-table-JSON split.
