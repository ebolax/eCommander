# Project State

Snapshot: 2026-12-03. Workspace version 0.0.3. Git history starts at `deb3092`
(the repository was created mid-refactor; earlier fork changes are in that first
commit, not in individual commits).

Verified current state:

```
cargo check --workspace --all-targets   → 0 errors, 0 code warnings
cargo test --workspace                  → 1852 passed, 0 failed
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
| **Settings to JSON** (commit `535ead9` and before) | Settings moved from the SQLite `settings` table to `ecommander.json` beside the database; backup/export/import produce and read JSON; the export extension is `.json`. |
| **UI trims** | Toolbar Quick View button removed from the default button bar, the glyph table and migration 0033's stored bar. The inactive panel's cursor outline removed (`theme::row`). |

### Added

- `crates/rc-text` — BOM/UTF-8/UTF-16/Windows-1252 streaming decoder (`detect`, `Decoder`).
- `crates/rc-db/src/settings.rs` — the JSON settings store, atomic private writes,
  one-time migration, `settings_backup_for`, and the internal `settings` rows API.
- `crates/rc-db/migrations/0034_drop_plugins_and_updates.sql` — drops the 7 tables of the
  removed subsystems (33 → 26 created tables; 27 exist in a live database).
- `crates/rcommander/src/app/zoom_strip.rs` — double-click on the window's top band zooms
  or restores it, asking the window its own state (`window::is_maximized` → `window::maximize`).
  Only installed when `theme::mac_look()`; it takes the height the view used to pad, so
  nothing shifts.
- `rc-engine` `EngineError::PortableRefused`, `Engine::get_json_prefix`, `DataLocation`-adjacent
  `settings_path_for`, and `Db` settings accessors that no longer touch SQL.

### Completed this session, verified

- Inactive-panel cursor frame gone; toolbar Quick View gone; Settings→Updates gone.
- Icon font families fixed: `theme::icon::FAMILY` / `theme::symbols::FAMILY` must stay
  `rCommander Icons` / `rCommander Symbols` because the embedded `.ttf` name tables were
  never renamed. Renaming them broke every toolbar glyph. **Do not rename these two
  constants** without regenerating the fonts.
- 62 build warnings → 0 code warnings.
- rc-remote flaky test fixed (`5fa4ad7`).
- ~180 dead locale keys removed from all four catalogues.
- Two repo lints retired with what they guarded: `strict_params` (MCP tool schemas),
  `plugin_catalogues` (bundled plugins).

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
   connection row and that setting are no longer in one transaction.

## Architectural decisions taken

- **Disable rather than delete** was used for the Lister/Quick View: `viewer_intercept`
  short-circuits and `app/viewer/` (~7000 lines) remains dormant. Dead items carry
  `#[allow(dead_code)]` with a reason comment instead of being deleted, so re-enabling
  pane-internal viewing is still possible. Only the four files that had *no* live
  caller at all were deleted (`viewer/{cert,cert_words,credentials,exif}.rs`).
- **`Db`'s settings API was kept unchanged** (`get`/`set`/`delete`/`get_json_many`) and
  only its implementation moved to the file, so no engine or app call site changed.
- **Restore digests stay inside the database** even though settings moved out, to keep
  the invariant that a program able to write files beside the database cannot forge a
  staged restore.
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
