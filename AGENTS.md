# eCommander Development Rules

eCommander is a macOS Apple Silicon (aarch64-apple-darwin) fork of rCommander: a Rust
workspace with an Iced 0.14 GUI, English only. macOS ARM is the only supported target and the only
platform in the source: no `cfg(windows)`, no `cfg(target_os = "linux")`, no WSL, no X11 and no
Win32 remain (owner, 2026-12-05). See `docs/ARCHITECTURE.md` for the structure and
`docs/PROJECT_STATE.md` for what has been removed, added and left outstanding.

## Ground rules

- Preserve the existing architecture and conventions; match the module you are editing.
- Inspect the relevant modules before editing; do not guess at an API.
- Prefer the minimal change over a refactor. A feature removal is a decision for the
  owner, never a side effect of convenience.
- Never silently remove existing functionality. When code is kept for a disabled
  feature, leave it with `#[allow(dead_code)]` and a comment saying why.
- Do not replace Iced, and do not introduce a new GUI or database technology. Plain JSON
  files beside the database are the storage the owner chose; see "Settings and data".
- Reuse the existing file-operation infrastructure (`rc-ops`, `rc-vfs`); do not add
  one-off file I/O in the app layer.
- Keep macOS ARM compatibility; it is the only supported target, and the code says so: no new
  `cfg(windows)` / `cfg(target_os = "linux")` branch and no Windows- or Linux-only module is
  added back. A path shape read from foreign text (an archive's stored name, a Total Commander
  ini) is not a platform branch; keep that parsing.
- Bump the workspace version only when the owner asks; use `scripts/set-version.sh`, which
  brings `Cargo.lock` along, and check it with `scripts/set-version.sh --check`. The owner bumps it
  in the working tree between commits, so `git add -A` sweeps their uncommitted bump into your
  commit - check `git diff --cached Cargo.toml` before you commit.
- Explain your changes and any remaining limitation when you finish.
- **Never delete `YAPILACAK.md`** — it is the owner's personal task list (Turkish for "TODO"). It lives in the repo root and is not part of the build.

## Comments and docs

- Comments and doc comments are English only (`repo_lints::no_german`).
- Comments explain **why**, naming the rule or decision they serve (e.g. `RC-100-09`),
  not what the next line of Rust obviously does.
- User-visible text is never a literal in code: add its key to `crates/rcommander/locales/en.json`.
  English is the only interface language (owner, 2026-12-03: RC-100-47 retired), so there is one
  catalogue, no `Lang`, no language setting and no second file in `locales/` - the `catalogues`
  lint refuses one.

## Layout constraints that the lints enforce

- **No Rust file or script over 500 lines** (`.rs`, `.sh`, `.py` under `scripts/`). Split a
  subsystem into submodules and re-export them where the old path was public.
- One test file per module: `<name>_tests.rs`, attached with
  `#[cfg(test)] #[path = "<name>_tests.rs"] mod tests;`.
- A poisoned lock or a joined panic is never taken silently: use the crate's
  `recover.rs` (`lock_or_recover`, `log_panic`).
- Every new setting is a row in `rc-engine/src/settings/schema/<area>.rs` on an existing
  `SettingPage`; every schema page must be a dialog page. Eight schema pages, eleven dialog
  pages, 185 rows in `SETTINGS` (nothing checks the count; the older "281 rows" figure matches
  nothing in the source).
- Every command is a group row plus a variant plus a dispatch arm, all keyed by the same
  id, driven from the single `command_groups!` list in `rc-engine/src/registry.rs`
  (43 groups, 294 ids). A menu slot that only opens a window (`Slot::Dialog`) may carry a name
  that is not a registry id, as `palette`, `load_list` and `commands.execute_internal` do.
- Every checkbox, toggler, pick list, radio, slider and hand-drawn button in a dialog is
  a focus-ring stop, and every text field has a visible label.


## Keys and the pasteboard on macOS

- `Chord` (`rc-engine/src/keymap.rs`) carries `ctrl`, `shift`, `alt` and **`meta`**. Cmd is Meta
  and Ctrl is Control - they are separate modifiers and never merged. The setting
  `keys.macos_cmd_as_ctrl` and `keymap::set_cmd_as_ctrl` are **gone** (owner, 2026-12-04), so do
  not reintroduce them.
- A new standard binding goes into `crates/rc-engine/keymap/default.json`, written with
  `Ctrl+`/`Meta+`/`Shift+`/`Alt+` prefixes (`Meta+C` parses and prints as Cmd on macOS).
- `Keymap::locked` exempts `Alt` with a letter on macOS: there Option types a character, it does
  not open a menu. Keep that `cfg` branch when touching the lock rules.
- The system pasteboard is touched **only** in `crates/rcommander/src/platform/clipboard_files.rs`
  (`arboard`). A paste of files that already lie in the target
  folder duplicates them (`name (2).ext`); a drop does nothing. `Origin` in
  `app/drag/dropped.rs` is what tells the two apart.
