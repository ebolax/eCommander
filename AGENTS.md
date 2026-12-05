# eCommander agent guide

**Target:** macOS Apple Silicon (`aarch64-apple-darwin`) only; Rust 2024, pinned Rust 1.100.0, Iced 0.14, English only. App package and binary: `ecommander`; crate directory: `crates/rcommander`.

Read `docs/PROJECT_STATE.md` for current status and `docs/ARCHITECTURE.md` for component ownership. Source and the current diff take precedence over docs and historical comments.

## Architecture boundaries

- `crates/rcommander` is the Iced app and macOS bridge layer. `rc-engine` owns GUI-independent state, command dispatch and backend coordination. `rc-vfs` / `rc-ops` own file access and operations; `rc-db` / `rc-vault` own persistence and secrets. See `docs/ARCHITECTURE.md` for the source map.

## Working in this repository

- Check `git status` and relevant diffs before editing. Keep searches scoped, preserve unrelated and untracked work, and **never delete `YAPILACAK.md`** (owner's personal backlog, not build input).
- Prefer minimal changes in the owning module. Removing a feature requires the owner's instruction. If retaining disabled code, document why and use a narrow `#[allow(dead_code)]` if needed.
- Keep Iced and the existing storage split. `rc-engine` coordinates behavior; `rc-ops` and `rc-vfs` own file operations. Do not implement one-off file operations in the app.
- Do not add Windows/Linux branches, WSL, X11 or Win32 modules. Preserve foreign path parsing for archives and supported imports.
- Change versions only when requested, using `scripts/set-version.sh`. The owner may already have an uncommitted bump in `Cargo.toml` and `Cargo.lock`. Avoid blanket staging; inspect `git diff --cached Cargo.toml` before committing.

## Coding conventions

- Comments and docs are English and explain why. User-visible app text goes through existing i18n helpers and `crates/rcommander/locales/en.json`; use `.one` / `.other` and the counted-text helpers as appropriate. There is no language selector.
- Rust files and scripts under `scripts/` must stay within 500 lines. Split modules while preserving existing public paths where appropriate. One adjacent `<module>_tests.rs` per module, attached with `#[cfg(test)] #[path = "<module>_tests.rs"] mod tests;`.
- Use recovery helpers (`lock_or_recover`, `read_or_recover`, `write_or_recover`, `log_panic`); never silently swallow poisoned locks or joined panics.
- Commands need matching metadata, a variant in the group's `commands!` list, and a dispatch arm. `rc-engine/src/registry.rs::command_groups!` is the single group list. Window-only `Slot::Dialog` menu names need not be registry IDs.
- Toolbar defaults are `rc-db/src/button_bars.rs::DEFAULT_BUTTON_BAR_ROWS`, shared with the engine. Preserve historical seeds and refresh only exact untouched defaults; never overwrite customized bars or edit migration 0033. Menu order is `app/palette/menu_bar/spec.rs::MENUS`; toolbar glyphs are in `app/button_bar/glyphs.rs`.
- UI prompts belong in the app. Group-selection toolbar clicks (including overflow/sub-bars) go through `app/button_bar/activate.rs` and `App::run_bound`, like the Mark menu. Dispatching mask-less selection commands directly to the engine applies `*.*` immediately. Programs and internal command sequences retain the engine execution path.
- Add settings to the owning module in `rc-engine/src/settings/schema/` on an existing `SettingPage`. Check the app's page/tab mapping, catalogue and live-apply path; schema registration alone is not enough.
- Dialog checkboxes, togglers, pick lists, radios, sliders and custom buttons are focus-ring stops. Text fields need visible labels. Use the existing layout/focus helpers.
- Workspace `unsafe_code` is denied. Native interop requires narrowly scoped allowances with reasons and safety comments; do not relax the workspace rule.

## Platform constraints

- Cmd is `Chord.meta`, not `Chord.ctrl`. Standard bindings are in `crates/rc-engine/keymap/default.json`. Preserve the macOS Option+letter exception in `Keymap::locked` so Option can type characters.
- Run AppKit window/menu/drag work through Iced `window::run` on the event-loop thread. Retain native callback targets for their lifetimes. Do not replace winit's delegate or view methods.
- Native list icons belong in `platform/file_icons.rs`, called by `app/icons/` on its loader thread. Keep AppKit objects on that thread and return owned RGBA pixels only. Local icon requests use actual paths; archive/remote requests use types, never local path lookups. Preserve bounded visible-row loading and Generic/Off modes.
- File clipboard and Service pasteboard access belongs in `platform/clipboard_files.rs`; services must not overwrite the general clipboard. Drag-session pasteboard compatibility stays in `platform/drag_out/native.rs`. Cut tracking is process-local. Same-folder paste duplicates (`name (2).ext`); same-folder drop does nothing (`app/drag/dropped.rs::Origin`). macOS can log `sandbox_extension_consume failed` on a file clipboard read even when it succeeds.
- Keep Iced defaults disabled, `web-colors` off, and existing renderer/runtime features in place. Cargo feature unification can re-enable `web-colors`; keep the regression test.

## Persistence and migrations

- `ecommander.json` is settings only; manual edits require restart, while supported UI changes apply live. No watcher. Only `rc-db` owns the per-table JSON stores (`Db::json_store()` / `JsonStore`). Do not add another store or app/engine cache; table validation stays in the table module.
- Relational, secret-bearing and bulk-written data stays in SQLite. Do not change the agreed split without approval. See `docs/ARCHITECTURE.md` for the file-backed tables.
- `migrate::cross_over` copies legacy rows into JSON before dropping old SQLite tables. Never move those drops into SQL migrations: they would run before adoption. This upgrade is irreversible for older builds; seed adoption tests with `Db::open_an_older_folder`.
- Never edit an applied migration, even comments. Pin new migrations in `crates/rc-db/migrations.sha384` using `shasum -a 384`. Maintain `RETAINED_TABLES`, `DURABLE_TABLES` and their tests, including file-backed tables. Add new secret columns to `SECRET_COLUMNS` and keep encrypted/base64 ciphertext storage.
- Do not recreate backup/restore or settings export/import. `Db::copy_data_to` remains for internal portable copying; portable mode is refused on macOS and has no UI entry point.

## Build and validation

```sh
scripts/cargo.sh check -p ecommander
scripts/cargo.sh check --workspace --all-targets
scripts/cargo.sh test -p <affected-crate>
scripts/cargo.sh test -p ecommander --test repo_lints
scripts/cargo.sh run --bin ecommander
scripts/set-version.sh --check
scripts/target-diet.sh --report
```

- Use `scripts/cargo.sh` for compiling Cargo commands; it applies the repository's build-lock and job settings. Add `--offline` when dependencies are already cached.
- Format edited files only: `rustfmt --edition 2024 --config skip_children=true <files>`; review the diff for inherited formatting drift. Avoid `cargo fmt --all`.
- `app/harness.rs` exercises `App::apply` without a window; headless tests cover layout and state. `repo_lints` covers catalogue/text, focus, labels, file length and recovery rules, not all registry reachability or dynamic keys. Report checks and limitations; automated checks do not establish live AppKit behavior.
- The live icon test is ignored by default: this command environment returned identical IconServices placeholders in Rust and an independent Swift probe. The deterministic raster test checks color, alpha and orientation, not Finder icon fidelity. On an unrestricted Mac, opt in with `cargo test -p ecommander appkit_icons_load_on_a_worker_as_retina_rgba -- --ignored`; also verify the running app.
- No release builds or packaging unless requested. For requested fast optimized builds use `cargo build --profile release-test`; for bundles use `scripts/package-macos.sh --profile release-test`. Never run `cargo clean` unless requested; prefer `scripts/target-diet.sh --report` / `--dry-run` before targeted pruning. The dev profile disables incremental compilation.
