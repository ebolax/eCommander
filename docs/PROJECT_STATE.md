# Project State

Snapshot: 2026-12-04, commit `1bfb901` (`tabs: a double click beside the tabs opens a new tab`).
The working tree carries the owner's uncommitted `Cargo.toml`/`Cargo.lock` bump to **0.0.8** and
their edits to `YAPILACAK.md`; both are theirs, not part of any task. Committed version is 0.0.7.
Git history starts at `deb3092`; `docs/` was last written against `e559bfc` (release 0.0.5), and
`a6ce155` (imports removed, internal-command dialog) landed after that snapshot.

Counts, verified from the source: 15 crates (`crates/*`; the binary's package is `ecommander`, the
crate directory is still `crates/rcommander`), 44 command groups with **296** command ids, 32
migration files (up to 0034, all pinned), 8 settings-schema pages / 11 dialog pages / **189** rows
in `SETTINGS`, 5 retained tables, **3444** keys in the single `locales/en.json`, 13 JSON table
file names beside `eCommander.db`, 15 tables in a live database, 374 files under `app/`, 29
`DialogWindow` places, 250 `reach.json` rows (19 stale), 39 `repo_lints` tests.

Verified current state:

```
cargo check --workspace --all-targets        → 0 errors, 0 code warnings
                                            (1 manifest warning: rc-engine's unused roxmltree)
cargo test --workspace                       → 1853 passed, 0 failed, 26 ignored
cargo test -p ecommander --test repo_lints   → 39 passed, 0 failed
cargo run --bin ecommander                   → window opens; the error log holds only the three
                                               clipboard rows an earlier build wrote, none since
```

## What this fork is

A macOS Apple Silicon-only fork of rCommander, rebranded to eCommander, English-only and stripped
of the subsystems the owner does not use. The upstream release it branched from was 0.28.0; a copy
of that source is at `/Users/ebolax/Google Drive/Temp/rCommander-0.28.0.zip` (the only remaining
reference for deleted subsystems).

## Modifications to the upstream codebase

### Removed subsystems

