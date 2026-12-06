# eCommander project state

Reviewed against current source, manifests and Git diff on 2026-12-06. Source and diff are authoritative; headless tests do not establish working native UI behavior.

## Handoff snapshot

- Version `0.1.5`, HEAD `928a9c9`. No manifest/lockfile changes. `scripts/set-version.sh --check` passed during this documentation review. Nothing staged at review; no commit or release requested.
- Pending work: default folder selection, Compare Directories internal-selector routing, Copy names, status-message expiry, Escape deselection, inline-rename selection cycling, and removal of Load list file / View Programs. Earlier shortcuts/shared-selection/archive/native work is already tracked in HEAD.
- Include these currently untracked files with their features: engine `commands/panel_list_settings.rs`, `file_filter_tests.rs`; app `file_ops/dialog_tests.rs`, `keys/escape.rs`, `keys/escape_tests.rs`, `status_bar_tests.rs` (app paths under `crates/rcommander/src/app/`).
- Intentional pending deletions: engine `commands/list_file.rs`, `commands/load_list.rs`; app `palette/lists.rs`. Ignore-list behavior formerly in `load_list.rs` remains in `panel_list_settings.rs`.
- Preserve the owner's modified `YAPILACAK.md`; its entries are not confirmed bugs. Recheck Git status/diffs before editing or staging; this snapshot will age.

## Product scope and fork

Retained: dual-panel local/archive/remote management, operation queues, FTP/FTPS/SFTP/SSH, terminals, login scripts, forwarding, workspaces/tabs/themes, search, ordinary comparison, checksums, multi-rename/undo and retention.

This macOS ARM / English fork removed Windows/Linux implementations and packaging, WSL, plugins, self-update, MCP server/CLI/grant UI, inventory, secret-source and structure comparison. Migration 0034 drops removed subsystem tables. Historical comments and some metadata still refer to removed features.

OpenSSH config and TC button-bar/user-command imports remain; TC connection/hotlist/tab and Remote Desktop Manager import UIs do not. About, Plugins and Vault settings pages are absent; vault storage/locking remains. `rc-cert` is standalone. Internal Lister/Quick View is removed: F3 uses `files.viewer` or the macOS default, Alt+F3 bypasses configuration. Archive temporary copies, watched remote write-back, decoded thumbnails, EXIF properties and bounded reads remain.

## Implemented behavior

### Selection, shortcuts and internal commands

- `State::remembered_selection` is one ephemeral name set shared by both panels/all tabs. Save replaces it; Restore replaces the target selection with matching current names when nonempty. Empty memory is a no-op; saving empty clears it. Implicit-source operations can snapshot a nonempty selection into the same record. No path/backend identity or persistence.
- Mark places Save Selection before Restore Selection. `cm_saveselection` maps to `panel.save_selection` with no default key; `cm_restoreselection` maps to `panel.restore_selection`, default NumDivide.
- Settings > Folders: `selection.include_folders` now defaults **true**, label **Select/Unselect Group select folders too**. Stored false values remain false. Mask selection/unselection includes matching folders when enabled; `*.*` includes every folder. The same setting also controls unique-folder selection in Compare Directories.
- Settings > Folders: `selection.escape_deselects_all` defaults **true**, label **The Escape key deselects all files**. Startup and `SettingChanged` tasks update the app live. Plain Escape clears the active file panel's selection after existing prompt/dialog, cancellation and command-line/search handling. Captured keys, modifiers and terminal/tree views do not trigger this deselection.
- Settings > Shortcuts is its own page. User Command, Start menu and Workspace Add Key preselect their targets there. Internal-key entry accepts supported aliases/assignable rows through the existing recorder, locks, conflict confirmation and `keys.overrides`; arbitrary registry/window-only names are not generally bindable.
- Engine `keymap/internal_keys.rs` supplies no-default-key Save Selection, Here archive and toolbar-toggle bindings; standard bindings retain parameters/context.
- `cm_comparedirs` already maps to `compare.select_differences` (Mark > Compare directories, Shift+F2). Execute Internal Command now runs it even after removing its default shortcut; description is Compare Directories. Menu, selector, User Command and reassigned-key behavior are tested.
- Internal actions split comma-separated rows and ignore `CommandRef.params`; Program actions own parameters/placeholders and `?` prompting.