- `libsandbox` prints `sandbox_extension_consume failed` to stderr when the pasteboard's file
  list is **read** by this unsandboxed app. It is the system's line, not ours, and the read
  succeeds; do not chase it.

## Build commands

```sh
cargo check -p ecommander                   # routine validation (or --workspace)
cargo check --workspace --all-targets       # includes tests and repo lints
cargo test -p <crate>                       # tests for the affected crate only
cargo test -p ecommander --test repo_lints  # the repository's own rules
cargo run --bin ecommander                  # GUI testing
scripts/target-diet.sh --report             # what the build cache holds twice over
scripts/set-version.sh [--check] [X.Y.Z]    # the one version, and Cargo.lock with it
scripts/package-macos.sh --profile release-test   # the bundle, into artifacts/macos/
```

- Run tests only for affected crates; the full suite takes minutes (1761 passed, 26 ignored).
- Never run a release build during development; use `cargo check`. For a quick
  optimized package use `cargo build --profile release-test` or
  `scripts/package-macos.sh --profile release-test`.
- Never run `cargo clean` unless the owner asks; the cache is what makes a build quick.
- Cargo keeps one tree per compilation unit and never collects a superseded one, so `target/` grows
  with every change of profile, of feature unification (a `-p` run after a `--workspace` one) or of
  a dependency's hash: this checkout reached 73 GB. Prune it with `scripts/target-diet.sh`, which
  keeps the newest tree of every unit (`--report`, `--dry-run`, `--keep N`, `--days N`,
  `--incremental`, `--all`, `--target-dir`). Do that in preference to a `cargo clean`.
- `[profile.dev]` is `incremental = false` (`Cargo.toml`), so `target/debug/incremental` does not
  come back; unchanged crates are still skipped by their fingerprints.
- Do not package anything during development; only `scripts/package-macos.sh` produces
  a bundle, into `artifacts/macos/ecommander-<version>-macos-aarch64/eCommander.app`
  (it stages a folder and writes no `.zip`).

## Known trap

`cargo fmt --all` now resolves every module - the stale `mod windows;` / `mod x11_dialog;`
declarations went with the platform code - but the tree is not uniformly formatted, so a whole-tree
run rewrites hundreds of files you did not touch. Format only the files you changed, and name the
edition, which a bare `rustfmt <file>` does not read from the manifest:

```sh
rustfmt --edition 2024 <file> [<file> ...]
```

rustfmt still walks a file's `mod` children, so formatting one module rewrites its neighbours that
you did not touch - one run here reformatted 55 unrelated files. Keep the list of files you changed
before running it, then `git checkout --` every other file it rewrote;
`rustfmt --edition 2024 --check <file>` shows what a run changed. Deleted paths in the file list
make rustfmt stop, so list existing files only.

## Tests

- One test file per module, `#[cfg(test)] #[path = "..."] mod tests;`.
- `repo_lints` (`crates/rcommander/tests/repo_lints/`) is the ruleset: file length, catalogue
  shape, i18n keys, counted texts, focus ring, field labels, poison and command ids. The
  `no_console_window` rule went with `rc-process`, which only ever set Windows'
  `CREATE_NO_WINDOW`.
  Run it with `cargo test -p ecommander --test repo_lints` (36 tests).
- The `rcommander` crate has three unit test files of its own now -
  `app/internal_command_tests.rs` (iced layout through the headless renderer),
  `app/drag/dropped_tests.rs` and `app/tabs/new_tab_tests.rs` (both on `app/harness.rs`, which
  drives `App::apply` without a window). Prefer that shape for new app tests.
- The 25 test modules the old comments cite (`i18n_tests`, `app/settings_tests`,
  `app/palette_tests`, `app/palette/reach`…) are still gone. So `error.`/`keys.`/`menubar.`/
  `setting.` catalogue keys, `reach.json` rows and the tabs-to-schema mapping are not
  machine-checked; keep them consistent by hand (see `docs/PROJECT_STATE.md`, Known issues 2).
- A test that needs a folder as an older build left it - the moved tables still in the
  database - uses `Db::open_an_older_folder(path)`; every real `Db::open` finishes the
  move and drops those tables.
- A table that crossed over keeps an adoption test in its own `*_tests.rs`: seed the old
  table, reopen with `Db::open`, assert the row reads back and that a hand edit of the
  file survives. `migrate_tests.rs` holds the drop itself.

## Migrations

- An applied migration never changes, not by one comment byte:
  `crates/rc-db/tests/migration_checksums.rs` fails when a file's SHA-384 no longer
  matches `crates/rc-db/migrations.sha384` or when a new file has no pin. The pin file is
  one line per migration, `<96 hex>  <NNNN_name.sql>`, and the script its error message
  names (`scripts/migration-pin.sh`) does not exist in this fork - append the line
  yourself with `shasum -a 384` and commit it with the migration. 32 files, up to 0034.
