# eCommander Architecture

Fork of rCommander. Rust workspace, Iced 0.14 GUI, English interface only. macOS Apple Silicon is
the only supported platform and the only one in the source: no `cfg(windows)`,
`cfg(target_os = "linux")` or `cfg(all(unix, not(target_os = "macos")))` branch is left, and
`rust-toolchain.toml` names `aarch64-apple-darwin` alone (docs/PROJECT_STATE.md, "Windows and
Linux removed"). Rust 2024 edition, toolchain pinned there (1.100.0).
Workspace version lives in `[workspace.package] version` and is set by
`scripts/set-version.sh`, which brings `Cargo.lock` along (`--check` holds the copies together).

The program binary is `ecommander`; it is built from the crate directory
`crates/rcommander` whose package name is `ecommander`. The directory name was
never renamed.

## Crate layers

```
rc-recover   rc-text  rc-checksum  rc-cert
        \      |         |           |
         rc-vfs ─────────┴───────────┘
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

Bottom-up: `rc-recover`, `rc-text`, `rc-checksum` and `rc-cert` are
leaves with no dependency on `rc-db` or `rc-engine`. (`rc-process` was the spawn convention that a
GUI program on Windows needs - `CREATE_NO_WINDOW`; macOS opens no console for a spawned program, so
the crate and the rule went with it. `rc-vault` sits **above**
`rc-db` (it stores and rekeys the vault row), so the vault is not a leaf. A crate
never depends on `rc-engine`; only `rcommander` and the engine itself reach the
command registry.

| Crate | Responsibility |
|---|---|
| `rc-recover` | `LogPanic` / `LockOrRecover`: a joined panic or poisoned lock is taken by name and logged. Every crate re-exports it through its own `recover.rs`. |
| `rc-text` | Byte-order marks, UTF-8/UTF-16/Windows-1252 streaming decoder (`detect`, `Decoder`). Shared by `rc-rename` name lists and `rc-engine` list files. Replaced the removed `rc-plugin-text`. |
| `rc-vfs` | Virtual file system every panel and operation works against: local, archive, device; path handling, `Entry`, backends. |
| `rc-checksum` | Checksum hashing and files (sha256sum, md5sum, SFV), TC split/combine. |
| `rc-cert` | X.509 / PEM / DER / OpenSSH key parsing and checks. No I/O, no async. |
| `rc-vault` | argon2id derivation, per-field XChaCha20-Poly1305, the lock, the rekey. Depends on `rc-db`: it stores the vault row, rekeys the encrypted columns and enforces the owner-only mode of the database file. The sealed export file (`envelope.rs`, `EXPORT_AAD`, `KdfParams::IMPORT_MAX`) went with the settings export. |
| `rc-ops` | Operations queue: copy, move, delete, mkdir, multi-rename over Vfs, with progress, pause, cancel, conflicts. |
| `rc-db` | The data layer: migrations, one serialized SQLite writer, the JSON table files, retention, the error log, and the settings **file** (see below). |
| `rc-remote` | SSH host-key trust, agents, sessions, FTP/FTPS/SFTP file systems, login-script engine and templates. |
| `rc-rename` | Multi-rename engine: TC masks, preview, conflicts, order, undo. |
| `rc-engine` | GUI-free core: panels and state, the command registry, dispatch, the event stream, host-key and certificate questions, sessions, workspaces, tabs. |
| `rc-term` | Terminal sessions: the local PTY (openpty) and the SSH channel back ends feeding `alacritty_terminal`, the shell's folder and prompt (`cwd_sync.rs`, `shell_paths.rs`, `osc.rs`), and the shells this machine has (`shells.rs`). |
| `rc-term-widget` | Fork of iced_term 0.8 that renders an `rc-term` session as an iced widget. |
| `rcommander` | The iced program: `App`, messages, effects, drawing, dialogs, i18n, theme, platform layer. |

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
- Command groups are listed once in `command_groups!` in `rc-engine/src/registry.rs`
  (43 groups, 294 ids). Adding a command means: a variant in `registry/<group>.rs`'s
  `commands!`, a row in its `COMMANDS`, and an arm in `dispatch/arms/<group>.rs`.
  `scripts/update-schema-change.sh` and `repo_lints` hold these against each other.
- A new setting is a row in `rc-engine/src/settings/schema/<area>.rs` and a page in
  `SettingPage`; `repo_lints` require every schema page to be a dialog page.
- A dialog window is one `DialogWindow` place (`app/dialog_windows/`): its own-window
  support, title, focus field and size are tables over that enum, so a new dialog is a
  variant plus the arms in `kinds.rs` and `dialog_window.rs`.
- `app/harness.rs` drives the app without a window (key scripts, the screenshot run).

## Data storage

Everything the program keeps lives in the data folder: `ecommander.json`, one JSON file per
table that changes while the program runs, and `ecommander.db` for the rest. The owner decided the
split on 2026-12-03, together with dropping backup, restore and the settings export; `AGENTS.md`
holds the rule, this section the shape.

### Settings

Settings are **not** in SQLite. They live in a JSON file beside the database, named
after the database file: `<data dir>/ecommander.db` → `<data dir>/ecommander.json`
(`rc-db/src/settings.rs`, `settings_path_for`).

- Written pretty-printed with sorted keys; values are JSON, not JSON-in-a-string,
  so a person can edit them in a text editor.
- Written atomically: temporary name beside the target, `0600`, flushed, renamed
  (`write_private_file`, `rc-db/src/private_file.rs` - the same helper a table's file uses).
- Read once when the database opens. An edit by hand takes effect at the next
  start; there is deliberately **no file watcher**.
- A file that does not parse is moved to `ecommander.json.rejected` and the run
  starts on schema defaults with an error-log line; it never blocks startup.
- Deleting the file is a reset to defaults, not a rollback: the one-time move from
  the old `settings` table is marked by the row `db.settings_migrated`, which is all the
  SQLite `settings` table holds now.
- `Db::get/set/delete/get_json_many/get_json_prefix` are the settings API; the engine's
  typed layer is `rc-engine/src/settings.rs`, its schema `settings/schema/<area>.rs`
  (185 rows on 8 pages, drawn on 11 dialog pages - `app/settings/page.rs`).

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
- Move out of the database (`rc-db/src/migrate.rs`): `Tables::ALL` is the list of the twelve
  groups that crossed over (thirteen table names; `Tabs` covers `tabs` and `dir_history`), and
  each module has an `adopt` that copies the rows out of an older build's table the first time -
  and only the first time - this build reads it, since after that the file is the person's.
  `cross_over` then drops the tables it moved, child before parent. The drop is deliberately not a
  migration: `migrations/` still create and seed these tables, and a `DROP TABLE` migration would
  run before `adopt` reads them. A folder this build has opened has no such tables any more, and
  an older build cannot use it afterwards.
- Retention (`rc-db/src/retention/prune.rs`): the sweep prunes a file-backed table in memory and a
  table still in the database in SQL batches, in the same order either way
  (`migrate::is_file_backed` picks the branch).
- Portable mode's move (`rc-db/src/copy.rs`): `Db::copy_data_to` writes the database, the settings
  and every table file into another folder; nothing there is overwritten. The command that asks
  for it (`app.make_portable`) has no button in the window since the database dialog went.

### Still SQLite, by decision

`eCommander.db` holds the connections with their folders, port forwards, session preferences and
credentials, `credentials`, the vault's row, the saved queues with their entries, the transfer
jobs, the login scripts with their secrets, the rename log and the error log, created by 32
migration files (versions up to 0034, `rc-db/migrations/`, pinned by `migrations.sha384`), plus the
`settings` table's one marker row. A database this build wrote holds 15 tables.
They stay there by the owner's decision: a connection's rows only hold together in one database
with one writer and one transaction, and the logs and the undo log grow to hundreds of thousands of
rows - a whole-file rewrite per batch is not a store for that. The secrets in them are encrypted
(`SECRET_COLUMNS`, `rc-vault`); a column that ever moves to a file moves as base64 ciphertext,
never as plain text.

## Exchange of settings: gone

- There is no `config.export` / `config.import` (RC-080-19 retired on the owner's decision of
  2026-12-03), no database dialog to offer them in, and no Settings → Import/Export page: the
  settings are the person's own `ecommander.json`, whose path and opener now sit on the Retention
  page, which is the way out of the feature the export was.
- What the exports read and wrote stays where it lives: `rc-db`'s settings file, its table files,
  `rc-vault`'s encrypted columns. `rc-vault::envelope` (`seal_export`, `open_export`,
  `SealedExport`, `EXPORT_AAD`) and the `KdfParams::IMPORT_MAX` cap went with them;
  `private_file::write_private_file` stays for the settings and the table files.
- Connections imported earlier keep their origin (`connections/origin.rs`, the
  `exchange.installation` marker and a source such as `rcexport:abc`): that is data a person sees,
  not the removed feature.
- The imports that stayed are of *other programs*: an OpenSSH config
  (`connections.import_ssh_config`) and Total Commander's **button bars and own commands**
  (`button_bars/import.rs`, `user_commands/import.rs`, read from `wincmd.ini`/`usercmd.ini`). The
  Total Commander connection/hotlist/tabs import and the Remote Desktop Manager import were removed
  by the owner on 2026-12-04; `import/tc_ini.rs`, `import/tc_password.rs`,
  `import/total_commander*.rs` and `tabs/imported.rs` stay because the button bar import and
  `%VAR%` expansion still use them, with `#[allow(dead_code)]` on the parts nothing calls.
- `Commands → Execute internal command…` (`app/internal_command.rs`, `DialogWindow::InternalCommand`,
  menu slot `commands.execute_internal`) is a searchable list of the `cm_*` names in
  `rc-engine/src/user_commands/tc_names.rs` (77 rows, table in `COMMANDS.md`); running one dispatches
  the Command of the keymap row it maps to, so a person can fire any bound action by name.

## Interface language: English only

- RC-100-47 is retired (owner, 2026-12-03). `crates/rcommander/src/i18n.rs` compiles one catalogue
  in, `crates/rcommander/src/locales/en.json` (3408 keys); a key it lacks shows itself.
  `locale.rs`, the `Lang` enum, the system-language lookup and the `appearance.language` setting
  are gone, as are `locales/{de,fr,es}.json`.
- The plural pair stays, because English agrees a word with a count: `t!("key", count = n)` picks
  `key.one` for 1 and `key.other` otherwise. Texts naming several numbers are frames of parts
  (`i18n::counted::Counted`, associated functions; `counted_texts` guards the rule).
- `format.rs` counts with `.` and `,` (`DECIMAL`, `GROUP`). Dates still follow the **system's**
  region: `format::date_pattern` and `platform/locale_format.rs` read the OS locale, not the
  app's language, and `sys-locale` is there for them.
- `repo_lints::catalogues` guards one catalogue's shape and fails if `locales/` gains a file.

## Key files

- `crates/rcommander/src/main.rs` → `app.rs` → `app/startup.rs`: the binary, the iced
  program, what is opened and ordered before the first frame.
- `crates/rcommander/src/app.rs`, `app/message.rs`, `app/effects.rs`,
  `app/subscription.rs`, `app/intercepts.rs`: messages, effects, the engine stream, keys.
- `crates/rcommander/src/app/dialog_windows.rs` and `app/dialog_windows/`: the dialog places
  (`dialog_windows/dialog_window.rs` is the `DialogWindow` enum - 31 places, each with its own-window
  support, title and size).
- `crates/rcommander/src/app/settings/`: the settings dialog - `page.rs` (the 11 pages),
  `tabs.rs` (their tabs), `view.rs` (the rows), `draft.rs`/`save.rs` (the edit).
- `crates/rcommander/src/app/palette.rs` and `app/palette/`: the command palette, the native menu
  bar (`palette/menu_bar/spec.rs`) and `palette/reach.json` (how a command without a key is
  reached; nothing checks it against the registry now).
- `crates/rc-engine/src/registry.rs` (`command_groups!`) and `registry/<group>.rs`: every
  command id, class and variant; `dispatch.rs` + `dispatch/arms/<group>.rs` run them.
- `crates/rc-engine/src/state.rs`: `Outcome`, `EngineEvent`, the panel and session types the
  app copies.
- `crates/rc-db/src/lib.rs`: `Db` - one writer connection behind a lock, a reader pool, the
  settings store, the table store (`json_store.rs`), migrations.
- `crates/rc-db/src/migrate.rs`: the tables that crossed over and the drop that finishes it.
- `crates/rc-db/src/settings.rs`, `private_file.rs`, `location.rs`, `private_dir.rs`: the
  settings file, private writes, the data folder and its owner-only modes.
- `crates/rc-engine/src/keymap.rs`, `keymap/<edit,overrides,physical,…}.rs` and
  `crates/rc-engine/keymap/default.json`: the `Chord` (with `meta`), the standard bindings, the
  person's deviations in `keys.overrides`, and which keys the window keeps (`Keymap::locked`).
- `crates/rcommander/src/platform/clipboard_files.rs`: the only place the system pasteboard is
  touched; `app/drag.rs` and `app/drag/{clipboard,dropped}.rs` run drop and paste through it.
- `crates/rcommander/src/app/internal_command.rs`: the Execute Internal Command dialog.
- `crates/rc-term/src/{shell_paths,cwd_sync,shells,integration}.rs`: how a shell names its folders,
  when the app may type a `cd` into it, which shells this machine offers, and the snippet that makes
  a shell report its folder and prompt.
- `scripts/`: `package-macos.sh`, `set-version.sh`, `cargo.sh` (build lock), `target-diet.sh`
  (cache pruner), `update-schema-change.sh`, with tests in `scripts/tests/`.

## Platform layer

`crates/rcommander/src/platform/` holds the macOS integration: the file pasteboard, the file and
colour dialogs, drag out, drop, the menu bar, popup menus, the dialog window, the key label, the
system's region. There is no `cfg` to choose between: `rc-process`, `native_window.rs`,
`platform/{windows,x11_dialog,taskbar,window_class}.rs`, `theme/{system,access}/windows.rs`,
`app/icons/windows.rs` and `app/thumbnails/{explorer,windows}.rs` all went with the platforms they
served (docs/PROJECT_STATE.md, "Windows and Linux removed").

Five of these faces answer "not available" today, because only their Windows half was ever
written; each header says so and each is a fill-in, not a rearchitecture:
`file_dialog::AVAILABLE = false` (no `NSOpenPanel`), `colour_picker::AVAILABLE = false` (no
`NSColorPanel`), `shell_menu::AVAILABLE = false` (the Finder hands out no menu for our items),
`drag_out::AVAILABLE = false` (no macOS drag started yet), and `clipboard_image::read_png() = None`
(no picture read off the pasteboard). Native file icons and the shell's thumbnails are the same
story in `app/icons.rs` and `app/thumbnails/`.

macOS specifics:
- `startup::boot` sets `title_hidden`, `titlebar_transparent`, `fullsize_content_view`
  when the Mac look is on (`theme::mac_look`), so the content reaches the top edge;
  `view.rs` leaves 30 px free for the traffic lights and `app/zoom_strip.rs` turns a
  double click on that band into a window zoom.
- `appearance.macos_look` is the macOS-only setting (`theme::mac_look`). Cmd is **not** mapped to
  Ctrl any more: `keys.macos_cmd_as_ctrl`, `MACOS_CMD_AS_CTRL_KEY` and `keymap::set_cmd_as_ctrl`
  were removed on 2026-12-04.
- Keys (`rc-engine/src/keymap.rs`, `rcommander/src/keymap.rs`): `Chord` has `ctrl`, `shift`, `alt`
  and `meta`; the logo key - Cmd - sets `meta`, `rcommander::keymap::chord` reads it from
  `modifiers.logo()`. `mac_label` prints ⌃⌥⇧⌘ in Apple's order, ⌘ for `Meta+` and ⌃ for `Ctrl+`.
  `keymap/default.json` gives the common actions `Meta+…` (copy, cut, paste, select all, new tab,
  close tab, palette, connection manager) and keeps `Ctrl+…` for the Total Commander bindings.
  `Keymap::locked` keeps its `cfg!(target_os = "macos")` branch: `Alt` with a letter types a
  character here, it does not open a menu. Quick search and the command line never take a character
  typed with Meta (`app/cmdline/keys.rs`).
- The file pasteboard is `platform/clipboard_files.rs` (`arboard`): plain paths in and out, since
  the macOS backend builds the `NSURL`s itself. `app/drag/clipboard.rs` answers `Meta+C/X/V` as
  well as `Ctrl+C/X/V`. Reading a file list back prints `sandbox_extension_consume failed` on
  stderr in this unsandboxed build; the read succeeds and the line is the system's.
- The menu bar is the system's: `platform/menu_bar.rs` hands a `muda` menu to `NSApp`
  (`init_for_nsapp`) and gets its choices back as `MenuBarMsg::Chosen`. The bar rCommander used to
  draw inside the window (`app/palette/menu_bar/drawn.rs`, the setting `appearance.menu_bar_style`)
  and the Win32 Alt plumbing (`AltKeys`, the popup-menu ordinals) went with Windows, so
  `popup_menus::follow` does nothing and the app's own menus follow the theme.
- A terminal is a `portable-pty` openpty session or an SSH channel: `rc-term/src/{wsl,wsl_path,
  wsl_shell}.rs` are gone and `shell_paths.rs` says what a shell of this machine needs - an
  absolute path in and out. `local_pty/ending.rs` and `hangup.rs` do the `SIGHUP` → `SIGTERM` →
  `SIGKILL` ladder; Windows' job object (`local_pty/job.rs`) went. `shells.rs` offers `$SHELL`,
  then `bash`, `zsh`, `sh`; PowerShell and `cmd.exe` went with the platform. `osc.rs` compares an
  OSC 7 URL's host against `HOSTNAME` and `gethostname(2)`.
- The bundle id is `com.ebolax.ecommander`; `scripts/package-macos.sh` builds the
  `.icns` from `crates/rcommander/resources/brand/eCommander-icon.png` with
  `scripts/lib/icns.py` and signs ad hoc. Portable mode is refused on macOS, so the
  bundle it stages is a user install.

Data folder (`rc-db/src/location.rs`): `~/Library/Application Support/com.ebolax.eCommander`
for a user install, or `data/` beside the program when the `ecommander.portable` marker
is present. It holds `ecommander.db`, `ecommander.json` and one JSON file per moved table.
`plugins/` and `plugin-cache/` are gone from it now; nothing reads them, and there is no
`backups/` folder.

## Conventions

- Comments and doc comments are English only (`repo_lints::no_german`).
- Every user-visible text is an `i18n` key in `crates/rcommander/locales/en.json`; a count that
  agrees with a word is the `{count}` of a `key.one`/`key.other` pair
  (`repo_lints::counted_texts`). `error.`, `keys.`, `menubar.`, `setting.` and the status-code
  prefixes are exempt from the "every key is used" half of `i18n_keys`, because they are looked
  up by code at run time - and the tests that used to hold those lists against the catalogue are
  gone with the app crate's unit tests.
- Files are kept under 500 lines (`repo_lints::file_length`); a subsystem that outgrows it
  splits into submodules re-exported where the old path was public.
- A poisoned lock or a joined panic is never taken silently
  (`repo_lints::poison`, `rc-recover`).
- `repo_lints::focus_ring` and `field_labels` require every dialog control to be a focus
  stop with a visible label.
- Tests live next to the code as `<module>_tests.rs` and are attached with
  `#[cfg(test)] #[path = "..."] mod tests;`. In `rcommander` three exist
  (`app/internal_command_tests.rs`, `app/drag/dropped_tests.rs`, `app/tabs/new_tab_tests.rs`);
  the last two drive the app without a window through `app/harness.rs`.
- `docs/` holds `ARCHITECTURE.md` and `PROJECT_STATE.md` only; `COMMANDS.md` at the repo root lists
  the `cm_*` to keymap-row mappings. Upstream's design notes
  (`docs/design.md`, `docs/performance.md`, `docs/plugins.md`, `docs/readme.md`,
  `docs/security/`) were not carried into this fork, yet comments in about 35 files still cite
  them; treat those citations as historical identifiers rather than links. `CHANGELOG.md` and
  `RELEASE-NOTES.md` are maintained per release and still carry upstream's wording.