| Subsystem | What went |
|---|---|
| **Branding** | `rCommander`/`rcommander` → `eCommander`/`ecommander` in manifests, code, locales, scripts. Bundle id `com.ebolax.ecommander`. SVG and `.ico` brand assets deleted; the `.icns` is built from `eCommander-icon.png` only. |
| **MCP / AI agent server** | The whole `rc-mcp` crate, `rcommander mcp` subcommand, token, audit log (migration 0023 deleted), policy and grant UI, question/confirmation windows, `Engine::dispatch_mcp`, `attach_read_judge`, `effective_class`, MCP events. `rc-engine/src/mcp_{questions,pins,judged,grants}.rs` remain as small stubs still used by `commands/*`. `rmcp`/`axum` are no longer dependencies, though `Cargo.toml` still carries their comments. |
| **Settings → About** | `app/settings/about/`, `Page::About`, its menu and palette entries. The window icon moved to `app/settings/logo.rs`. |
| **Windows / Linux packaging** | `crates/rc-tc-host`, `packaging/`, the Windows/Linux packaging and release scripts, `winsafe`, `windows`, `windows-sys`, `winreg`, `x11rb`, `embed-resource`, `resvg`, `uuid`, `.cargo/config.toml`. |
| **Lister / Quick View** | View menu entry removed; `viewer_intercept` returns no effects for `ViewFile`/`QuickView`, so no Lister ever opens. `app/viewer/` (~7000 lines) remains dormant; see Architectural decisions. |
| **Plugin system** (`535ead9`) | Crates `rc-plugin-*`, the four bundled plugins, `rc-engine/src/{plugins,plugin_admin}`, `registry/plugins.rs`, its dispatch arms and schema rows, the Settings→Plugins content, `app/viewer/plugin.rs`. Tables dropped by migration 0034. `rc-text` replaced `rc-plugin-text`'s decoder. |
| **Self-update** (`535ead9`) | Crate `rc-update`, `rc-engine/src/updates*`, `registry/update.rs`, `app/update_ui*`, the `update_cli` subcommand, the status-bar notice, the Updates page, `EngineEvent::Update*`, and the `wasmtime`/`ed25519-dalek`/`semver`/`toml`/`reqwest`/`wit-*` dependencies. Portable-mode code was **kept**, moved to `rc-engine/src/installation/`. |
| **Inventories, secret sources, structure compare** (`535ead9`) | `rc-engine/src/{inventory,secret_sources}`, `compare/structure.rs`, their registry groups, dispatch arms, schema rows and app modules, `rc-db/src/{inventory,secret_sources,plugins}.rs`. Tables dropped by migration 0034. `SettingKind::Source`/`Proxy` removed. |
| **Settings to JSON** | Settings moved from the SQLite `settings` table to `ecommander.json` beside the database. |
| **Backup and restore** (2026-12-03) | `rc-db/src/{backup,restore}*.rs` and their tests, `Db::backup_to`/`restore_from`, `apply_pending_restore`, `prune_backups`, `BACKUP_DIR`, `DataLocation::backups()`, the internal settings rows API; engine `commands/database.rs`, `registry/backup.rs`, its dispatch arm and schema row, `Outcome::DatabaseBackup`/`RestoreStaged`, `EngineError::Backup`; app `backup_cli.rs`, `console.rs`, the `ecommander backup` subcommand, the dialog's Backup and Restore tabs, the start-up restore step; 32 keys. Kept and renamed: `backup/private_file.rs` → `rc-db/src/private_file.rs`. |
| **Languages other than English** (2026-12-03, retires RC-100-47) | `locales/{de,fr,es}.json` and `src/locale.rs` (`Lang`, the `appearance.language` row, the POSIX and `sys_locale` lookup); `i18n.rs`'s per-language catalogues, `fill_in`, the language-aware plural rule; `Counted`'s language field; `format::{marks,count_in}`; `repo_lints/typography.rs`. Kept: the key machinery, the plural pairs, `format::date_pattern`, `platform/locale_format.rs` (system **region**), `sys-locale`, `repo_lints/no_german.rs`. |
| **Settings export and import** (2026-12-03, retires RC-080-19) | `rc-engine/src/exchange.rs` + `exchange/`, the ten `commands/exchange_*.rs`, `config.export`/`config.import`, `Outcome::ConfigExported`/`ConfigImported`, `EngineError::Exchange`, `SettingPage::Exchange`, `rc-vault/src/envelope.rs`, the app's `database_dialog*` (1366 lines), `Message::Database`, `Effect::Database`, `DialogWindow::Database`, `Surface::Database`/`Action::Exchange`, Settings → Import/Export; 111 keys. Kept: portable mode's data move (`Db::copy_data_to`, `app.make_portable`, no button for it), the `exchange.installation` origin marker, `private_file`. |
| **Total Commander and Remote Desktop Manager imports** (`a6ce155`, 2026-12-04) | `commands/{tc_import,rdm_import}.rs`, `import/{rdm,rdm_report,total_commander_{load,apply,look,look_apply,commands_apply,commands,report}}.rs`, the `import.*` registry commands and their dispatch arms, the two Configuration menu entries, the button bar's browse fields for `wincmd.ini`/`wcx_ftp.ini`/`.rdm`, three `reach.json` rows and 86 keys. Kept: `connections.import_ssh_config`, and `import/{tc_ini,tc_password,total_commander,total_commander_commands,total_commander_path}.rs` - the button bar import (`button_bars/import.rs`) and `%VAR%` expansion (`user_commands/run.rs`) still use them, with `#[allow(dead_code)]` on what nothing calls (`tc_password::{DelphiRandom,decode_bytes,reveal}`, `tabs/imported::add_imported_tabs`). |
| **UI trims** | Toolbar Quick View button removed from the default button bar, the glyph table and migration 0033's stored bar. The inactive panel's cursor outline removed (`theme::row`). |
| **`keys.macos_cmd_as_ctrl`** (2026-12-04) | The setting, `MACOS_CMD_AS_CTRL_KEY`, `SettingPage::Keyboard`'s row, `rcommander::keymap::{set_cmd_as_ctrl,CMD_AS_CTRL,cmd_as_ctrl}` and its two keys. Cmd is a modifier of its own now; see the next section. |

### Added: macOS-native keys, pasteboard and file operations (2026-12-04)

- **`Chord.meta`.** `rc-engine/src/keymap.rs` gained `meta`, read from `modifiers.logo()` in
  `rcommander/src/keymap.rs::chord`. It parses from `Meta+`/`Cmd+`, prints as `Meta+`, and is part
  of equality, hashing, `matches()` and `is_plain()`. `mac_label(text)` lost its `cmd` parameter and
  now prints ⌃ for `Ctrl+` and ⌘ for `Meta+`, in Apple's order ⌃⌥⇧⌘.