- `RETAINED_TABLES` and `DURABLE_TABLES` (`rc-db/src/retention.rs`) must name every table
  the migrations create - including the ones that live in a JSON file now, whose limits the
  sweep enforces from the file. `retention_tests` holds both lists against the schema.

## Settings and data

Storage is decided per table, and the owner settled it on 2026-12-03: what a person makes and
edits lives in one JSON file per table beside the database, what is relational, secret-bearing or
written in bulk stays in `eCommander.db`. The same decisions removed backup and restore, and
removed the export and import of settings.

- **`ecommander.json` holds the person's settings and nothing else.** They stay
  hand-editable, and a change takes effect only after a restart, by design (no file watcher).
  The settings dialog's Retention page shows the path and opens it (`settings_file`).
- **State that changes while the program runs is its own file**, named after the table it came
  from: `themes.json`, `button_bars.json`, `column_sets.json`, `workspaces.json`, `tabs.json`,
  `dir_history.json`, `dir_frequent.json`, `hotlist.json`, `known_hosts.json`,
  `revoked_host_keys.json`, `tls_certificates.json`, `user_commands.json`,
  `start_menu_items.json`. Such a value never goes into `ecommander.json`: the settings file and
  the state files must not be edited and rewritten at the same time.
  `crates/rc-db/src/json_store.rs` is the store, `json_store/file.rs` the format
  (`{ "version": 1, "rows": [...], "next": n }`, written privately and atomically).
- **These stay in SQLite, by decision, not for later:** `connections` with its folders, port
  forwards, session preferences and credentials, `credentials`, `vault_meta`, `saved_queues` with
  its entries, `transfer_jobs`, `login_scripts` with its secrets, `rename_log`, `error_log`, and
  the `settings` table (one marker row: an old folder's settings moved to the file). Why: rows
  that only SQL can hold together - a connection with its secrets, a queue with its entries - and
  tables that grow to hundreds of thousands of rows, which a whole-file rewrite cannot serve.
  Encrypted columns stay base64 ciphertext (RC-080-11), and new secret columns are listed in
  `SECRET_COLUMNS` (`tests/secret_columns.rs` holds that against the migrations).
- **A new table follows the same split.** Person-made state read and rewritten while the program
  runs gets its own module in the file store with its own `adopt`; bulk or relational data gets a
  migration. Ask the owner before starting a table that crosses over - the thirteen above are what
  was agreed, and the rest is settled.
- **Only `rc-db` touches the table files.** Read and write them through `JsonStore` (`Db::json_store()`);
  never open a JSON file beside the database from `rc-engine` or `rcommander`, and never add a
  second store, a watcher or a cache in front of it.
- **A table that moves out keeps its module's calls**, so nothing above `rc-db` changes with it.
  `rc-db/src/migrate.rs` (`Tables::ALL`, `is_file_backed`) lists what crossed over; `cross_over`
  copies an older folder's rows out of the database and then **drops the tables it moved** - in
  that order, in one call, because after the drop there is nothing left to copy. The `CHECK`
  constraints of the table it came from are enforced in that table's module
  (`DbError::BadRow`, `DbError::NameTaken`, `DbError::BadIdentifier`), never in the store, which
  knows only shape and uniqueness.
- **The drop is not a migration, on purpose.** The migrations still create these tables and still
  seed them (migration 0033's bar "Default"), because a folder an older build wrote has rows in
  them and `adopt` must see the schema the migrations bring it to. A `DROP TABLE` migration would
  run before that read and lose an upgrading person's data. Once a folder has been opened by this
  build the tables are gone for good: `migrations.sha384` and `_sqlx_migrations` stay as they are,
  so reverting this code does not bring the tables back for that folder.
- **The retention sweep reads both sides.** `migrate::is_file_backed` says whether a table is
  pruned from its file or from the database; both keep the same order - rows older than the age
  limit first, then the lowest ids while more than the row limit remain. `RETAINED_TABLES` and
  `DURABLE_TABLES` still name the moved tables, and `retention_tests` accepts a listed table that
  a JSON file holds.
- **Nothing is exported, backed up or restored.** There is no `config.export`/`config.import`,
  no database dialog, no `backups/` folder, no staged restore and no restore digest (owner,
  2026-12-03: RC-080-19 and backup/restore retired). The only copy the program can make is
  portable mode's data move (`rc_db::Db::copy_data_to`), which carries the database,
  `ecommander.json` and every table file beside them; nothing in the window asks for it any more
  (`app.make_portable` has no button). Of the imports of *other* programs, only the OpenSSH config
  (`connections.import_ssh_config`) and the button bar import from Total Commander's
  `wincmd.ini`/`usercmd.ini` are left: the Total Commander and Remote Desktop Manager imports were
  removed by the owner on 2026-12-04 (see `docs/PROJECT_STATE.md`).
