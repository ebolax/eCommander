# Project State

Snapshot: 2026-12-05, the work of removing Windows and Linux, committed on top of `e0b3153`
(*docs: rewrite the state and rules against the current source*). The working tree carries the
owner's uncommitted `Cargo.toml`/`Cargo.lock` version bump and their edits to `YAPILACAK.md`;
both are theirs, never part of a task's commit - `scripts/set-version.sh --check` agrees with
`Cargo.toml`, and the number itself belongs to the owner (AGENTS.md, "Bump the workspace version
only when the owner asks").

This snapshot's work is **the removal of every Windows and Linux part** (owner, 2026-12-05):
the app runs on macOS Apple Silicon and nowhere else, so the platform `cfg` branches, the WSL
subsystem, the Win32 and X11 modules and the settings that chose between them are gone. See the
section "Windows and Linux removed" below and Known issues 5.

Counts, verified from the source: 14 crates (`crates/*`; `rc-process` went; the binary's package is
`ecommander`, the crate directory is still `crates/rcommander`), 43 command groups with **294**
command ids, 32 migration files (up to 0034, all pinned), 8 settings-schema pages / 11 dialog pages
/ **185** rows in `SETTINGS`, 5 retained tables, **3408** keys in the single `locales/en.json`,
13 JSON table file names beside `eCommander.db`, 15 tables in a live database, 369 files under
`app/`, 31 `DialogWindow` places, 248 `reach.json` rows, 36 `repo_lints` tests, and **no
`cfg(windows)`, `cfg(target_os = "linux")` or `cfg(all(unix, not(target_os = "macos")))` left
anywhere in `crates/`**.

Verified current state:

```
cargo check --workspace --all-targets        → 0 errors, 0 code warnings
                                            (no manifest warning: rc-engine's roxmltree went too)
cargo test --workspace                       → 1761 passed, 0 failed, 26 ignored
cargo test -p ecommander --test repo_lints   → 36 passed, 0 failed
cargo fmt --all --check                      → runs to the end (only style drift; see Known 1)
cargo run --bin ecommander                   → window opens, no warning of ours on stderr
bash scripts/tests/package.sh                → 24 passed
bash scripts/tests/package-macos.sh          → 24 passed
bash scripts/tests/target-diet.sh            → 44 passed
```

## What this fork is

A macOS Apple Silicon-only fork of rCommander, rebranded to eCommander, English-only and stripped
of the subsystems the owner does not use, and of Windows and Linux as platforms (2026-12-05):
the source builds for `aarch64-apple-darwin` and carries no branch for any other operating system.
The upstream release it branched from was 0.28.0; a copy of that source is at
`/Users/ebolax/Google Drive/Temp/rCommander-0.28.0.zip` (the only remaining reference for deleted
subsystems).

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
| **Windows and Linux as platforms** (2026-12-05) | Every `cfg(windows)`, `cfg(not(windows))`, `cfg(all(unix, not(target_os = "macos")))` and `cfg(target_os = "linux")` branch, the whole WSL subsystem, and the Win32/X11 modules - see the section below. 41 source files and 5 workflows/scripts deleted, ~180 changed. |
| **`keys.macos_cmd_as_ctrl`** (2026-12-04) | The setting, `MACOS_CMD_AS_CTRL_KEY`, `SettingPage::Keyboard`'s row, `rcommander::keymap::{set_cmd_as_ctrl,CMD_AS_CTRL,cmd_as_ctrl}` and its two keys. Cmd is a modifier of its own now; see the next section. |

### Windows and Linux removed (2026-12-05, owner's decision)

macOS on Apple Silicon is the only target, so the source now says so: **no `cfg` for another
operating system is left in `crates/`** (`rg` for `cfg(windows)`, `cfg(target_os = "linux")`,
`cfg(all(unix, not(target_os = "macos")))`, `mod windows;`, `mod x11_dialog;` returns nothing) and
`rust-toolchain.toml` lists `aarch64-apple-darwin` alone.

| Area | What went | What stands |
|---|---|---|
| **WSL** | `rc-vfs/src/wsl{,/decode,/details,/query}.rs`, `rc-term/src/{wsl,wsl_path,wsl_shell}.rs`, `rc-engine/src/{commands,registry,dispatch/arms}/wsl.rs` and the `wsl` command group (`wsl.list_distros`, `wsl.refresh`), `EngineEvent::WslDistros`, `Outcome::WslDistros`, `Engine::inner.wsl` (`WslCatalog`), `rc-vfs::paths`' `wsl_unc_path`/`parse_wsl_unc`/`WslPath`/`case_sensitive_at`, `DriveGroup::Wsl`, `DriveKind::Wsl`, `TermSpec::Wsl`, `FollowStatus::OtherSystem`, `TermError::{WslUnavailable,UnknownDistro}`, `ShellPaths`/`WslCwd`/`HomeReason`/`ShellChoice`/`WslLaunch` (`rc-term/src/shell_paths.rs` is what is left), the terminal command's `distro`, the drive bar's distribution group, the git-in-WSL host, the WSL watcher's poll rule, the connection manager's WSL config import and the Themes tab's WSL section (`appearance.wsl_themes`, `SettingKind::WslThemes`, `settings/schema/wsl_themes.rs`, `themes_page/wsl.rs`, `theme/themes/connections.rs`' distro theming); 11 catalogue keys. | Git marks, panel follow, workspaces and themes all keep their single macOS path. |
| **Win32 / X11 modules** | `rc-process` (whole crate: `NoConsoleWindow`, `Detached`, `CREATE_NO_WINDOW`), the `repo_lints::no_console_window` rule, `rcommander/src/native_window.rs` (HWND), `platform/{taskbar,window_class,x11_dialog,windows}.rs`, `theme/{system,access}/windows.rs`, `app/icons/windows.rs`, `app/thumbnails/{explorer,windows}.rs`, `rc-vfs/src/{system_folder,local/windows,local/reparse,local/link_target,device/windows,device/gvfs}.rs`, `rc-ops/src/{trash/windows,zone/windows}.rs`, `rc-remote/src/agent/windows.rs`, `rc-engine/src/{drives/windows,drives/wnet,drives/letters,drives/mounts,search/everything,search/walk/candidates,commands/elevate}` internals, `rc-engine/src/import/total_commander_path`'s registry read, `integration/pwsh.ps1`, the Win32 `AltKeys`/`BarPaint`/popup-menu ordinals, the drawn menu bar (`app/palette/menu_bar/{drawn,view}.rs`, `appearance.menu_bar_style`), Windows' high-contrast/text-scale/screen-reader reads and `Message::SystemAccess`. | `platform/` is the macOS face only; `theme/access.rs` keeps the contrast and scale machinery for a macOS reader that does not exist yet, with the reason in its header. |
| **Windows-shaped path handling** | `rc-vfs::paths`' long-path (`\\?\`) work: `long_path`, `strip_verbatim`, `verbatim`, `unverbatim` - and every call of them in `rc-vfs`, `rc-ops` and `rc-engine`. | `drive_letter`, `network_path` and the archive-name cleaning stay: they judge **foreign text** (a name inside an archive, a `%VAR%` of `wincmd.ini`, a path a terminal printed), which is data this Mac receives, not a platform it runs on. `rc-rename`'s `NameRules::Windows` stays for the same reason: it is the one name rule the program holds a name to so a file survives a share or an archive (`names.rs`). |
| **Linux / other-Unix paths** | `/proc/mounts` and `/proc/self/status` reads (`umask` is taken by `umask(2)` alone), `renameat2(RENAME_NOREPLACE)` (`local.rs` uses `vfs::rename_after_look`), `copy_file_range`/`CopyFileExW` (`local/system_copy.rs` answers `Unsupported`, the caller streams), `fcopyfile` remains unimplemented as before, gvfs MTP hub, `system_fonts::apply()` (fontconfig), the X11 `WM_CLASS`/`app_id`, the Wayland check in `dialog_window::hides()` (macOS always hides), `AgentSource::{OpenSshPipe,Pageant}`, `WindowsAgents`, `ssh.agent_sources`, `not(target_os = "macos")` branches in `device.rs`, `space.rs`, `local.rs`. | `rc-remote/src/agent/unix.rs` (`SSH_AUTH_SOCK` socket) is macOS' transport; `rc-engine/src/drives/unix.rs` is the macOS drive source (it reads `mount`, not `/proc/mounts`). |
| **Settings that chose a platform** | `appearance.wsl_themes`, `appearance.menu_bar_style`, `search.everything`, `thumbnails.explorer`, `terminal.paste_right_click`, `ssh.agent_sources` (already off the schema); `SettingKind::WslThemes`. 4 schema rows gone → **185 rows**, eight schema pages, eleven dialog pages. | `appearance.dialog_windows` (dialogs in windows of their own) is unrelated to Windows; its module was renamed `settings/schema/dialog_windows.rs` so the name stops saying otherwise. `appearance.macos_look` stays. |
| **Commands** | the whole `wsl` group (2 ids) → **43 groups, 294 ids**, two `reach.json` rows. | `drives.map_network`/`unmap_network` stay: macOS mounts and unmounts a share through `osascript` (`drives/{macos,share}.rs`). |
| **Tools and CI** | `.github/workflows/{package-channels,packages-repo,fuzz,live}.yml` (their scripts are gone), `scripts/screenshots.sh` + `scripts/screenshots/` (drove `run-windows.sh`, long deleted), `scripts/tests/{plugin-sdk.sh,lib/release-fixture.sh}`, `RC_CARGO_XWIN_VERSION`/`RC_WASM_TOOLS_VERSION`/`RC_KOMAC_*`/`RC_NFPM_*` pins, the plugin staging in `scripts/lib/package.sh`, `rc_process` from three manifests, `roxmltree` from `rc-engine` and the workspace. | `ci.yml` and `release.yml` rewritten for the single target: clippy + tests + `repo_lints` + script tests on `macos-15`, and a release that stages `eCommander.app` and publishes it with `SHA256SUMS`. `scripts/tests/{package.sh,package-macos.sh}` rewritten to the scripts that exist (24 assertions each, all passing). |

Also removed with them, as unused leftovers of the deleted files: `rc-engine/src/drives/{wnet,letters,mounts}.rs`,
`rc-engine/src/commands/{denied_link,exchange_connections_values}.rs` (the second orphaned by the
settings export), and `rc-engine/src/secrets/key_path.rs`' WSL share exception - a key is now read
only from an absolute `/...` path.

Kept on purpose, and why:

- **Total Commander imports** (`wincmd.ini`, `usercmd.ini`, `%VAR%`, the `cm_*` names and their
  list files, `NameRules::Windows`): the owner kept the feature on 2026-12-04; a person imports a
  bar made on Windows and expects it to work. It reads foreign files; it is not a platform branch.
- **`LinkKind::{Shortcut, Junction}`, `Attributes.windows`/`WindowsFlags`, `BackendId::Device`,
  `FsRules::{WINDOWS, UNIX}`, `SettingKind::Text`'s CRLF handling and `PropertyCapabilities`'s
  `windows_flags`/`set_created`**: a data model that describes foreign files and saved rows, not
  code that runs Windows APIs. `unix.rs` refuses the kinds macOS cannot make, exactly as before.
  Removing them changes saved JSON shapes and the properties dialog for no behavioural gain;
  flagged below as a candidate follow-up.
- **`rc-vfs/src/device/*`**: the MTP backend's OS-neutral half. With WPD (Windows) and gvfs (Linux)
  gone, `system_hub()` returns `NoDevices`, which is what macOS always did; the cache, `DeviceFs`
  and the fake device still carry the tests `rc-ops` runs.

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

## Completed on 2026-12-05, verified

- Windows and Linux removed as above; `cargo check --workspace --all-targets` is clean, 1761 tests
  pass, the 36 `repo_lints` pass, the app opens with no warning of ours, and `cargo fmt --all`
  resolves every module (Known issues 1).
- `cargo test -p rc-vfs` 205, `-p rc-term` 92, `-p rc-ops` 392, `-p rc-remote` 348,
  `-p rc-db` 307, `-p rc-rename` 121, `-p rc-checksum` 65.
- WSL's terminal follow rules collapsed into `rc-term/src/{shell_paths,cwd_sync}.rs`: a shell of
  this machine is named by an absolute path and reports one, so the two-way translation and
  `FollowStatus::OtherSystem` are gone. `osc.rs` now takes the machine's host name from
  `gethostname(2)` (nix's `hostname` feature) instead of `COMPUTERNAME` and `/proc`, which fixes
  OSC 7 on a Mac started from a bundle: it has no `HOSTNAME` of its own.
- `local_pty.rs`: the Windows job-object module and its `#[cfg(not(windows))]` stand-in are one
  documented macOS stub; ending is `SIGHUP` → `SIGTERM` → `SIGKILL` (`hangup.rs`), as before.
- `scripts/tests/{package.sh,package-macos.sh}` rewritten against the scripts that exist, and
  `package-macos.sh`'s repack guard fixed: it read a staged `VERSION.txt` as a zip member, so a
  second run of the same commit always failed. `rc_package_guard_text` reads the plain file.

## Known issues

1. **The tree is not uniformly formatted.** `cargo fmt --all` no longer aborts - every stale
   `mod windows;` / `mod x11_dialog;` declaration went with the platform files - but it reports
   ~600 files of style drift inherited from upstream, so a whole-tree run buries a change.
   Format only the files you touched, with `--edition 2024`, and revert what rustfmt's module walk
   rewrote beside them. Fixing the drift is separate work.
2. **The app crate is barely tested.** Three `*_tests.rs` exist (see Completed); the 25 modules the
   old comments cite are still gone. `error.`/`keys.`/`menubar.`/`setting.` catalogue keys,
   `reach.json` and the Appearance tab list in `app/settings/tabs.rs` are not machine-checked.
3. **`reach.json` still carries rows for commands that no longer exist** - `inventory.*` (4),
   `mcp.*` (2), `plugins.*` (8), `secrets.*` (5): 19 of 248 rows. Rows for a missing command are
   ignored at run time.
4. **Vestigial Settings → Plugins page.** `Page::Plugins`, `SettingPage::Plugins`, the
   `settings.plugins` menu slot and `Tab::Installed` remain; the page has zero schema rows.
5. **Windows-shaped data model left on purpose** (see the section above):
   `LinkKind::{Shortcut, Junction}`, `Attributes.windows`/`WindowsFlags`,
   `PropertyCapabilities::{windows_flags, set_created}`, `PropertyChange::{hidden, system, archive}`,
   `BackendId::Device` and the device backend's neutral half, `FsRules::{WINDOWS, UNIX}`,
   `rc_vfs::drive_letter`/`network_path`, the archive's `UnsafeName::{Unc, DriveLetter}`, and the
   zone (Mark-of-the-Web) shape in `rc-ops/src/{zone,zone_keep}.rs` with `SUPPORTED = false`.
   Each describes foreign data or a saved JSON row rather than a platform this build runs on, and
   each removal touches a dialog and its stored shape - ask before starting one.
   `theme/access.rs` likewise keeps the contrast/scale machinery its header says nothing reads.
6. **CI is a rewrite, not a proven pipeline.** `.github/workflows/{ci,release}.yml` are new for the
   single target and have not run on GitHub Actions yet; the actions they call are pinned loosely
   (`actions/*@v4`) where the old files pinned commits. `.github/actions/{free-runner-disk,setup-rust}`
   are still in the tree, the first used by nothing now.
7. **`app.make_portable` has no entry point.** The command, `commands/portable.rs` and
   `Db::copy_data_to` stayed with `#[allow(dead_code)]` markers; portable mode is refused on macOS.
8. **Non-code build warnings.** Dev builds print `ld: __eh_frame section too large`; `block v0.1.6`
   is a future-incompat from a transitive `objc` dependency.
9. **`fuzz/` still holds targets for removed parsers** (`mcp_request`, `plugin_manifest`, and
   `everything_reply`, which went with the Everything search), and `fuzz/fuzz_targets/` no longer
   matches what `cargo check` builds; there is no `scripts/fuzz.sh` to run them and no CI job for
   them since `fuzz.yml` went.
10. **Stale prose.** Several `Cargo.toml` `description` fields still say "rCommander", `rc-cert`
    says "for the built-in viewer", comments in ~35 files cite `docs/{design,performance,plugins,
    readme}.md` and `docs/security/remote.md`, none of which came into this fork, and comments in
    ~150 files still explain Windows or Linux behaviour they no longer describe (the platform
    sweep fixed the ones attached to removed code). `CHANGELOG.md` is the owner's three-line
    Turkish scratch list; `RELEASE-NOTES.md` still describes upstream releases - which
    `release.yml` now publishes the sections of, so that file has to be written per version.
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
16. **Nothing drags out of the window, no shell file dialog, no colour panel, no picture paste and
    no native icons on macOS.** All five had only a Windows implementation; their `platform` faces
    now answer "not available" with the reason in their header. They are the owner's open list
    (`YAPILACAK.md`), not gaps this change introduced - except that removing the Windows halves made
    the absence explicit.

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
  editing commands. `default.json` is the one map, for the one platform.
- **The pasteboard stays behind one module** (`platform/clipboard_files.rs`), so `arboard` never
  reaches the app layer, and the cut mark it cannot store is kept in that module rather than in
  engine state.
- **`incremental = false` for dev builds** and `scripts/target-diet.sh` for the rest.
- **Step 2 of the cleanup was declined by the owner.** Login scripts, port forwarding, the queue
  window, saved selections, the error log, retention and multi-rename undo all stay.
- **One platform, stated in the source rather than in a `cfg`** (owner, 2026-12-05). Where a call
  had a Windows half and a macOS half, the Windows half was deleted and the macOS answer made the
  function - so `platform::file_dialog::AVAILABLE` is `false`, not `cfg!(windows)`, and
  `system_copy::copy` returns `Unsupported` because macOS has no cancellable copy to wrap. The
  faces stay, with the reason in the header, so a macOS implementation (NSOpenPanel, NSColorPanel,
  `fcopyfile`, `NSWorkspace` icons, a Quick Look thumbnail, a drag out) is a fill-in and not a
  rearchitecture.
- **Foreign path shapes are not platform branches.** `rc_vfs::drive_letter`, `network_path`, the
  archive's `UnsafeName` and `rc-rename`'s `NameRules::Windows` judge names that arrive from an
  archive, a Total Commander ini, an FTP listing or a terminal's output. They stay, because a Mac
  still receives such text; what went is code that *runs* on Windows or Linux.
- **Releases are the owner's.** Version bumps happen when the owner asks, via
  `scripts/set-version.sh`, and only `scripts/package-macos.sh` produces a bundle.

## Recommended next steps

1. The owner's open list in `YAPILACAK.md` (do not delete that file): macOS native drag & drop,
   Finder Get Info and Open With, terminal improvements, folder comparison. Known issues 16 lists
   the five features whose Windows implementation was deleted and whose macOS one was never
   written - each is now a single module to fill in.
2. Two shortcuts per command in Settings → Shortcuts (Known issues 13): the engine needs no change,
   the tab's row model and buttons do.
3. Run `ci.yml` once on GitHub and fix what it finds; then decide whether `release.yml`'s looser
   action pins and `.github/actions/free-runner-disk` stay (Known issues 6).
4. Remove the vestigial Settings → Plugins page and its slot (Known issues 4).
5. Decide how far the data model follows the platform (Known issues 5): `WindowsFlags`,
   `LinkKind::{Shortcut, Junction}`, the zone shape, `BackendId::Device`. Each is behaviour-visible
   in a dialog or a saved file, so ask first.
6. Format the tree once (`cargo fmt --all`) as its own commit, so later diffs are honest
   (Known issues 1).
7. Prune the 19 stale `reach.json` rows and decide what holds the app's untested lists
   (Known issues 2, 3).
8. Either delete `app.make_portable`, `commands/portable.rs`, `Db::copy_data_to` and
   `rc-db/src/copy.rs`, or re-home the portable offer (Known issues 7).
9. Clean `fuzz/`: the targets of removed parsers go, and the rest need a runner now that no CI
   job builds them (Known issues 9).
10. Fix the stale manifests and doc citations and write `CHANGELOG.md` / `RELEASE-NOTES.md` for
    this fork, since `release.yml` publishes the latter's section (Known issues 10).
11. Add `scripts/migration-pin.sh`, or drop the name from the test and the crate docs
    (Known issues 12).
12. Optionally remove the dormant `app/viewer/` subsystem - visible behaviour, confirm first.
