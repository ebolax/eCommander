# eCommander Architecture

Fork of rCommander. Rust workspace, Iced 0.14 GUI, macOS Apple Silicon only.
Rust 2024 edition, toolchain pinned in `rust-toolchain.toml` (1.100.0).
Workspace version lives in `[workspace.package] version` (currently 0.0.3) and is
propagated by `scripts/set-version.sh`.

The program binary is `ecommander`; it is built from the crate directory
`crates/rcommander` whose package name is `ecommander`. The directory name was
never renamed.

## Crate layers

```
rc-recover  rc-process  rc-text  rc-checksum  rc-cert
        \        |         |         |           |
         rc-vfs  ──────────┴─────────┴───────────┘
            |
         rc-ops ── rc-db ── rc-vault
                     \        |
                  rc-remote  rc-rename
                       \      |
                        rc-engine
                 /       |        \
            rc-term  rc-term-widget
                   \     |
                    rcommander (iced app: the `ecommander` binary)
```

Bottom-up: `rc-recover`, `rc-process`, `rc-text`, `rc-checksum` and `rc-cert` are
leaves with no dependency on `rc-db` or `rc-engine`. `rc-vault` sits **above**
`rc-db` (it stores and rekeys the vault row), so the vault is not a leaf. A crate
never depends on `rc-engine`; only `rcommander` and the engine itself reach the
command registry.

| Crate | Responsibility |
|---|---|
| `rc-recover` | `LogPanic` / `LockOrRecover`: a joined panic or poisoned lock is taken by name and logged. Every crate re-exports it through its own `recover.rs`. |
| `rc-process` | Spawn helpers; `NoConsoleWindow` trait so a spawn never opens a console. |
| `rc-text` | Byte-order marks, UTF-8/UTF-16/Windows-1252 streaming decoder (`detect`, `Decoder`). Shared by `rc-rename` name lists and `rc-engine` list files. Replaced the removed `rc-plugin-text`. |
| `rc-vfs` | Virtual file system every panel and operation works against: local, archive, device; path handling, `Entry`, backends. |
| `rc-checksum` | Checksum hashing and files (sha256sum, md5sum, SFV), TC split/combine. |
| `rc-cert` | X.509 / PEM / DER / OpenSSH key parsing and checks. No I/O, no async. |
| `rc-vault` | argon2id derivation, per-field XChaCha20-Poly1305, the lock. Depends on `rc-db`: it stores the vault row, rekeys the encrypted columns and enforces the owner-only mode of the database file. |
| `rc-ops` | Operations queue: copy, move, delete, mkdir, multi-rename over Vfs, with progress, pause, cancel, conflicts. |
| `rc-db` | The data layer: migrations, one serialized SQLite writer, the JSON table files, retention, the error log, and the settings **file** (see below). |
| `rc-remote` | SSH host-key trust, agents, sessions, FTP/FTPS/SFTP file systems, login-script engine and templates. |
| `rc-rename` | Multi-rename engine: TC masks, preview, conflicts, order, undo. |
| `rc-engine` | GUI-free core: panels and state, the command registry, dispatch, the event stream, host-key and certificate questions, sessions, workspaces, tabs. |
| `rc-term` | Terminal sessions: local PTY / SSH channel back ends feeding `alacritty_terminal`. |
| `rc-term-widget` | Fork of iced_term 0.8 that renders an `rc-term` session as an iced widget. |
| `rcommander` | The iced program: `App`, messages, effects, drawing, dialogs, settings, i18n, theme, platform layer. |

## Command and event flow

Every user action, key binding and menu entry becomes one `rc_engine::Command`.

```
key/click  ->  App::apply(Message)            (crates/rcommander/src/app.rs)
             ->  intercept chain              (app/intercepts.rs, top layer first)
             ->  Vec<Effect>                  (app/message.rs)
             ->  App::update runs effects      (app/effects.rs)
                  Effect::Dispatch(panel, [Command])
             ->  Engine::dispatch(command)     (rc-engine/src/dispatch.rs)
                  group arms from command_groups! (rc-engine/src/registry.rs,
                  one list builds the enum, GROUPS, the dispatch match)
             ->  state written, EngineEvent published
             ->  subscription stream  ->  Message::Engine(event)  ->  App::apply
```

- `App` holds no panel state of its own: `Pane::show` copies the engine's state,
  so the screen always reflects the engine.
- The job queue (`app/message.rs`, `app/subscription.rs`) is one stream: commands
  reach the engine in key order; piled-up cursor steps coalesce (`app/coalesce.rs`).
- Command groups are listed once in `command_groups!` in `rc-engine/src/registry.rs`.
  Adding a command means: a variant in `registry/<group>.rs`'s `commands!`, a row in
  its `COMMANDS`, and an arm in `dispatch/arms/<group>.rs`. `scripts/update-schema-change.sh`
  and `repo_lints` hold these against each other.
