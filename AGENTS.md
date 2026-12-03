# eCommander Development Rules

eCommander is a macOS Apple Silicon (aarch64-apple-darwin) fork of rCommander: a Rust
workspace with an Iced 0.14 GUI. See `docs/ARCHITECTURE.md` for the structure and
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
- Keep macOS ARM compatibility; it is the only supported target.
- Do not bump the workspace version. The owner manages releases manually.
- Explain your changes and any remaining limitation when you finish.

## Comments and docs

- Comments and doc comments are English only.
- Comments explain **why**, naming the rule or decision they serve (e.g. `RC-100-09`),
  not what the next line of Rust obviously does.
- User-visible text is never a literal in code: add its key to `crates/rcommander/locales/en.json`.
  English is the only interface language (owner, 2026-12-03: RC-100-47 retired), so there is one
  catalogue and no language setting; `locale.rs` and `typography.rs` went with the other languages.

## Layout constraints that the lints enforce

- **No Rust file or script over 500 lines.** Split a subsystem into submodules and
  re-export them where the old path was public.
- One test file per module: `<name>_tests.rs`, attached with
  `#[cfg(test)] #[path = "<name>_tests.rs"] mod tests;`.
- A poisoned lock or a joined panic is never taken silently: use the crate's
  `recover.rs` (`lock_or_recover`, `log_panic`).
- Every new setting is a row in `rc-engine/src/settings/schema/<area>.rs` on an existing
  `SettingPage`; every schema page must be a dialog page.
- Every command is a group row plus a variant plus a dispatch arm, all keyed by the same
  id, driven from the single `command_groups!` list in `rc-engine/src/registry.rs`.
- Every checkbox, toggler, pick list, radio, slider and hand-drawn button in a dialog is
  a focus-ring stop, and every text field has a visible label.
- A spawn must request no console window (`rc-process::NoConsoleWindow`).

## Build commands

```sh
cargo check -p ecommander              # routine validation (or --workspace)
cargo check --workspace --all-targets   # includes tests and repo lints
cargo test -p <crate>                   # tests for the affected crate only
cargo test -p ecommander --test repo_lints   # the repository's own rules
cargo run --bin ecommander              # GUI testing
scripts/target-diet.sh --report         # what the build cache holds twice over
```

- Run tests only for affected crates; the full suite takes minutes.
- Never run a release build during development; use `cargo check`. For a quick
  optimized package use `cargo build --profile release-test` or
  `scripts/package-macos.sh --profile release-test`.
- Never run `cargo clean` unless the owner asks; the cache is what makes a build quick.
- Cargo keeps one tree per compilation unit and never collects a superseded one, so `target/` grows
  with every change of profile, of feature unification (a `-p` run after a `--workspace` one) or of
  a dependency's hash. Prune it with `scripts/target-diet.sh`, which keeps the newest tree of every
  unit: `--report` to see the duplicates, `--dry-run` to change nothing, `--days 30` and `--all`
  for the wider cuts. Do that in preference to a `cargo clean`.
- Do not package anything during development; only `scripts/package-macos.sh` produces
  a bundle, into `artifacts/macos/ecommander-<version>-macos-aarch64/eCommander.app`
  (it stages a folder and writes no `.zip`).

## Known trap

`cargo fmt --all` fails: 24 `mod windows;` / `mod x11_dialog;` declarations remain from
the deleted platform files (see `docs/PROJECT_STATE.md`, Known issues 1), and rustfmt
resolves modules regardless of cfg. Format only the files you touched, and name the
edition, which a bare `rustfmt <file>` does not read from the manifest:

```sh
rustfmt --edition 2024 <file> [<file> ...]
```

rustfmt still walks a file's `mod` children, so formatting one module can rewrite
neighbouring files you did not touch; run `git status` afterwards and revert anything
unrelated. Treat fixing the stale declarations as separate work.

## Tests

- One test file per module, `#[cfg(test)] #[path = "<name>_tests.rs"] mod tests;`.
- `repo_lints` (`crates/rcommander/tests/repo_lints/`) is the ruleset: file length, i18n
  keys, focus ring, field labels, counted texts, poison, command ids and so on. Run it
  with `cargo test -p ecommander --test repo_lints`.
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
  yourself with `shasum -a 384` and commit it with the migration.
- `RETAINED_TABLES` and `DURABLE_TABLES` (`rc-db/src/retention.rs`) must name every table
  the migrations create - including the ones that live in a JSON file now, whose limits the
  sweep enforces from the file. `retention_tests` holds both lists against the schema.

## Settings and data

Storage is decided per table, and the owner settled it on 2026-12-03: what a person makes and
edits lives in one JSON file per table beside the database, what is relational, secret-bearing or
written in bulk stays in `eCommander.db`. The same decision removed backup and restore.

- **`ecommander.json` holds the person's settings and nothing else.** They stay
  hand-editable, and a change takes effect only after a restart, by design (no file watcher).
- **State that changes while the program runs is its own file**, named after the table it came
  from: `themes.json`, `button_bars.json`, `column_sets.json`, `workspaces.json`, `tabs.json`,
  `dir_history.json`, `dir_frequent.json`, `hotlist.json`, `known_hosts.json`,
  `revoked_host_keys.json`, `tls_certificates.json`, `user_commands.json`,
  `start_menu_items.json`. Such a value never goes into `ecommander.json`: the settings file and
  the state files must not be edited and rewritten at the same time.
  `crates/rc-db/src/json_store.rs` is the store, `json_store/file.rs` the format
  (`{ "version": 1, "rows": [...] }`, written privately and atomically).
- **These stay in SQLite, by decision, not for later:** `connections` with its folders, port
  forwards, session preferences and credentials, `credentials`, `vault_meta`, `saved_queues` with
  its entries, `transfer_jobs`, `login_scripts` with its secrets, `rename_log`, `error_log`, and
  the `settings` table (one marker row: an old folder's settings moved to the file). Why: rows
  that only SQL can hold together - a connection with its secrets, a queue with its entries - and
  tables that grow to hundreds of thousands of rows, which a whole-file rewrite cannot serve.
  Encrypted columns move as base64 ciphertext, never as plain text (RC-080-11), and new secret
  columns are listed in `SECRET_COLUMNS` (`tests/secret_columns.rs` holds that against the
  migrations).
- **A new table follows the same split.** Person-made state read and rewritten while the program
  runs gets its own module in the file store with its own `adopt`; bulk or relational data gets a
  migration. Ask the owner before starting a table that crosses over - the thirteen above are what
  was agreed, and the rest is settled.
- **Only `rc-db` touches the table files.** Read and write them through `JsonStore` (`Db::json_store()`);
  never open a JSON file beside the database from `rc-engine` or `rcommander`, and never add a
  second store, a watcher or a cache in front of it.
- **A table that moves out keeps its module's calls**, so nothing above `rc-db` changes with it.
  `rc-db/src/migrate.rs` lists what crossed over; `cross_over` copies an older folder's rows out of
  the database and then **drops the tables it moved** - in that order, in one call, because after
  the drop there is nothing left to copy. The `CHECK` constraints of the table it came from are
  enforced in that table's module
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
- **There is no backup and no restore**: no `backups/` folder, no staged restore, no restore
  digest. The only copy the program makes is portable mode's data move
  (`rc_db::Db::copy_data_to`), which carries the database, `ecommander.json` and every table
  file beside them.