### Clipboard, notifications and rename

- Mark > Copy names is immediately above Copy names with path. Its palette action uses `run_bound(Command::CopyNames)` with `NameFormat::Names`, the same operation as context-menu Copy name. It has no new default shortcut.
- Transient left status messages use `App::show_info` and expire after five seconds through a deadline-keyed subscription. Repeating identical text restarts the deadline; old expiry messages cannot clear a newer message. Startup `notice` and right-side connection indicators retain their separate behavior.
- Inline Rename in place starts with the full name selected. Repeating the menu action or assigned shortcut cycles full name → stem → extension → full name, using the draft's last dot and character offsets. Extension selection excludes the dot; dotless names always select all. Draft edits survive cycling; reopening resets to full selection. Captured/custom keys work. Existing multi-selection rename-mask dialogs remain.

### Removed commands/features

| Removed | Preserved / compatibility |
|---|---|
| Connection-specific panel/SSH themes and their settings/form controls | All panels, tabs and terminals use the application theme; legacy connection theme columns remain for storage compatibility |
| File > Edit Comment, `file.set_comment`, `cm_editcomment`, Ctrl+Z | Read-only `descript.ion` parsing and displayed comments |
| File > Test Archives, `archive.test`, `cm_testarchive`, Alt+Shift+F9 and its job/runner | Ordinary archive read/pack/extract integrity handling |
| Selection save/load to/from files and loading selection from clipboard | Shared in-memory Save/Restore Selection |
| Commands > Load list file, `panel.load_list`, reader/parser, picker routing, errors/catalogue | Ignore-list settings and search-result flat views |
| View > Programs, Ctrl+F11, `FileFilter::Programs`, `filters.programs`, extension-list setting kind/UI | All/Mask filters, saved masks, ignore list and Settings > Programs; old program-only tab filters fall back to All and old shortcut rows become stale |

### Archive and native behavior

- New ZIP/7z packing offers optional password and confirmation fields. ZIP uses AES-256
  with visible filenames; 7z encrypts content and headers. Passwords travel through
  `SecretParam` and task-only queue setup, never serialized commands, job specs or settings.
  Switching to a TAR format clears the password draft. Existing-archive Add is unchanged.

- RAR4/RAR5 reading uses `unrar-rs` with the Rust crypto backend, without an external
  unpacker. Unpack/Unpack Here use the existing queue, password questions, target backend,
  masks and path/link guards; `.rar` also opens in a panel with Enter. Solid RAR5 and encrypted
  content/headers have regression fixtures. RAR writing/updating and multi-volume discovery
  are unsupported. The decoder license is bundled as `unrar-rs-LICENSE`.

- External terminal support: Settings > Terminal has an application path and native `.app` picker, defaulting to macOS Terminal.app (empty also uses the default). `cm_externalterminal` / `terminal.external` opens the active local panel folder through Launch Services; remote/archive/device folders are rejected. The app must support opening folders. Settings are read on each invocation; selector, palette, user commands, toolbar and assigned shortcuts are wired without a default key. Headless tests cover folder selection, settings changes, literal arguments, failures and routing; live application/picker behavior remains to be verified.

- `cm_shellexecute` maps to `file.shell_execute`: the cursor entry is handed to macOS, so local `.app` bundles launch rather than being entered. Internal associations and archive browsing are bypassed; normal Enter behavior is unchanged. Available through the internal selector, palette, User Commands, toolbar and assigned shortcuts, with no default key. Archive/remote file handling retains existing safeguards; remote/archive directories are unsupported.

- Pack/Unpack default to the opposite panel; Here variants to the active panel. All four UI actions prompt and retain `target_panel` through submission. Direct registry operations may enqueue without prompts.
- Menu order: Pack, Pack Here, Unpack, Unpack Here. Toolbar direct/overflow/sub-bar routes, internal selector, User Commands and entry context menus preserve the UI handoff. Internal archive rows emit `WindowRow`.
- The shared toolbar seed uses Here actions. Only exact untouched historical Default bars are upgraded; customized/renamed/other bars remain intact and migration 0033 is unchanged.
- Native menus, visible-row worker icons, row padding/text styling, file clipboard and drag are implemented. Local icons use actual paths; archive/remote icons use types. Generic/Off fallbacks and disabled Iced `web-colors` remain.