- **`keymap/default.json`** binds `Meta+C/X/V` (clipboard window keys), `Meta+A`, `Meta+T`,
  `Meta+W`, `Meta+Shift+P` (palette) and `Meta+F` (connection manager); the Total Commander
  bindings keep `Ctrl+`. The file is one list for all platforms - on a Windows/Linux build those
  mean the Windows key (macOS ARM is the only supported target).
- **`Keymap::locked`** no longer treats `Alt`+letter as a window access key on macOS, where Option
  types a character; the `cfg!(target_os = "macos")` branch in `keymap/edit.rs` holds it.
- **The clipboard answers Meta as well as Ctrl** (`app/drag/clipboard.rs::clipboard_key`), and Meta
  never types a character into the command line or the quick search (`app/cmdline/keys.rs`:
  `typed_text`, `start_search`, `line_key`).
- **`platform/clipboard_files.rs` is the only pasteboard code**: `arboard` on macOS, `CF_HDROP` on
  Windows, nothing on Linux. `AVAILABLE` is true on both Windows and macOS. It hands arboard **plain
  paths** - the macOS backend canonicalizes them and builds the `NSURL`s itself, so a `file://`
  prefix makes every path fail and the write returns `ConversionFailure`. `arboard`'s builder carries
  one format per operation and `Set::text` clears the contents, so a cut cannot be marked on the
  pasteboard: `last_cut()` remembers what this app cut and a paste moves only those same paths. A
  cut made in the Finder therefore pastes as a copy.
- **A paste of files that already lie in the target folder duplicates them** as `name (2).ext`
  (`8d83644`). `app/drag/dropped.rs::Origin` tells a drop (a file dropped where it lies is nothing,
  as in the Explorer) from a paste; a paste keeps the same-folder sources and submits `ops.copy_to`
  into that folder with `ConflictChoice::Rename`. `rc-ops`'s `check_placement` takes a `duplicates`
  argument for exactly that case (`queue/placement.rs`, threaded from `Queue::check`); a move onto
  itself and a directory into itself stay refused.
- **A double click on the empty strip beside a panel's tabs opens a new tab** (`1bfb901`):
  `TabsMessage::NewTab(PanelId)` → `app/tabs/new_tab.rs::new_tab`, which activates that panel and
  runs its `tabs.open`. The strip is the row's last child, so it holds only what the tabs leave. The
  row is only drawn with two tabs or more, so with a single tab there is no strip to click.
- **`app/internal_command.rs`** (`a6ce155`): the Execute Internal Command dialog, `DialogWindow::
  InternalCommand`, menu slot `commands.execute_internal`, listing the 77 `cm_*` names of
  `user_commands/tc_names.rs`; running one dispatches the Command of the keymap row it maps to.
  `COMMANDS.md` documents the table.
- Earlier additions stand: `crates/rc-text`, `rc-db/src/settings.rs`, `json_store.rs` + `migrate.rs`
  + `timestamp.rs`, migration 0034, `app/zoom_strip.rs`, `EngineError::PortableRefused`,
  `Engine::get_json_prefix`, `scripts/target-diet.sh`.

### Storage split: files beside the database

Unchanged from the 2026-12-03 decision. Thirteen table names crossed over (`themes`, `button_bars`,
`column_sets`, `workspaces`, `tabs`, `dir_history`, `dir_frequent`, `hotlist`, `known_hosts`,
`revoked_host_keys`, `tls_certificates`, `user_commands`, `start_menu_items`) as twelve
`migrate::Tables` groups; `Tabs` covers `tabs` and `dir_history`. Each file is
`{ "version": 1, "rows": [...], "next": n }`, written atomically and privately (0600) through
`private_file::write_private_file`; a table with no rows writes no file. `json_store.rs` is the
store, `json_store/file.rs` the format, `migrate.rs` the move and the drop, `retention/prune.rs`
the sweep of both sides.

Still in SQLite, by decision: `connections`, `connection_folders`, `connection_forwards`,
`connection_session_prefs`, `credentials`, `saved_queues`, `saved_queue_entries`, `transfer_jobs`,
`login_scripts`, `login_script_secrets`, `rename_log`, `error_log`, `vault_meta`, and the `settings`
table (its `db.settings_migrated` marker; the live folder here holds no row at all).

## Completed on 2026-12-04, verified

- `internal_command.rs`'s row layout made proportional (4:3:4) with a headless-renderer layout test
  (`app/internal_command_tests.rs`) - the first unit test the `rcommander` crate has had in this fork.
