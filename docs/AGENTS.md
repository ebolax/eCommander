# eCommander agent guide

**Target:** macOS Apple Silicon (`aarch64-apple-darwin`) only. Rust 2024, pinned Rust 1.100.0, Iced 0.14, English only. App package/binary: `ecommander`; crate: `crates/rcommander`.

Read `docs/PROJECT_STATE.md` for the handoff and `docs/ARCHITECTURE.md` for ownership and entry points. Current source and diff take precedence over documentation and historical source comments.

## Ownership and scope

- The Iced app and macOS bridges live in `crates/rcommander`. `rc-engine` owns GUI-independent state, dispatch and backend coordination. `rc-vfs` / `rc-ops` own file access and operations; `rc-db` / `rc-vault` own persistence and secrets. Keep these boundaries and Iced.
- Check `git status` and relevant diffs before editing. Scope searches to the task; preserve unrelated/untracked work. **Never delete `YAPILACAK.md`**, the owner's personal backlog; its reports are not confirmed bugs.
- Removed features must stay removed unless requested: Edit Comment, Test Archives, selection save/load to/from files, selection loading from clipboard, Commands > Load list file and View > Programs. File comment reading, display, columns and sorting are also removed. Archive extraction checks and in-memory Save/Restore Selection remain.
- Prefer minimal changes in the owning module. Remove features only at the owner's request. Explain retained disabled code and use narrow `#[allow(dead_code)]` where necessary.
- Do not add Windows/Linux, WSL, X11 or Win32 implementations. Preserve foreign-path parsing used by archives and supported imports.
- Change versions only when requested, with `scripts/set-version.sh`. Preserve existing manifest/lockfile edits. Avoid blanket staging; inspect `git diff --cached Cargo.toml` before committing.

## Code and UI conventions

- Comments/docs are English and explain why. App text uses existing i18n helpers and `crates/rcommander/locales/en.json`; use `.one` / `.other` with counted-text helpers. There is no language selector.
- Rust files and scripts under `scripts/` must stay within 500 lines. Split modules while preserving public paths. Use one adjacent `<module>_tests.rs` per module, attached with `#[cfg(test)] #[path = "<module>_tests.rs"] mod tests;`.
- Use recovery helpers (`lock_or_recover`, `read_or_recover`, `write_or_recover`, `log_panic`); never silently swallow poisoned locks or joined panics.
- New commands need group metadata, a variant in that group's `commands!`, and a dispatch arm. `rc-engine/src/registry.rs::command_groups!` is the single group list. Update samples, aliases, catalogue and palette reachability where applicable. Window-only menu `Slot::Dialog` names need not be registry IDs.
- TC aliases in `rc-engine/src/user_commands/tc_names.rs::TC_NAMES` must remain sorted for binary search. Alias registration alone does not make a command runnable: check engine `user_commands/run.rs`, app `internal_command.rs`, toolbar routing and shortcut assignment. No-default-key actions need explicit support in `keymap/internal_keys.rs`; preserve standard bindings' parameters/context.
- UI prompts belong in the app. Use `App::run_bound` for UI-owned selection/archive dialogs. Check all entry points: menu, `button_bar/activate.rs` (direct/overflow/sub-bars), `internal_command.rs`, `user_commands/update.rs` and context menus. Direct engine selection without a mask applies `*.*`; direct archive operations can enqueue without prompting.
- Internal archive rows reach the app through `EngineEvent::WindowRow`. Keep this handoff for `archive.pack`, `archive.extract` and their `_here` variants; programs and multi-row commands still use engine execution. Internal command `params` are not supported: the field belongs to Program actions.
- Archive dialogs must preserve `target_panel` through submission. Normal Pack/Unpack default to the opposite panel; Here actions default to the active panel. A path string alone does not identify its backend.
- Toolbar defaults come only from `rc-db/src/button_bars.rs::DEFAULT_BUTTON_BAR_ROWS`, shared with the engine. Preserve historical seeds and refresh only exact untouched defaults. Never overwrite customized bars or edit migration 0033. Menu order: `app/palette/menu_bar/spec.rs::MENUS`; glyphs: `app/button_bar/glyphs.rs`.
- Shortcuts is its own `Page::Shortcuts`, not a Keyboard tab. User Command, Start menu and Workspace Add Key actions open that page with their target selected. Internal-key entry uses the existing recorder/conflict flow and `keys.overrides`; do not accept arbitrary registry IDs. Every listed shortcut, including window actions, Tab and Escape, is editable; retain conflict confirmation and persisted overrides.
- Add settings in the owning `rc-engine/src/settings/schema/` module on an existing `SettingPage`; check app page/tab mapping, catalogue and live apply. Schema registration alone is insufficient.
- `selection.include_folders` defaults on; preserve explicit stored choices. Escape defaults to `panel.deselect_all` through the normal editable keymap; do not add a separate preference or fallback. Dialog/prompt, cancellation and command-line/search handling take priority; captured keys and terminals must not deselect files.
- Transient status messages go through `App::show_info`, not direct `info` assignment. The five-second deadline restarts even for identical text; stale expiry messages cannot clear replacements. Startup `notice` and right-side status indicators are separate.
- Inline Rename in place selects full text initially; repeated actions cycle full name, stem, extension using the current draft and last dot. Dotless drafts always select all. Preserve menu, assigned-key and captured-key routing, cancellation and existing multi-selection rename dialogs.
- Dialog checkboxes, togglers, pick lists, radios, sliders and custom buttons are focus-ring stops. Text fields need visible labels. Use existing layout/focus helpers.
- Workspace `unsafe_code` stays denied. Native interop requires narrow allowances, reasons and safety comments.