## Architecture decisions

Keep Iced/macOS UI in the app, GUI-independent state/dispatch in `rc-engine`, file access/operations in VFS/ops, and stores/secrets in DB/vault. Settings use `ecommander.json`; selected configuration tables use DB-owned JSON; relational/secret/bulk data stays in SQLite. JSON adoption occurs after SQL migrations and makes the adopted data folder incompatible with older builds. See `ARCHITECTURE.md` for the store split and source map; do not add parallel caches or backup/export UI.

## Validation

Pack encryption: 72 app tests and 36 repo lints passed (one live IconServices test ignored).
The pack-related ops filter passed 14 tests, with one external-tools test ignored and one
SFTP test blocked by the environment's socket-bind permission. Encryption tests cover stored
and compressed ZIP, solid/non-solid 7z, header protection, wrong/missing passwords, empty
members, confirmation/format changes, and secret-free command/job serialization. No live
GUI verification or release packaging was run.

RAR addition: workspace/all-targets check, 212 `rc-vfs` tests, 14 extraction integration
tests (including three RAR queue tests), and 36 repo lints passed. `rc-ops --lib` passed
166 tests; two native-trash tests failed because `trashItemAtURL` was denied permission.
RAR4 stored fixtures and independently compressed solid/encrypted RAR5 fixtures are covered;
live GUI unpacking and release packaging were not run.

Latest implementation runs before this documentation-only task:

- `scripts/cargo.sh test -p rc-engine --offline`: **30 passed**, **24 live SFTP tests ignored**.
- `scripts/cargo.sh test -p ecommander --offline`: **64 app tests + 36 repo lints passed**, **1 live IconServices test ignored**.
- Coverage includes removal/legacy-filter fallback, mask filters, menu reachability/order, internal command parity, Escape scope/precedence/settings, transient-message deadline state, rename cycle/current draft/non-ASCII names, and archive round trips. Harness tasks do not prove actual text selection, clipboard delivery, wall-clock expiry or native focus behavior.
- Workspace/all-targets check passed at the earlier handoff, **not rerun against this session's pending diff**. Version check passed again during this review. No implementation tests were rerun for documentation-only changes.
- Earlier ops runs reported restricted native-trash permission failures and FTP/SFTP test-server socket-bind failures; this is not an unrestricted full ops-suite pass.
- Builds ran sequentially because `flock` is unavailable here. Existing transitive `block v0.1.6` future-incompatibility warning remains. No release/package, notarization, CI or live app verification in this session.

## Open issues and next steps

1. Interactively verify rename selection/focus from native menu and shortcuts, edited drafts, Unicode/edge-dot names, Enter/Escape; Escape preference startup/live apply; Copy names clipboard output; and five-second message expiry/replacement. Current tests cover state and routing without a window.
2. Quick Look's previously reported JPG failure remains unverified. Responder/data-source lifetime code exists; selector tests do not prove preview display, multi-item navigation, repeat open/close or focus restoration. Check on an unrestricted Mac with a usable key/main window.
3. Verify Finder icon fidelity/scrolling/live modes, F3/Alt+F3, native context-menu actions, repeated/cancelled/remote drags and text rendering. Command-environment IconServices placeholders do not establish a production bug.
4. File/folder and colour dialogs and image-clipboard reading remain unavailable/stubbed; device hub exposes no portable devices. Quick Look thumbnail generation is absent. Cut tracking is process-local; Finder-origin file pastes are copies.
5. `WindowRow` carries only a name and is delivered against the then-active panel; multi-row execution does not wait for dialog confirmation. Other window-key-only selector rows may do nothing.
6. Stale inventory entries remain in `app/palette/reach.json`; `fuzz/Cargo.toml` still references removed `rc-mcp`. Clean these only in a scoped follow-up, not by inferring supported functionality from old comments.
7. Reproduce backlog reports before fixing them; earlier Terminal/Ghostty, comparison, Shell Execute, masks and external-tool reports remain unverified. Run workspace/all-targets and unrestricted native/network checks before a requested release. Preserve the current diff and include new modules/tests when committing.