- Seven more app tests: `app/drag/dropped_tests.rs` (five, drop versus paste) and
  `app/tabs/new_tab_tests.rs` (two, the double-click strip), both on `app/harness.rs`.
- rc-engine's five `dead_code` warnings silenced with `#[allow(dead_code)]` and a reason naming
  what kept the code (`import/tc_password.rs`, `tabs/imported.rs`).
- `AGENTS.md` corrected and extended: real counts, the tests section, a Keys-and-pasteboard block,
  the OpenSSH-only import sentence, and the rule that `YAPILACAK.md` is never deleted.
- macOS keymap and pasteboard work as above; `cargo run --bin ecommander` is free of our own
  warnings, and `cargo test --workspace` is green.

## Known issues

1. **`cargo fmt --all` still fails.** 24 `mod windows;` / `mod x11_dialog;` declarations remain for
   files deleted with the platform support, and rustfmt resolves `mod` regardless of `cfg`. It also
   rewrites a module's children: a `--check` over `app/tabs.rs` reports trailing-newline nits in
   seven child files that are in `HEAD` as they are. Format leaf files only, and use
   `rustfmt --edition 2024`.
2. **The app crate is barely tested.** Three `*_tests.rs` exist now (see Completed); the 25 modules
   the old comments cite are still gone. `error.`/`keys.`/`menubar.`/`setting.` catalogue keys,
   `reach.json` and the Appearance tab list in `app/settings/tabs.rs` are not machine-checked.
3. **`reach.json` carries 19 rows for commands that no longer exist** - verified:
   `inventory.*` (4), `mcp.*` (2), `plugins.*` (8), `secrets.*` (5). Rows for a missing command are
   ignored at run time.
4. **Vestigial Settings → Plugins page.** `Page::Plugins`, `SettingPage::Plugins`, the
   `settings.plugins` menu slot and `Tab::Installed` remain; the page has zero schema rows.
5. **Dead platform scaffolding.** ~142 `cfg(windows)` / `cfg(not(windows))` blocks,
   `rc-term/src/wsl*.rs`, `rc-vfs/src/wsl.rs`, `rc-ops` Windows branches, and the Configuration
   menu's `wsl.refresh` slot; the Settings Themes page still has `themes_page/wsl.rs` and
   `schema/wsl_themes.rs`. They compile out on macOS.
6. **CI and scripts still reference removed work.** `.github/workflows/ci.yml` has a wasm32/clippy
   job for `-p rc-plugin-*`, `release.yml` references plugin packaging, `scripts/cargo.sh` documents
   an `xwin windows-msvc` example, `scripts/tests/{package.sh,plugin-sdk.sh}` test scripts this fork
   deleted, and `scripts/lib/package.sh` still stages an empty `Contents/Resources/plugins/`.
7. **`app.make_portable` has no entry point.** The command, `commands/portable.rs` and
   `Db::copy_data_to` stayed with `#[allow(dead_code)]` markers; portable mode is refused on macOS.
8. **Non-code build warnings.** Dev builds print `ld: __eh_frame section too large`; `block v0.1.6`
   is a future-incompat from a transitive `objc` dependency; `rc-engine/Cargo.toml` declares
   `roxmltree` unused since the XML import code went.
9. **`rust-toolchain.toml` lists 5 targets** although only `aarch64-apple-darwin` is supported.
10. **Stale prose.** Several `Cargo.toml` `description` fields still say "rCommander", `rc-cert`
    says "for the built-in viewer", comments in ~35 files cite `docs/{design,performance,plugins,
    readme}.md` and `docs/security/remote.md`, none of which came into this fork. `CHANGELOG.md` is
    currently the owner's three-line Turkish scratch list, `RELEASE-NOTES.md` still describes
    upstream releases.
11. **The moved tables are dropped at open - a one-way door for the folder.** See `migrate.rs` and
    AGENTS.md; not a migration on purpose (a `DROP TABLE` migration would run before `adopt` reads
    the rows).
12. **`scripts/migration-pin.sh` does not exist** although `tests/migration_checksums.rs` and
    `rc-db/src/lib.rs` name it. Pin by hand with `shasum -a 384`.
