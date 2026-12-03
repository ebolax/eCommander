# Project State

Snapshot: 2026-12-03, commit `d082357`. Workspace version 0.0.3. Git history starts at
`deb3092` (the repository was created mid-refactor; earlier fork changes are in that first
commit, not in individual commits).

Counts, for orientation: 15 crates (`crates/*`, the binary's package is `ecommander`),
44 command groups with 316 command ids, 32 migration files (versions up to 0034),
11 settings pages, 5 retained tables, 3426 keys in the one English catalogue,
13 JSON table files beside `eCommander.db`, 15 tables in the database.

Verified current state:

```
cargo check --workspace --all-targets   → 0 errors, 0 code warnings
cargo test --workspace                  → 1841 passed, 0 failed
cargo test -p ecommander --test repo_lints → 39 passed, 0 failed
cargo build --bin ecommander            → 2 non-code warnings (see Known issues)
cargo run --bin ecommander              → window opens, no panic/error in the log
```

## What this fork is

A macOS Apple Silicon-only fork of rCommander, rebranded to eCommander. The
upstream release the fork branched from was 0.28.0; a copy of that source is at
`/Users/ebolax/Google Drive/Temp/rCommander-0.28.0.zip` (the only remaining
reference for deleted subsystems).

## Modifications to the upstream codebase

### Removed subsystems

| Subsystem | What went |
|---|---|
| **Branding** | `rCommander`/`rcommander` → `eCommander`/`ecommander` in manifests, code, locales, scripts. Bundle id `com.ebolax.ecommander`. SVG and `.ico` brand assets deleted; the `.icns` is built from `eCommander-icon.png` only. |
| **MCP / AI agent server** | The whole `rc-mcp` crate, `rcommander mcp` subcommand, token, audit log (migration 0023 deleted), policy and grant UI, question/confirmation windows, `Engine::dispatch_mcp`, `attach_read_judge`, `effective_class` on the engine, MCP events. `rmcp`/`axus`-era deps dropped. `rc-engine/src/mcp_{questions,pins,judged,grants}.rs` remain as small stubs still used by `commands/*` (`check_mcp_pin`, `check_judged_queue`); `rmcp`/`axum` themselves are no longer workspace dependencies, though `Cargo.toml` still carries their old comments. |
| **Settings → About** | `app/settings/about/` module, `Page::About`, its menu and palette entries. The window icon moved to `app/settings/logo.rs`. |
| **Windows / Linux packaging** | `crates/rc-tc-host`, `packaging/`, Windows/Linux packaging scripts, `winsafe`, `windows`, `windows-sys`, `winreg`, `x11rb`, `embed-resource`, `resvg`, `uuid`. `.cargo/config.toml` deleted. |
| **Lister / Quick View (pane-internal viewing)** | View menu entry removed; `viewer_intercept` returns no effects for `ViewFile`/`QuickView`, so no Lister ever opens. The subsystem's modules mostly remain, dormant (see Known issues). |
| **Plugin system** (commit `535ead9`) | Crates `rc-plugin-api`, `rc-plugin-host`, `rc-plugin-types`, `rc-plugin-text`; the four bundled plugins under `plugins/`; `rc-engine/src/{plugins,plugin_admin}`, `registry/plugins.rs`, `dispatch/arms/plugins.rs`, `settings/schema/plugins.rs`; Settings→Plugins page content; `app/viewer/plugin.rs`. Tables `plugins`, `plugin_keys`, `plugin_executions`, `plugin_digest_revocations` dropped by migration 0034. `rc-text` replaced `rc-plugin-text`'s decoder. |
| **Self-update** (commit `535ead9`) | Crate `rc-update`; `rc-engine/src/updates*`; `registry/update.rs` and its dispatch arm; `app/update_ui*.rs`; the `update_cli` subcommand; the status-bar notice, the Updates settings page, `SettingPage::Updates`, all `update.*` schema rows; `EngineEvent::Update`/`UpdateProgress`; deps `wasmtime`, `ed25519-dalek`, `semver`, `toml`, `reqwest`, `wit-*` and 15 `[profile.dev.package.*]` overrides. Portable-mode code (`install_kind`, `portable_mode`) was **kept**, moved to `rc-engine/src/installation/`. |
| **Inventories, secret sources, structure compare** (commit `535ead9`) | `rc-engine/src/{inventory,secret_sources}`, `compare/structure.rs`, `registry/{inventory,secrets-sources}`, their dispatch arms and schema rows; `app/connections/{inventory,sources}.rs`, `app/compare/structure*.rs`; `rc-db/src/{inventory,secret_sources,plugins}.rs`. Tables `inventory_sources`, `inventory_source_secrets`, `secret_sources` dropped by migration 0034. `SettingKind::Source`/`Proxy` removed. |
| **Settings to JSON** (commit `535ead9` and before) | Settings moved from the SQLite `settings` table to `ecommander.json` beside the database; export and import produce and read JSON; the export extension is `.json`. |
| **Backup and restore** (owner's decision, 2026-12-03) | `rc-db/src/backup.rs`, `backup/{error,prune}.rs`, `restore.rs`, `restore/{held,schema,settings}.rs` and their tests; `Db::backup_to`, `Db::restore_from`, `apply_pending_restore`, `backup_file`, `prune_backups`, `BACKUP_DIR`, `DataLocation::backups()`, `settings_backup_for`, the internal `settings` rows API (`read_row`, `forget_row`, `Db::internal_row`, `read_setting_of`, `forget_setting_of`); engine `commands/database.rs`, `registry/backup.rs`, `dispatch/arms/backup.rs`, `settings/schema/backup.rs` (`backup.keep`), `Outcome::DatabaseBackup`/`RestoreStaged`, `EngineError::Backup`; app `backup_cli.rs`, `console.rs` (with its dangling `mod windows;`), the `ecommander backup` subcommand, the dialog's Backup and Restore tabs and the start-up restore step; 32 locale keys in all four catalogues. Kept and renamed: `backup/private_file.rs` → `rc-db/src/private_file.rs` (`write_private_file`, `PartFile`, `publish`, `flush`), used by the settings store, the table files and an export. The database migrations still create and seed the tables an older build filled; `migrate::cross_over` drops them at the open that moves their rows out (see the storage section below). |
| **Languages other than English** (owner's decision, 2026-12-03, retires RC-100-47) | `locales/de.json`, `locales/fr.json`, `locales/es.json` (3544 keys each, deleted whole; the seven `setting.appearance.language*` keys also left `en.json`, 3544 → 3537) and `crates/rcommander/src/locale.rs` (`Lang`, its `of_tag`/`find`/`of_setting`, the `CHOSEN`/`desktop` lookup of the POSIX variables and `sys_locale`'s preferred languages); `i18n.rs`'s per-language catalogues, its `fill_in`, its language-aware plural rule and the `t!(in lang; ...)` macro arm; `i18n::counted::Counted`'s language field and `Counted::now()` (the texts are now `Counted::<name>(..)`); `format::{marks, count_in}` and the German/Spanish/French number marks; the `settings/schema/language.rs` row (`appearance.language`, `LANGUAGE_KEY`), its `SETTINGS` entry and `startup.rs`'s `choose_language`, and its seven `setting.appearance.language*` keys. Kept: the key machinery, since a user-visible text is never a literal; the plural pairs, since English agrees a word with a count; `format::date_pattern` and `platform/locale_format.rs`, which read the **system's** region rather than the app's language; `sys-locale`, which those two still use. |
| **Settings export and import** (owner's decision, 2026-12-03, retires RC-080-19) | `rc-engine/src/exchange.rs` and `exchange/{connections_part,error,format,report,themes}.rs`, `commands/exchange_{export,export_connections,connections,connections_values,import,import_rows,links,places,themes,fixture}.rs`, the `config.export`/`config.import` commands with `ConfigExportRequest`/`ConfigImportRequest`, their dispatch arms, `Outcome::ConfigExported`/`ConfigImported` and `EngineError::Exchange`; the remembered export rows `settings/schema/exchange.rs` (`EXPORT_*_KEY`, `exchange.export.*`) and `SettingPage::Exchange`; `rc-vault/src/envelope.rs` (+ its tests), `KdfParams::IMPORT_MAX`, `checked_import` and `KdfParams::above`; the app's `database_dialog*` (1366 lines: the export and import tabs, their view, and the portable-mode offer), `Message::Database`, `Effect::Database`, `DialogWindow::Database`, `BrowseTarget::{ConfigExport,ConfigImport}`, the palette's `Surface::Database`/`Action::Exchange` and its three entries, the Configuration menu's Database / Export / Import entries, and Settings → Import/Export (`Page::Import`) with its `tc_import` section. Kept: the connection imports of Total Commander, Remote Desktop Manager and an ssh_config (the menu's own entries), portable mode's data move (`app.make_portable`, `Db::copy_data_to`, now with no button - `portable::offered` and `Icon::Portable` carry `#[allow(dead_code)]`), the connection-origin marker `exchange.installation`, and `private_file::write_private_file` for the settings and table files. 111 locale keys went (80 the lint named, 31 under the exempt `error.`/`keys.`/`menubar.` prefixes). |
| **UI trims** | Toolbar Quick View button removed from the default button bar, the glyph table and migration 0033's stored bar. The inactive panel's cursor outline removed (`theme::row`). |

### Storage split: files beside the database, and what stays in SQLite

The owner settled the split on 2026-12-03 (the rule is in `AGENTS.md`): what a person makes and
edits, and what the program rewrites while it runs, is one JSON file per table beside
`ecommander.db`, in the same data folder; what is relational, secret-bearing or written in bulk
stays in SQLite. Thirteen tables crossed over: `themes.json`, `button_bars.json`,
`column_sets.json`, `workspaces.json`, `tabs.json`, `dir_history.json`, `dir_frequent.json`,
`hotlist.json`, `known_hosts.json`, `revoked_host_keys.json`, `tls_certificates.json`,
`user_commands.json` and `start_menu_items.json`.
`ecommander.json` holds user settings and nothing else; a dynamic table never goes into it.
Each file is `{ "version": 1, "rows": [...] }`, written atomically and privately (0600)
through `private_file::write_private_file`. A table with no rows writes no file, so a fresh folder
shows only the ones in use.

- `rc-db/src/json_store.rs` — the store: one file per table, an in-memory cache, ids from a
  per-table counter that never reuses one (what `AUTOINCREMENT` did), and a table file that
  does not parse moved aside as `<table>.json.rejected` rather than deleted. The format itself
  is `rc-db/src/json_store/file.rs` (the 500-line rule).
  `replace_numbered` numbers a whole list in the order it is given, which is what the panels'
  tabs need: the id order says which history folders the sweep drops first.
- `rc-db/src/migrate.rs` — `Tables::ALL` is the list of tables that crossed over,
  `is_file_backed` answers whether a name is one of them, and `cross_over` runs at every open:
  copy an older folder's rows into the file first (only while the file is absent, so a hand edit
  wins), then `DROP TABLE` the ones that moved. The drop is deliberately not a migration - see
  Known issues 14.
- `rc-db/src/copy.rs` — `Db::copy_data_to`, the data move portable mode asks for: the database
  through `VACUUM INTO`, then `ecommander.json` and every table file beside them.
  `crates/rc-vault/tests/data_copy.rs` proves a copy carries the connections, the host keys that
  live in a file and the vault's ciphertext.
- `rc-db/src/database_file.rs` — `looks_like_rcommander_database`, which the engine's read guard
  needs (RC-080-09); it came out of `restore.rs` when that went.
- The `CHECK` constraints those tables had (`length(trim(name)) > 0`, name ≤ 64,
  `json_valid(spec)`, spec ≤ 16 KiB, `fingerprint_sha256 LIKE 'SHA256:%'`, a 95-character TLS
  fingerprint, `port BETWEEN 1 AND 65535`) are enforced in Rust in each table's module; a blank
  or over-long name is `DbError::BadIdentifier`, a value that breaks a column's rule is
  `DbError::BadRow`, a duplicate is `DbError::NameTaken`, which `is_unique_violation()` reports
  like the SQLx one the engine already handled. `JsonStore` itself checks only shape and
  uniqueness - every limit a table had stays in that table's module.
- `retention/prune.rs` prunes a file-backed table in memory (`prune_file`) instead of in SQL
  batches, keeping the same order: rows older than the age limit first, then the lowest ids
  while more than the row limit remain. `migrate::is_file_backed` picks the branch, so a table
  cannot be swept from the wrong side.
- `themes` no longer has the SQL foreign key that cleared a deleted theme off the
  connections, so `delete_theme` updates the `theme_light`/`theme_dark` columns of
  `connections` itself.

Still in SQLite: `connections`, `connection_folders`, `connection_forwards`,
`connection_session_prefs`, `credentials`, `vault_meta`, `saved_queues`,
`saved_queue_entries`, `transfer_jobs`, `login_scripts`, `login_script_secrets`, `rename_log`,
`error_log`, and the one marker row of the `settings` table.

An open finishes the move: after the rows are copied out, `migrate::cross_over` drops the thirteen
tables from the database (`migrate_tests.rs` holds both halves: the rows survive, the tables are
gone, and the first start's bar "Default" arrives through the same step).

Why the rest stays: `error_log` and `rename_log` hold up to 50 000 and 1 000 000 rows, and the
file store rewrites a whole file on every change, which is not a shape for a flood of log lines;
a connection, its credentials, its forwards and its session preferences only hold together in one
database with one writer and one transaction. Both decisions are the owner's, not a task left
open: `migrate::Tables` is the whole of the split and no further table is scheduled to cross over.
Encrypted columns keep their form wherever they are read (RC-080-11): base64 ciphertext.

### Added

- `crates/rc-text` — BOM/UTF-8/UTF-16/Windows-1252 streaming decoder (`detect`, `Decoder`).
- `crates/rc-db/src/settings.rs` — the JSON settings store, atomic private writes,
  the one-time move out of the `settings` table, and `settings_path_for`.
- `crates/rc-db/migrations/0034_drop_plugins_and_updates.sql` — drops the 7 tables of the
  removed subsystems. A live database holds 15 tables since the moved ones are dropped at open
  (Known issues 14).
- `crates/rcommander/src/app/zoom_strip.rs` — double-click on the window's top band zooms
  or restores it, asking the window its own state (`window::is_maximized` → `window::maximize`).
  Only installed when `theme::mac_look()`; it takes the height the view used to pad, so
  nothing shifts.
- `rc-engine` `EngineError::PortableRefused`, `Engine::get_json_prefix`, `DataLocation`-adjacent
  `settings_path_for`, and `Db` settings accessors that no longer touch SQL.
- `scripts/target-diet.sh` — the build cache's diet: cargo keeps one tree per compilation unit and
  never collects a superseded one, so `target/` had grown to 73 GB here (23 trees of rc-engine's
  library, 533 `incremental/` trees). The script keeps the newest `--keep` trees of every unit and
  drops the rest, with `--report`, `--dry-run`, `--days`, `--fresh`, `--incremental`, `--all` and
  `--target-dir`; `scripts/tests/target-diet.sh` covers it. `Cargo.toml`'s `[profile.dev]` is
  `incremental = false`, which is what keeps the incremental half from coming back and what makes a
  hand-run cargo agree with `scripts/lib/lock.sh`, which already sets `CARGO_INCREMENTAL=0`.
- `crates/rc-db/src/json_store.rs` (+ `json_store/file.rs`), `migrate.rs` and `timestamp.rs` —
  the per-table JSON store, the one-time move out of the database, and the UTC text the old
  `strftime('%Y-%m-%dT%H:%M:%fZ','now')` columns wrote. Tests: `json_store_tests.rs`,
  `timestamp_tests.rs`, and an adoption test in each migrated table's own `*_tests.rs`.

### Completed on 2026-12-03, verified

- Settings → Shortcuts is its own page in the left list (`Page::Shortcuts`), no longer a tab
  under Keyboard; `tabs::SHORTCUTS`, and `settings.page.shortcuts` in all four catalogues.
- Thirteen tables moved out of SQLite and their tables dropped (see above), verified by 307
  `rc-db` tests including the adoption tests, the retention sweep tests and `migrate_tests.rs`.
- Backup and restore removed (see above): 1867 lines of `rc-db`, four engine modules, the
  `ecommander backup` subcommand, two dialog tabs and 32 locale keys in each of the four
  catalogues. `AGENTS.md`, `docs/ARCHITECTURE.md` and this file describe the new storage rules.
- Workspace total 1852 tests passing, 0 failed; `cargo check --workspace --all-targets` clean of
  code warnings; the app starts against the real data folder with an empty error log.
- Inactive-panel cursor frame gone; toolbar Quick View gone; Settings→Updates gone.
- Icon font families fixed: `theme::icon::FAMILY` / `theme::symbols::FAMILY` must stay
  `rCommander Icons` / `rCommander Symbols` because the embedded `.ttf` name tables were
  never renamed. Renaming them broke every toolbar glyph. **Do not rename these two
  constants** without regenerating the fonts.
- 62 build warnings → 0 code warnings.
- rc-remote flaky test fixed (`5fa4ad7`).
- `target/` 73 GB → 9.6 GB: `scripts/target-diet.sh --incremental` (3597 trees), then a full
  `cargo check --workspace --all-targets` over the pruned cache — 53 s the first time, 27 s once the
  units were there again, 0 errors — and a second diet run, which finds hundreds of superseded trees
  in the gigabytes rather than tens of them. The cost of `incremental = false` is that a crate whose
  source changed is compiled again rather than file by file; unchanged crates are still skipped.
- ~180 dead locale keys removed from all four catalogues.
- English only: the three translation catalogues, `locale.rs`, the language setting and the
  per-language plural and number formatting are gone (see the removed table). `locales/en.json`
  holds 3537 keys; `i18n.rs` compiles that one in, and a missing key shows itself as before.
- Settings export and import removed (see the removed table): the database dialog, the
  `exchange` commands of `rc-engine`, the sealed-export half of `rc-vault` and the
  Settings → Import/Export page. 111 locale keys and two commands went; the dialog's
  "settings file" section moved to the Retention page, so `ecommander.json` is still one click away.
- Three repo lints retired with what they guarded: `strict_params` (MCP tool schemas),
  `plugin_catalogues` (bundled plugins) and `typography` (French punctuation). `catalogues` now
  guards the one catalogue's shape - no key twice, no empty text, every plural pair whole, and no
  second file in `locales/` - so a language cannot creep back in uninvited (39 lint tests).

## Known issues

1. **`cargo fmt --all` fails.** 24 modules are declared `mod windows;` /
   `mod x11_dialog;` behind `cfg(windows)` / `cfg(all(unix, not(target_os = "macos")))`
   but their files were deleted with the platform removal. The build is unaffected
   (those cfg blocks never compile on this target); rustfmt resolves mods regardless of cfg.
   Fix: delete the stale `mod` declarations, or add empty stub files.
2. **Vestigial Settings → Plugins page.** `Page::Plugins` and `SettingPage::Plugins`
   still exist and the Configuration menu still opens `settings.plugins`, but
   `SettingPage::Plugins` now has zero schema rows, so the page renders empty.
   Also `settings.plugins.*`/`viewer.plugin_*` text keys and `browse.filter.plugins`
   were removed, while `tabs.rs` still lists a `Tab::Installed` group.
3. **`rc-cert` and some crate descriptions are stale.** Several `Cargo.toml`
   `description` fields still say "rCommander"; `rc-cert` says "for the built-in viewer"
   and `rc-term` still lists a WSL back end.
4. **Dead platform scaffolding remains.** ~146 `cfg(windows)` / `cfg(not(windows))`
   blocks, `crates/rc-term/src/wsl*.rs`, `crates/rc-vfs/src/wsl.rs`,
   `rc-engine/src/secret_sources/wincred*` remnants, `rc-ops` Windows `trash`/`zone`/
   `attributes` branches, and Windows paths in `rc-vfs`. They compile out on macOS but are
   unreferenced weight. The Configuration menu also still offers `wsl.refresh`.
5. **Non-code build warnings.** Dev builds print
   `ld: __eh_frame section too large` (from the dev profile's debug settings; release and
   release-test are clean) and `block v0.1.6` future-incompat (a transitive `objc`
   dependency, not our code).
6. **CI and scripts still reference removed work.** `.github/workflows/ci.yml` has a
   wasm32/clippy job for `-p rc-plugin-types -p rc-plugin-text -p rc-plugin-api`,
   `release.yml` references plugin packaging, and `scripts/cargo.sh` documents an
   `xwin ... x86_64-pc-windows-msvc` example. These jobs would fail if run.
7. **`rust-toolchain.toml` lists 5 targets** (`aarch64-apple-darwin`,
   `aarch64-unknown-linux-gnu`, `wasm32-unknown-unknown`, `x86_64-apple-darwin`,
   `x86_64-pc-windows-msvc`) although the fork is macOS-ARM-only.
8. **Leftover data directories.** `plugins/` and `plugin-cache/` may still exist under
   `~/Library/Application Support/com.ebolax.eCommander` from before the removal; nothing
   reads them now.
9. **Stale comments in `Cargo.toml`.** Lines around the dependency list still describe
   `rmcp`, the wasm plugin guest, the SVG viewer plugin and other removed code; the
   dependencies they name are gone but the prose was not updated.
10. **Docs referenced by code are missing.** About forty comments across `rcommander` and
    `rc-engine` cite `docs/design.md`, `docs/performance.md`, `docs/plugins.md`,
    `docs/readme.md` and `docs/security/remote.md`; none of those files came from upstream
    into this fork, so `docs/` holds only `ARCHITECTURE.md` and this file. The `RC-nnn-nn`
    identifiers the comments carry are still useful; the paths are dead links.
11. **`CHANGELOG.md` and `RELEASE-NOTES.md` still describe rCommander.** They keep
    upstream's name and list releases this fork does not ship.
12. **Atomicity note on settings.** A connection save that also updates a derived setting
   (`rc-db/src/connections/save.rs`) now writes the file after `tx.commit()`, so the
   connection row and that setting are no longer in one transaction. The thirteen JSON table
   files have the same property: a save that touches two tables is two writes, not one
   transaction, so a crash between them can leave a row in the old shape. One file is always
   whole, though - `write_private_file` never leaves half a file at the target name.
13. **Nothing in the program takes a copy of a person's data any more.** Backup and restore were
    removed on 2026-12-03, so there is no archive, no digest and no `backups/` folder; `CHANGELOG.md`
    and `RELEASE-NOTES.md` still name the old subcommand. If a copy is wanted later, it is a folder
    copy (`Db::copy_data_to` already does one), not a rebuild of the staging and digest machinery.
14. **The moved tables are dropped at open, and that is a one-way door for the folder.**
    `migrate::cross_over` copies the rows out and then runs `DROP TABLE IF EXISTS` for the thirteen
    tables, so nothing writes to them and no stale copy of a person's themes or host keys is left
    in `ecommander.db`. They are not dropped by a migration: the migrations still create and seed
    them (0033's bar "Default"), and a `DROP TABLE` migration would run before `adopt` reads them -
    losing the data of a folder that upgrades. Once this build has opened a folder, an older build
    finds no tables there, and reverting this code does not bring them back for that folder
    (`_sqlx_migrations` already lists the migrations as applied).
15. **The `settings` table now holds one marker row.** `MIGRATED_KEY` records that an old
    folder's settings moved to `ecommander.json`; the restore digests that also lived there went
    with the restore feature.
16. **`scripts/migration-pin.sh` does not exist.** `tests/migration_checksums.rs` and
    `rc-db/src/lib.rs` name it as the only writer of `migrations.sha384`; the file was never
    carried into this fork, so a new migration has to be pinned by hand (`shasum -a 384`, one
    line `<hash>  <NNNN_name.sql>`) or the test fails with a command that cannot be run.

## Architectural decisions taken

- **Disable rather than delete** was used for the Lister/Quick View: `viewer_intercept`
  short-circuits and `app/viewer/` (~7000 lines) remains dormant. Dead items carry
  `#[allow(dead_code)]` with a reason comment instead of being deleted, so re-enabling
  pane-internal viewing is still possible. Only the four files that had *no* live
  caller at all were deleted (`viewer/{cert,cert_words,credentials,exif}.rs`).
- **`Db`'s settings API was kept unchanged** (`get`/`set`/`delete`/`get_json_many`) and
  only its implementation moved to the file, so no engine or app call site changed.
- **`ecommander.json` is settings only.** The owner's rule: the file stays hand-editable and
  holds nothing that the program rewrites while it runs. Every table that changes at run time
  gets its own file, so editing a setting cannot race a state write and vice versa.
- **The file store keeps no transactions.** A call answers what is on disk by then, and a change
  that touches two tables is two writes. That was accepted with the split: none of the thirteen
  tables needs a multi-row all-or-nothing change, and the ones that do (the connections cluster,
  the queues, the logs) stayed in SQLite.
- **Step 2 of the cleanup was declined by the owner.** Login scripts, port forwarding,
  the queue window, saved selections, the error log, retention and multi-rename undo
  all stay. Do not remove them.
- The release binary's version is managed manually by the owner; do not bump it.

## Recommended next steps

1. Delete the stale `mod windows;` / `mod x11_dialog;` declarations (or add stubs) so
   `cargo fmt --all` and `cargo clippy --all-targets` work again.
2. Remove the empty Settings → Plugins page, `SettingPage::Plugins`, its menu entry,
   `Tab::Installed`, and the remaining `plugins.*` setting keys and `wsl.refresh` menu slot.
3. Clean CI and scripts: drop the wasm32/plugin job, plugin packaging steps, and the
   Windows cross-build examples; decide whether `release.yml`/`package-channels.yml`
   still make sense without self-update.
4. Trim `rust-toolchain.toml` to `aarch64-apple-darwin` (keep `x86_64-apple-darwin` only
   if a notarized universal build is actually wanted).
5. Optionally remove the dead WSL and `cfg(windows)` scaffolding and the dormant
   `app/viewer/` subsystem — this is a behaviour-visible decision, confirm first.
6. Fix stale `Cargo.toml` descriptions that still say "rCommander".
7. Re-run `scripts/package-macos.sh` to refresh `artifacts/macos/`; note it now stages
   `eCommander.app` in a folder and no longer writes a `.zip`.
8. Decide what to do with the dead `docs/*.md` citations: either restore the upstream
   design notes from `rCommander-0.28.0.zip`, or rewrite the comments to drop the path and
   keep only the `RC-nnn-nn` identifier. The repo lints do not check these paths, so it is
   cosmetic — but a fresh session that follows a citation will find nothing.
9. Rename the `rcommander` crate directory and the stale `Cargo.toml` descriptions in one
   pass, if the owner wants the tree to match the product name.
10. Add `scripts/migration-pin.sh` (or drop the name from the test and the crate docs) so a
   new migration can be pinned the way the error message says. See Known issues 16.
11. Only if the owner accepts that folders already moved can never be read by an older build
   again: replace the programmatic drop with migration 0035 and delete the thirteen tables from
   `RETAINED_TABLES` / `DURABLE_TABLES`. This loses the upgrade path for a folder that has not
   opened yet, which is why it is not done now (Known issues 14).