- A new setting is a row in `rc-engine/src/settings/schema/<area>.rs` and a page in
  `SettingPage`; `repo_lints` require every schema page to be a dialog page.

## Data storage

Everything the program keeps lives in the data folder: `ecommander.json`, one JSON file per
table that changes while the program runs, and `ecommander.db` for the rest. The owner decided the
split on 2026-12-03, together with dropping backup and restore; `AGENTS.md` holds the rule, this
section the shape.

### Settings

Settings are **not** in SQLite. They live in a JSON file beside the database, named
after the database file: `<data dir>/ecommander.db` → `<data dir>/ecommander.json`
(`rc-db/src/settings.rs`, `settings_path_for`).

- Written pretty-printed with sorted keys; values are JSON, not JSON-in-a-string,
  so a person can edit them in a text editor.
- Written atomically: temporary name beside the target, `0600`, flushed, renamed
  (`write_private_file`, `rc-db/src/private_file.rs` - the same helper a table's file and an
  export use).
- Read once when the database opens. An edit by hand takes effect at the next
  start; there is deliberately **no file watcher**.
- A file that does not parse is moved to `ecommander.json.rejected` and the run
  starts on schema defaults with an error-log line; it never blocks startup.
- Deleting the file is a reset to defaults, not a rollback: the one-time move from
  the old `settings` table is marked by the row `db.settings_migrated`, which is all the
  SQLite `settings` table holds now. The restore digests that also lived there went with
  the backup and restore feature.
- `Db::get/set/delete/get_json_many/get_json_prefix` are the settings API; the engine's
  typed layer is `rc-engine/src/settings.rs`.

### One file per table

What a person makes and edits, and what the program rewrites while it runs, is its own file, named
after the table it came from:
`themes.json`, `button_bars.json`, `column_sets.json`, `workspaces.json`, `tabs.json`,
`dir_history.json`, `dir_frequent.json`, `hotlist.json`, `known_hosts.json`,
`revoked_host_keys.json`, `tls_certificates.json`, `user_commands.json`,
`start_menu_items.json`. `ecommander.json` is settings only. A table with no rows writes no file.

- Format (`rc-db/src/json_store/file.rs`): `{ "version": 1, "rows": [...], "next": n }`. Rows
  keep the fields the table's module defines, so a person reading the file sees themes, not
  serialised SQL. `next` is the id counter: an id is never handed out twice, as `AUTOINCREMENT`
  did; a file written by hand needs no counter, the rows say what the next id is.
- Store (`rc-db/src/json_store.rs`): rows cached in memory behind one lock, written on every
  change through `write_private_file` (there is no transaction to defer to). A file that does not
  parse is moved aside as `<table>.json.rejected` and the table starts empty.
- A table's module keeps its own rules: uniqueness, name length, the `CHECK` constraints its
  migration had, and the order it lists rows in. `JsonStore` checks only shape and uniqueness.
- Move out of the database (`rc-db/src/migrate.rs`): `Tables::ALL` names what crossed over, and
  each module has an `adopt` that copies the rows out of an older build's table the first time -
  and only the first time - this build reads it, since after that the file is the person's.
  `cross_over` then drops the tables it moved, child before parent. The drop is deliberately not a
  migration: `migrations/` still create and seed these tables, and a `DROP TABLE` migration would
  run before `adopt` reads them. A folder this build has opened has no such tables any more, and
  an older build cannot use it afterwards.
- Retention (`rc-db/src/retention/prune.rs`): the sweep prunes a file-backed table in memory and a
  table still in the database in SQL batches, in the same order either way.
- Portable mode's move (`rc-db/src/copy.rs`): `Db::copy_data_to` writes the database, the settings
  and every table file into another folder; nothing there is overwritten.

### Still SQLite, by decision

`eCommander.db` holds the connections with their folders, port forwards, session preferences and
credentials, `credentials`, the vault's row, the saved queues with their entries, the transfer
jobs, the login scripts with their secrets, the rename log and the error log, created by 32
migration files (versions up to 0034, `rc-db/migrations/`, pinned by `migrations.sha384`), plus the
`settings` table's one marker row. A database this build wrote holds 15 tables.
They stay there by the owner's decision: a connection's rows only hold together in one database
with one writer and one transaction, and the logs and the undo log grow to hundreds of thousands of
rows - a whole-file rewrite per batch is not a store for that. The thirteen tables that crossed
over are dropped from the database at the open that moves them (see above), so a database this
build wrote holds only what is listed here. The secrets in them are encrypted
(`SECRET_COLUMNS`, `rc-vault`); a column that ever moves to a file moves as base64 ciphertext,
never as plain text.

## Exchange of settings: gone

- There is no `config.export` / `config.import` (RC-080-19 retired on the owner's decision of
  2026-12-03), no database dialog to offer them in and no Settings → Import/Export page: the
  settings are the person's own `ecommander.json`, opened from the Retention page and edited by
  hand, which is the way out of the feature the export was.