13. **Two shortcuts per command is not implemented** (the owner's "2 kısayol olacak"). An attempt on
    2026-12-04 that gave `KeymapRow` a `primary_key`/`secondary_key` pair and reshaped the Shortcuts
    tab was **reverted at the owner's request** (`git reset --hard` before `fcf6942`), so
    `KeymapRow.keys` is still one chord and the tab still shows one row per key binding. The engine
    already binds several chords to one name; only the tab's presentation and its buttons assume one
    key per row. Re-start from `rc-engine/src/keymap/edit.rs::rows()` and
    `app/settings/shortcuts{,_view}.rs`.
14. **A macOS cut is not visible to other programs.** `clipboard_files::last_cut` is process state,
    so the Finder and other apps always see a copy, and a paste of a cut made elsewhere copies.
15. **`libsandbox` writes `sandbox_extension_consume failed: 1 (Operation not permitted)` to stderr**
    when the file list is read back from the pasteboard in this unsandboxed, ad-hoc-signed build.
    Verified to come from the read, not the write, and from the system, not from `arboard`. The read
    succeeds. Only visible when the app is started from a terminal.

## Architectural decisions taken

- **Disable rather than delete** was used for the Lister/Quick View: `viewer_intercept`
  short-circuits and `app/viewer/` remains dormant, with `#[allow(dead_code)]` and a reason. Only
  the four files with no live caller at all were deleted (`viewer/{cert,cert_words,credentials,exif}.rs`).
- **`Db`'s settings API was kept unchanged** (`get`/`set`/`delete`/`get_json_many`); only its
  implementation moved to the file, so no engine or app call site changed.
- **`ecommander.json` is settings only**; every table that changes at run time gets its own file, so
  editing a setting cannot race a state write.
- **The file store keeps no transactions.** A change touching two tables is two writes; the ones
  that need all-or-nothing stayed in SQLite.
- **English only, and no settings exchange** (owner, 2026-12-03). `catalogues` makes a second
  catalogue fail.
- **Cmd is Meta, not Ctrl** (owner, 2026-12-04). The `cmd_as_ctrl` translation was removed rather
  than kept behind a setting, so `Chord` grew a field and the standard map changed for the common
  editing commands. `default.json` is one map for every platform; a Windows or Linux build would
  need its own, and macOS ARM is the only supported target.
- **The pasteboard stays behind one module** (`platform/clipboard_files.rs`), so `arboard` never
  reaches the app layer, and the cut mark it cannot store is kept in that module rather than in
  engine state.
- **`incremental = false` for dev builds** and `scripts/target-diet.sh` for the rest.
- **Step 2 of the cleanup was declined by the owner.** Login scripts, port forwarding, the queue
  window, saved selections, the error log, retention and multi-rename undo all stay.
- **Releases are the owner's.** Version bumps happen when the owner asks, via
  `scripts/set-version.sh`, and only `scripts/package-macos.sh` produces a bundle.

## Recommended next steps

1. The owner's open list in `YAPILACAK.md` (do not delete that file): macOS native drag & drop,
   Finder Get Info and Open With, terminal improvements, folder comparison.
2. Two shortcuts per command in Settings → Shortcuts (Known issues 13): the engine needs no change,
   the tab's row model and buttons do.
3. Delete the stale `mod windows;` / `mod x11_dialog;` declarations (or add stubs) so
   `cargo fmt --all` and `cargo clippy --all-targets` work again (Known issues 1).
4. Clean CI and scripts, and drop the empty `plugins/` staging (Known issues 6).
5. Drop `roxmltree` from `rc-engine/Cargo.toml` - the only build warning that is ours (Known 8).
6. Trim `rust-toolchain.toml` to `aarch64-apple-darwin` (Known issues 9).
7. Remove the vestigial Settings → Plugins page and its slot (Known issues 4); the WSL and
   `cfg(windows)` scaffolding is behaviour-visible, so ask first (Known issues 5).
8. Decide what holds the app's untested lists: restore a `repo_lints`-style check for
   `error.`/`keys.`/`menubar.`/`setting.` keys and `reach.json`, or state that the lints alone are
   the contract. Either way prune the 19 stale `reach.json` rows (Known issues 2, 3).
9. Either delete `app.make_portable`, `commands/portable.rs`, `Db::copy_data_to` and `rc-db/src/copy.rs`,
   or re-home the portable offer (Known issues 7).
10. Add `scripts/migration-pin.sh`, or drop the name from the test and the crate docs (Known 12).
11. Fix the stale manifests, dead dependency comments and `docs/*.md` citations, and rewrite
    `CHANGELOG.md` in English (Known issues 10).
12. Optionally remove the dormant `app/viewer/` subsystem - visible behaviour, confirm first.
