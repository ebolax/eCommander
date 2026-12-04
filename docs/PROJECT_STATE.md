# Project State

Snapshot: 2026-12-03, commit `e559bfc` (`release: 0.0.5`). Workspace version 0.0.5. Git history
starts at `deb3092`; the earlier fork changes are in that first commit rather than in individual
commits, and 0.0.4 was set and packaged without ever being committed (the version goes 0.0.3 →
0.0.5 in `e559bfc`).

Counts, for orientation: 15 crates (`crates/*`, the binary's package is `ecommander`), 44 command
groups with ~300 command ids, 32 migration files (up to 0034), 8 settings-schema pages / 11 dialog
pages / 281 rows, 5 retained tables, 3426 keys in the single `locales/en.json`, 13 JSON table
files beside `eCommander.db`, 15 tables in a live database, 108 files in `app/`.

Verified current state:

```
cargo check --workspace --all-targets         → 0 errors, 0 code warnings
cargo test --workspace                        → 1841 passed, 0 failed
cargo test -p ecommander --test repo_lints    → 39 passed, 0 failed
cargo run --bin ecommander                    → window opens, error log stays empty
scripts/package-macos.sh --profile release-test
                                              → artifacts/macos/ecommander-0.0.5-macos-aarch64/
```

## What this fork is

A macOS Apple Silicon-only fork of rCommander, rebranded to eCommander, English-only and stripped
of the subsystems the owner does not use. The upstream release the fork branched from was 0.28.0;
a copy of that source is at `/Users/ebolax/Google Drive/Temp/rCommander-0.28.0.zip` (the only
remaining reference for deleted subsystems).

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
| **Backup and restore** (owner, 2026-12-03) | `rc-db/src/{backup,restore}*.rs` and their tests, `Db::backup_to`/`restore_from`, `apply_pending_restore`, `prune_backups`, `BACKUP_DIR`, `DataLocation::backups()`, the internal settings rows API; engine `commands/database.rs`, `registry/backup.rs`, its dispatch arm and schema row, `Outcome::DatabaseBackup`/`RestoreStaged`, `EngineError::Backup`; app `backup_cli.rs`, `console.rs`, the `ecommander backup` subcommand, the dialog's Backup and Restore tabs, the start-up restore step; 32 keys. Kept and renamed: `backup/private_file.rs` → `rc-db/src/private_file.rs`. |
| **Languages other than English** (owner, 2026-12-03, retires RC-100-47) | `locales/{de,fr,es}.json` (3544 keys each) and `src/locale.rs` (`Lang`, `of_tag`/`find`/`of_setting`, the `CHOSEN` setting, the POSIX and `sys_locale` desktop lookup); `i18n.rs`'s per-language catalogues, `fill_in`, language-aware plural rule and `t!(in lang; …)` arm; `Counted`'s language field and `Counted::now()` (the frames are `Counted::<name>(…)` now); `format::{marks,count_in}`; the `appearance.language` row (`settings/schema/language.rs`, `LANGUAGE_KEY`, the `SETTINGS` entry, `startup.rs`'s `choose_language`) and its seven keys; `repo_lints/typography.rs` (French punctuation). Kept: the key machinery, the plural pairs, `format::date_pattern` and `platform/locale_format.rs` (system **region**, not app language), `sys-locale`, and `repo_lints/no_german.rs` (sources). |
| **Settings export and import** (owner, 2026-12-03, retires RC-080-19) | `rc-engine/src/exchange.rs` + `exchange/`, the ten `commands/exchange_*.rs`, `config.export`/`config.import` with their requests, dispatch arms, samples, `Outcome::ConfigExported`/`ConfigImported`, `EngineError::Exchange`; the five `exchange.export.*` rows (`EXPORT_*_KEY`) and `SettingPage::Exchange`; `rc-vault/src/envelope.rs` (+tests), `KdfParams::IMPORT_MAX`, `checked_import`, `above`; the app's `database_dialog*` (1366 lines: both exchange tabs, their view, the portable-mode offer), `Message::Database`, `Effect::Database`, `DialogWindow::Database`, `BrowseTarget::{ConfigExport,ConfigImport}` and the `.rcexport` filter, the palette's `Surface::Database`/`Action::Exchange` and its three entries, the Configuration menu's Database/Export/Import entries, and Settings → Import/Export (`Page::Import`) with its `tc_import` section; 111 keys. Kept: the imports of Total Commander / Remote Desktop Manager / an ssh_config, the `exchange.installation` origin marker and stored `rcexport:` sources, `private_file`, and portable mode's data move (`app.make_portable`, `Db::copy_data_to`) with no button in the window (`portable::offered`, `Icon::Portable` carry `#[allow(dead_code)]`). |
| **UI trims** | Toolbar Quick View button removed from the default button bar, the glyph table and migration 0033's stored bar. The inactive panel's cursor outline removed (`theme::row`). |

### Storage split: files beside the database

The owner settled this on 2026-12-03: what a person makes and edits, and what the program rewrites
while it runs, is one JSON file per table beside `ecommander.db`; what is relational,
secret-bearing or written in bulk stays in SQLite. Thirteen table names crossed over
(`themes`, `button_bars`, `column_sets`, `workspaces`, `tabs`, `dir_history`, `dir_frequent`,
`hotlist`, `known_hosts`, `revoked_host_keys`, `tls_certificates`, `user_commands`,
`start_menu_items`) as twelve `migrate::Tables` groups; `Tabs` covers `tabs` and `dir_history`
because one save writes both whole. `ecommander.json` holds user settings and nothing else. Each
file is `{ "version": 1, "rows": [...], "next": n }`, written atomically and privately (0600)
through `private_file::write_private_file`. A table with no rows writes no file, so a fresh folder
shows only the ones in use - the live folder here holds `button_bars.json`, `dir_frequent.json`,
`workspaces.json`.

- `rc-db/src/json_store.rs` is the store: one file per table, an in-memory cache behind one lock,
  ids from a per-table counter that never reuses one (what `AUTOINCREMENT` did), and a table file
  that does not parse moved aside as `<table>.json.rejected` rather than deleted. The format is
  `json_store/file.rs` (the 500-line rule). `replace_numbered` numbers a whole list in the order it
  is given, which is what the panels' tabs need.
- `rc-db/src/migrate.rs`: `Tables::ALL`, `is_file_backed`, and `cross_over`, which runs at every
  open - copy an older folder's rows into the file first (only while the file is absent, so a hand
  edit wins), then `DROP TABLE` the ones that moved. The drop is deliberately not a migration
  (Known issues 14).
- The `CHECK` constraints those tables had are enforced in Rust in each table's module
  (`DbError::BadRow`, `NameTaken`, `BadIdentifier`); `JsonStore` checks only shape and uniqueness.
- `retention/prune.rs` prunes a file-backed table in memory (`prune_file`) instead of in SQL
  batches, in the same order either way.
- `themes` no longer has the SQL foreign key that cleared a deleted theme off the connections, so
  `delete_theme` updates `connections.theme_light`/`theme_dark` itself.

Still in SQLite, by decision: `connections`, `connection_folders`, `connection_forwards`,
`connection_session_prefs`, `credentials`, `vault_meta`, `saved_queues`, `saved_queue_entries`,
`transfer_jobs`, `login_scripts`, `login_script_secrets`, `rename_log`, `error_log`, and the
`settings` table's one marker row. Why: a connection with its secrets, forwards and preferences
only holds together in one database with one writer and one transaction, and the logs and the undo
log grow to hundreds of thousands of rows, which a whole-file rewrite cannot serve.
`migrate::Tables` is the whole of the split; no further table is scheduled to cross over.
Encrypted columns stay base64 ciphertext wherever they are read (RC-080-11).

### Added

- `crates/rc-text` — BOM/UTF-8/UTF-16/Windows-1252 streaming decoder (`detect`, `Decoder`).
- `crates/rc-db/src/settings.rs` — the JSON settings store, atomic private writes, the one-time
  move out of the `settings` table, `settings_path_for`.
- `crates/rc-db/src/json_store.rs` (+ `json_store/file.rs`), `migrate.rs`, `timestamp.rs` — the
  per-table file store, the move out of the database, and the UTC text the old
  `strftime('%Y-%m-%dT%H:%M:%fZ','now')` columns wrote. Tests: `json_store_tests.rs`,
  `timestamp_tests.rs`, an adoption test per moved table, `migrate_tests.rs` for the drop.
- `crates/rc-db/migrations/0034_drop_plugins_and_updates.sql` — drops the 7 tables of the removed
  subsystems.
- `crates/rcommander/src/app/zoom_strip.rs` — double-click on the window's top band zooms or
  restores it (`window::is_maximized` → `window::maximize`), installed only when
  `theme::mac_look()`; it takes the height the view used to pad, so nothing shifts.
- `rc-engine` `EngineError::PortableRefused`, `Engine::get_json_prefix`, `settings_path_for`, and
  `Db` settings accessors that no longer touch SQL.
- `scripts/target-diet.sh` (+ `scripts/tests/target-diet.sh`, 44 assertions) — prunes cargo's
  superseded unit trees: groups `build/<pkg>/<hash>` trees by the unit their fingerprints name and
  `deps`/`incremental`/`examples` entries by name with the unit hash stripped, keeps the newest
  `--keep` of each group, and offers `--report`, `--dry-run`, `--days`, `--fresh`, `--incremental`,
  `--all`, `--target-dir`. It refuses a directory that is no cargo target (exit 3) and leaves a
  tree written within `--fresh` minutes alone. `Cargo.toml`'s `[profile.dev]` is
  `incremental = false`.

### Completed on 2026-12-03, verified

- Settings → Shortcuts is its own page in the left list (`Page::Shortcuts`, `tabs::SHORTCUTS`).
- Thirteen tables moved out of SQLite and their tables dropped, verified by the `rc-db` tests
  including the adoption tests, the retention sweep and `migrate_tests.rs`.
- Backup and restore removed; the storage rules written into `AGENTS.md`,
  `docs/ARCHITECTURE.md` and this file.
- English only; the language setting, `locale.rs` and the three catalogues removed;
  `locales/en.json` holds 3426 keys and `catalogues` refuses a second file.
- Settings export and import removed with the database dialog and Settings → Import/Export; the
  settings-file opener moved to the Retention page; 111 keys and two commands went.
- `repo_lints` now 39 tests: `strict_params` (MCP schemas), `plugin_catalogues` (bundled plugins)
  and `typography` (French punctuation) retired with what they guarded.
- Workspace total 1841 tests passing, 0 failed; `cargo check --workspace --all-targets` has no
  code warning; the app starts against the real data folder with an empty error log.
- Inactive-panel cursor frame gone; toolbar Quick View gone; Settings→Updates gone.
- Icon font families fixed: `theme::icon::FAMILY` / `theme::symbols::FAMILY` must stay
  `rCommander Icons` / `rCommander Symbols`, because the embedded `.ttf` name tables were never
  renamed. Renaming them broke every toolbar glyph. **Do not rename these two constants** without
  regenerating the fonts.
- 62 build warnings → 0 code warnings; rc-remote's flaky test fixed (`5fa4ad7`); ~180 dead locale
  keys removed (before the catalogues went).
- `target/` 73 GB → ~9 GB with `scripts/target-diet.sh`, and kept down by `[profile.dev]
  incremental = false`; `cargo check --workspace --all-targets` over a pruned cache takes about a
  minute and a repeat check 30 s.
- Version 0.0.5 set with `scripts/set-version.sh`; `scripts/package-macos.sh --profile
  release-test` staged `artifacts/macos/ecommander-0.0.5-macos-aarch64/eCommander.app`
  (codesign ad hoc verifies, `arm64`, `--version` names 0.0.5 and its commit).

## Known issues

1. **`cargo fmt --all` fails.** 24 modules are declared `mod windows;` / `mod x11_dialog;` behind
   `cfg(windows)` / `cfg(all(unix, not(target_os = "macos")))` but their files were deleted with
   the platform removal. The build is unaffected; rustfmt resolves mods regardless of cfg. It also
   walks a file's `mod` children, so formatting one module rewrites neighbours - revert them.
   Fix: delete the stale `mod` declarations, or add empty stub files.
2. **The `rcommander` crate has no unit tests.** 0 `*_tests.rs` files; `tests/repo_lints/` is its
   only test target. 25 test modules the comments still cite are gone (`i18n_tests`,
   `app/settings_tests`, `app/palette_tests`, `app/palette/menu_bar_tests`, `reach_tests`,
   `tabs_tests`, `keymap_tests`, …). Consequences that are live now: `error.`/`keys.`/`menubar.`/
   `setting.` catalogue keys are exempt from the "every key is used" lint with nothing else holding
   them, `app/palette/reach.json` is not checked against the registry, the Appearance tab list in
   `app/settings/tabs.rs` is not checked against the schema, and dialog focus/label lints are the
   only guard on dialog code. Either restore the tests or trust the lints and the running app.
3. **`reach.json` carries 19 rows for commands that no longer exist** (`mcp.*`, `plugins.*`,
   `inventory.*`, `secrets.source*`), from the subsystems removed before. Rows for a missing
   command are ignored at run time; nothing fails. The rows for the removed exchange are gone.
4. **Vestigial Settings → Plugins page.** `Page::Plugins` and `SettingPage::Plugins` still exist and
   the Configuration menu still opens `settings.plugins`, but the page has zero schema rows, so it
   renders empty; `tabs.rs` still lists a `Tab::Installed` group.
5. **Dead platform scaffolding remains.** 144 `cfg(windows)` / `cfg(not(windows))` blocks,
   `crates/rc-term/src/wsl*.rs`, `crates/rc-vfs/src/wsl.rs`, `rc-engine/src/secret_sources/wincred*`
   remnants, `rc-ops` Windows `trash`/`zone`/`attributes` branches and Windows paths in `rc-vfs`; the
   Configuration menu still offers `wsl.refresh`. They compile out on macOS.
6. **CI and scripts still reference removed work.** `.github/workflows/ci.yml` has a
   wasm32/clippy job for `-p rc-plugin-types -p rc-plugin-text -p rc-plugin-api`, `release.yml`
   references plugin packaging, and `scripts/cargo.sh` documents an `xwin … windows-msvc` example.
   `scripts/tests/package.sh` and `scripts/tests/plugin-sdk.sh` test scripts this fork deleted
   (`package-windows.sh`, `package-linux.sh`, `build-plugins.sh`), so they cannot pass; comments
   elsewhere still cite `check.sh`, `licenses.sh`, `keyboard-reference.sh`, `run-windows.sh`,
   `release-assets.sh` and `sign-update.sh`, none of which exist.
7. **`package-macos.sh` still stages an empty `Contents/Resources/plugins/` folder**
   (`scripts/lib/package.sh`), left from the plugin payload.
8. **`app.make_portable` has no entry point.** The database dialog carried the offer; the command,
   `rc-engine/src/commands/portable.rs` and `Db::copy_data_to` stayed (with
   `#[allow(dead_code)]` on `portable::offered` and `Icon::Portable`). On this target portable mode
   is refused anyway, so the marker beside the program is the only way in.
9. **Non-code build warnings.** Dev builds print `ld: __eh_frame section too large` (the dev
   profile's debug settings; release and release-test are clean) and `block v0.1.6`
   future-incompat (a transitive `objc` dependency, not our code).
10. **`rust-toolchain.toml` lists 5 targets** although the fork is macOS-ARM-only
    (`aarch64-apple-darwin`, `aarch64-unknown-linux-gnu`, `wasm32-unknown-unknown`,
    `x86_64-apple-darwin`, `x86_64-pc-windows-msvc`).
11. **Stale prose in manifests and docs.** Several `Cargo.toml` `description` fields still say
    "rCommander", `rc-cert` says "for the built-in viewer", `rc-term` lists a WSL back end, and the
    dependency list keeps comments about `rmcp` and the wasm guest. Comments in about 35 files cite
    `docs/{design,performance,plugins,readme}.md` and `docs/security/remote.md`, none of which came
    into this fork; treat the `RC-nnn-nn` identifiers as useful and the paths as dead links.
    `CHANGELOG.md` and `RELEASE-NOTES.md` still describe upstream releases - and `CHANGELOG.md`
    currently carries the owner's uncommitted note that it is to become English-only.
12. **Leftover data directories.** `plugins/` and `plugin-cache/` may still exist under
    `~/Library/Application Support/com.ebolax.eCommander`; nothing reads them.
13. **Atomicity note on the files.** A connection save that also updates a derived setting
    (`rc-db/src/connections/save.rs`) writes the file after `tx.commit()`, and a save that touches
    two table files is two writes rather than one transaction, so a crash between them can leave a
    row in the old shape. One file is always whole: `write_private_file` never leaves half a file at
    the target name.
14. **The moved tables are dropped at open, and that is a one-way door for the folder.**
    `migrate::cross_over` copies the rows out and then runs `DROP TABLE IF EXISTS` for them. They
    are not dropped by a migration: the migrations still create and seed them (0033's bar
    "Default"), and a `DROP TABLE` migration would run before `adopt` reads them, losing the data
    of a folder that upgrades. Once this build has opened a folder, an older build finds no tables
    there and reverting this code does not bring them back.
15. **The `settings` table now holds one marker row** (`db.settings_migrated`); the restore digests
    that also lived there went with the restore feature.
16. **`scripts/migration-pin.sh` does not exist.** `tests/migration_checksums.rs` and
    `rc-db/src/lib.rs` name it as the only writer of `migrations.sha384`; a new migration has to be
    pinned by hand (`shasum -a 384`, one line `<hash>  <NNNN_name.sql>`) or the test fails with a
    command that cannot be run.

## Architectural decisions taken

- **Disable rather than delete** was used for the Lister/Quick View: `viewer_intercept`
  short-circuits and `app/viewer/` remains dormant, with `#[allow(dead_code)]` and a reason on
  dead items, so pane-internal viewing can be re-enabled. Only the four files with no live
  caller at all were deleted (`viewer/{cert,cert_words,credentials,exif}.rs`).
- **`Db`'s settings API was kept unchanged** (`get`/`set`/`delete`/`get_json_many`); only its
  implementation moved to the file, so no engine or app call site changed.
- **`ecommander.json` is settings only.** Every table that changes at run time gets its own file,
  so editing a setting cannot race a state write and vice versa.
- **The file store keeps no transactions.** A call answers what is on disk by then, and a change
  that touches two tables is two writes; none of the thirteen tables needs a multi-row
  all-or-nothing change, and the ones that do stayed in SQLite.
- **English only, and no settings exchange** (owner, 2026-12-03). The `t!` machinery stays because
  a user-visible text is never a literal in code; `catalogues` makes a second catalogue fail.
- **`incremental = false` for dev builds** and `scripts/target-diet.sh` for the rest: cargo keeps
  one tree per compilation unit and never collects a superseded one, so the cache is maintained by
  a script rather than by a `cargo clean`.
- **Step 2 of the cleanup was declined by the owner.** Login scripts, port forwarding, the queue
  window, saved selections, the error log, retention and multi-rename undo all stay.
- **Releases are the owner's.** Version bumps happen when the owner asks, via
  `scripts/set-version.sh`, and only `scripts/package-macos.sh` produces a bundle.

## Recommended next steps

1. Delete the stale `mod windows;` / `mod x11_dialog;` declarations (or add stubs) so
   `cargo fmt --all` and `cargo clippy --all-targets` work again (Known issues 1).
2. Clean CI and scripts: drop the wasm32/plugin job and plugin packaging steps, delete or rewrite
   `scripts/tests/{package.sh,plugin-sdk.sh}`, and drop the Windows cross-build examples
   (Known issues 6). Also drop the empty `plugins/` staging (`scripts/lib/package.sh`).
3. Trim `rust-toolchain.toml` to `aarch64-apple-darwin` (keep `x86_64-apple-darwin` only for a
   notarized universal build).
4. Remove the vestigial Settings → Plugins page, `SettingPage::Plugins`, its menu entry,
   `Tab::Installed` and the `wsl.refresh` slot; the WSL and `cfg(windows)` scaffolding is a
   behaviour-visible decision, so ask first.
5. Decide what to do about the app crate's missing tests (Known issues 2): restore a small
   `tests/repo_lints`-style check for `error.`/`keys.`/`menubar.`/`setting.` keys, `reach.json`
   and the tabs-to-schema mapping, or state that the lints alone are the contract. Either way,
   prune the 19 stale `reach.json` rows.
6. Either delete `app.make_portable`, `rc-engine/src/commands/portable.rs`, `Db::copy_data_to`
   and `rc-db/src/copy.rs` (plus `rc-vault/tests/data_copy.rs` and AGENTS.md's sentence about it),
   or re-home the portable offer somewhere in the window (Known issues 8).
7. Fix the stale `Cargo.toml` descriptions, the dead dependency comments and the `docs/*.md`
   citations, and rewrite `CHANGELOG.md` in English only (the owner started this; their note is
   uncommitted).
8. Add `scripts/migration-pin.sh`, or drop the name from the test and the crate docs so a new
   migration can be pinned the way the error message says (Known issues 16).
9. Optionally remove the dormant `app/viewer/` subsystem - visible behaviour, confirm first.
10. Only if the owner accepts that folders already moved can never be read by an older build
    again: replace the programmatic drop with migration 0035 and delete the thirteen tables from
    `RETAINED_TABLES`/`DURABLE_TABLES` (Known issues 14).