- What the exports read and wrote stays where it lives: `rc-db`'s settings file, its table files,
  `rc-vault`'s encrypted columns. `rc-vault::envelope` (the sealed export file, `EXPORT_AAD`,
  `KdfParams::IMPORT_MAX`) went with them; `private_file::write_private_file` stays for the
  settings and the table files.
- Connections imported earlier keep their origin (`connections/origin.rs`, the
  `exchange.installation` marker and a source such as `rcexport:abc`): it is data the person sees,
  not the removed feature.
- The imports that stayed are of *other programs*: Total Commander, Remote Desktop Manager and an
  OpenSSH config (`import.*`, `connections.import_ssh_config`), each from the Configuration menu.
- Portable mode's data move (`rc_db::Db::copy_data_to`, `app.make_portable`) stays, but nothing in
  the window offers it: the database dialog carried that button, and this macOS-only target refuses
  portable mode anyway. The `ecommander.portable` marker beside the program still works.

## Key files

- `crates/rcommander/src/main.rs` → `app.rs` → `app/startup.rs`: the binary, the iced
  program, what is opened and ordered before the first frame.
- `crates/rcommander/src/app.rs`, `app/message.rs`, `app/effects.rs`,
  `app/subscription.rs`, `app/intercepts.rs`: messages, effects, the engine stream, keys.
- `crates/rc-engine/src/registry.rs` (`command_groups!`) and `registry/<group>.rs`: every
  command id, class and variant; `dispatch.rs` + `dispatch/arms/<group>.rs` run them.
- `crates/rc-engine/src/state.rs`: `Outcome`, `EngineEvent`, the panel and session types the
  app copies.
- `crates/rc-db/src/lib.rs`: `Db` - one writer connection behind a lock, a reader pool, the
  settings store, the table store (`json_store.rs`), migrations.
- `crates/rc-db/src/migrate.rs`: the tables that crossed over and the drop that finishes it.
- `crates/rc-db/src/settings.rs`, `private_file.rs`, `location.rs`, `private_dir.rs`: the
  settings file, private writes, the data folder and its owner-only modes.

## Platform layer

`crates/rcommander/src/platform/` holds the OS integration: file and colour dialogs,
drag/drop, menu bar, taskbar, window class, clipboard. Selection is by
`cfg(target_os = "macos")` / `cfg(all(unix, not(target_os = "macos")))` /
`cfg(windows)`; on this target only the macOS and generic-unix paths compile.

macOS specifics:
- `startup::boot` sets `title_hidden`, `titlebar_transparent`, `fullsize_content_view`
  when the Mac look is on (`theme::mac_look`), so the content reaches the top edge;
  `view.rs` leaves 30 px free for the traffic lights and `app/zoom_strip.rs` turns a
  double click on that band into a window zoom.
- `appearance.macos_look` and `appearance.macos_cmd_as_ctrl` are the two macOS-only
  settings; `keymap::set_cmd_as_ctrl` maps Cmd to Ctrl.
- The bundle id is `com.ebolax.ecommander`; `scripts/package-macos.sh` builds the
  `.icns` from `crates/rcommander/resources/brand/eCommander-icon.png` with
  `scripts/lib/icns.py`.

Data folder (`rc-db/src/location.rs`): `~/Library/Application Support/com.ebolax.eCommander`
for a user install, or `data/` beside the program when the `ecommander.portable` marker
is present. It holds `ecommander.db`, `ecommander.json`, one JSON file per moved table
(see above), and `shell-integration/`. `plugins/` and `plugin-cache/` may still be there from
before the plugin removal; nothing reads them.

## Conventions

- Comments and doc comments are English only (`repo_lints::no_german`).
- Every user-visible text is an `i18n` key in `crates/rcommander/locales/en.json`, the one
  catalogue: eCommander is English only, so there is no `Lang`, no language setting and no system
  language lookup (RC-100-47 retired, owner 2026-12-03). A count that agrees with a word is still
  the `{count}` of a `key.one`/`key.other` pair (`repo_lints::counted_texts`).
- Files are kept under 500 lines (`repo_lints::file_length`); a subsystem that outgrows it
  splits into submodules re-exported where the old path was public.
- A poisoned lock or a joined panic is never taken silently
  (`repo_lints::poison`, `rc-recover`).
- `repo_lints::focus_ring` and `field_labels` require every dialog control to be a focus
  stop with a visible label.
- Tests live next to the code as `<module>_tests.rs` and are attached with
  `#[cfg(test)] #[path = "..."] mod tests;`.
- `docs/` currently holds `ARCHITECTURE.md` and `PROJECT_STATE.md` only. Upstream's
  design notes (`docs/design.md`, `docs/performance.md`, `docs/plugins.md`,
  `docs/readme.md`, `docs/security/`) were not carried into this fork, yet about forty
  code comments still cite them; treat those citations as historical identifiers rather
  than links. `CHANGELOG.md` and `RELEASE-NOTES.md` are maintained per release and still
  carry upstream's wording.