## macOS constraints

- Cmd is `Chord.meta`, not `Chord.ctrl`. Standard keys: `crates/rc-engine/keymap/default.json`. Preserve Option+letter character input in captured text fields. Dialog navigation/cancellation remains contextual when global shortcuts are reassigned.
- AppKit window/menu/drag/Quick Look work runs through Iced `window::run` on the event-loop thread. Retain native callback targets for their lifetimes; never replace winit's delegate or view methods.
- Quick Look uses `platform/shell_menu/quick_look.rs`. Let AppKit negotiate preview control; set/clear the unretained data source in begin/end callbacks. Retain the responder and URLs beyond menu tracking, and preserve/restore the previous responder chain. Do not equate callback-registration tests with a working native preview.
- Native list icons belong in `platform/file_icons.rs`, called on the `app/icons/` loader thread. Keep AppKit objects there; return owned RGBA only. Local requests use real paths; archive/remote requests use types. Preserve bounded visible-row loading, cache bounds and Generic/Off modes.
- File clipboard and Service pasteboards belong in `platform/clipboard_files.rs`; Services must not replace the general clipboard. Drag compatibility payloads stay in `platform/drag_out/native.rs`. Cut tracking is process-local. Same-folder copy-paste duplicates (`name (2).ext`); same-folder drop does nothing (`app/drag/dropped.rs::Origin`). A successful clipboard read can still log `sandbox_extension_consume failed`.
- Keep Iced defaults disabled, `web-colors` off and current renderer/runtime features. Cargo feature unification can re-enable `web-colors`; preserve its regression test.

## Persistence

- Save/Restore Selection uses one in-memory `State::remembered_selection` in `rc-engine/src/lib.rs`, shared by both panels and all tabs. Store entry names only, with no backend/path identity. Restore matches exact current entry names; automatic operation snapshots update the same record. Do not reintroduce per-panel selection memory.
- `ecommander.json` contains settings only. Manual edits require restart; supported UI edits apply live. No watcher. Only `rc-db` owns/caches per-table JSON (`Db::json_store()` / `JsonStore`); table modules own validation. Do not add parallel stores/caches in app or engine.
- Relational, secret-bearing and bulk-written data stays in SQLite. Do not change the agreed split without approval; see the architecture document.
- `migrate::cross_over` adopts legacy rows into JSON before dropping their SQLite tables, after SQL migrations. Never move these drops into SQL migrations. Older builds cannot use an adopted folder; adoption tests use `Db::open_an_older_folder`.
- Never edit applied migrations, even comments. Pin new ones in `crates/rc-db/migrations.sha384` with `shasum -a 384`. Maintain `RETAINED_TABLES`, `DURABLE_TABLES` and their tests, including file-backed tables. Add secret columns to `SECRET_COLUMNS`; retain encrypted/base64 ciphertext storage.
- Do not recreate backup/restore or settings export/import. `Db::copy_data_to` is internal copying; macOS refuses portable mode and exposes no UI entry point.

## Build and validation

```sh
scripts/cargo.sh check -p ecommander --offline
scripts/cargo.sh check --workspace --all-targets --offline
scripts/cargo.sh test -p <affected-crate> --offline
scripts/cargo.sh test -p ecommander --offline --test repo_lints
scripts/cargo.sh run --bin ecommander --offline
scripts/set-version.sh --check
scripts/target-diet.sh --report
```

- Use `scripts/cargo.sh` for compiling Cargo commands; it applies build-lock/job settings. Use `--offline` when dependencies are cached; omit it when fetching is necessary. Serialization requires `flock`; do not assume concurrent builds are safe when the wrapper warns it is unavailable.
- Format edited files only: `rustfmt --edition 2024 --config skip_children=true <files>`. Review inherited formatting drift; do not run `cargo fmt --all`.
- `app/harness.rs` drives `App::apply` without a window. Tests cover state/layout and archive round trips; repo lints cover catalogue, labels, focus, file length and recovery, not exhaustive registry/dynamic-key reachability. Report scope and native limitations.
- The English-source lint flags some non-ASCII test literals too. Use Rust Unicode escapes when testing those names; preserve the actual Unicode test values.
- The live IconServices test is ignored because this command environment returned identical placeholders, also in an independent Swift probe. Raster tests cover color/alpha/orientation, not Finder fidelity. On an unrestricted Mac: `scripts/cargo.sh test -p ecommander --offline appkit_icons_load_on_a_worker_as_retina_rgba -- --ignored`, then verify the app.
- Restricted command environments can refuse native trash operations and local test-server socket binds. Report these as validation limits with the actual failures; do not change production behavior or weaken tests to hide them.
- No release builds/packaging unless requested. Requested fast optimized builds: `scripts/cargo.sh build --profile release-test`; bundles: `scripts/package-macos.sh --profile release-test`. Never `cargo clean` without a request; prefer `scripts/target-diet.sh --report` / `--dry-run`. Dev incremental compilation is disabled.
