# eCommander agent guide

eCommander is an English-only Rust 2024 / Iced 0.14 file manager for **macOS Apple Silicon
(`aarch64-apple-darwin`) only**. `rust-toolchain.toml` pins Rust 1.100.0. The app package and
binary are `ecommander`; its directory remains `crates/rcommander`.

Read `docs/PROJECT_STATE.md` for current work and limitations, and `docs/ARCHITECTURE.md` for
module ownership. Source and the current git diff take precedence over prose.

## Development rules

- Inspect the relevant modules before editing. Keep searches scoped and output small.
- Preserve architecture and existing behavior; prefer a minimal change over a refactor.
  Feature removal requires the owner's instruction. Retained disabled code needs a reason and
  an appropriate `#[allow(dead_code)]` annotation.
- Keep Iced and the existing storage technologies. File operations use `rc-ops` / `rc-vfs`;
  do not implement one-off file operations in the app layer.
- Do not add Windows/Linux platform branches, WSL, X11 or Win32 modules. Foreign path formats
  in archives or Total Commander imports remain valid input; preserve their parsing.
- Inspect `git status` and existing diffs. Preserve unrelated edits and untracked work.
  **Never delete `YAPILACAK.md`**: it is the owner's personal backlog, not build input.
- Only bump versions when requested, using `scripts/set-version.sh`. The owner may already have
  an uncommitted bump in `Cargo.toml` / `Cargo.lock`. Avoid blanket staging; review
  `git diff --cached Cargo.toml` before any commit.
- Explain the change, checks performed and remaining limitations. Passing compilation/tests
  does not establish that a native GUI integration works interactively.

## Coding conventions

- Comments and doc comments are English, explaining why a rule or decision matters.
- App-owned visible text belongs in `crates/rcommander/locales/en.json`, through the existing
  i18n helpers. There is one catalogue and no language selector. Use `.one` / `.other` pairs
  for counts and the existing counted-text helpers for multiple counts.
- Rust files and scripts under `scripts/` must stay within the repository's 500-line limit. Split into
  submodules and preserve existing public paths when needed.
- One adjacent `<module>_tests.rs` per module, attached with
  `#[cfg(test)] #[path = "<module>_tests.rs"] mod tests;`.
- Use each crate's recovery helpers for poisoned locks and joined panics (`lock_or_recover`,
  `read_or_recover`, `write_or_recover`, `log_panic`); never silently swallow them.
- Every new setting belongs in `rc-engine/src/settings/schema/<area>.rs` on an existing
  `SettingPage`. Keep the dialog page/tab mapping and catalogue keys consistent; registration
  alone does not guarantee the setting appears in the intended tab.
- A command needs matching registry metadata, a variant in its group's `commands!` list, and
  a dispatch arm. `rc-engine/src/registry.rs::command_groups!` is the single group list.
  Window-only `Slot::Dialog` menu names need not be registry ids.
- Dialog checkboxes, togglers, pick lists, radios, sliders and custom buttons must be focus-ring
  stops. Text fields need visible labels. Follow the existing focus/layout helpers.
- Workspace `unsafe_code` is denied. Native interop uses narrowly scoped allowances with reasons
  and safety comments; do not relax the workspace rule.

## macOS constraints

- `Chord.ctrl` and `Chord.meta` are distinct: Cmd is Meta. Do not restore `macos_cmd_as_ctrl`.
  Standard bindings live in `crates/rc-engine/keymap/default.json` (`Meta+`, `Ctrl+`, etc.).
  Preserve `Keymap::locked`'s macOS Option+letter exception: Option types characters.
- AppKit windows, menus and drag sessions run through Iced `window::run` on the event-loop
  thread. Keep main-thread-only objects there and retain callback targets for their lifetimes.
  Do not replace winit's window delegate/view methods to add a native integration.
- General file clipboard access stays in `platform/clipboard_files.rs` (`arboard`, plain paths).
  Service pasteboards are handled there too and must not replace the general clipboard.
  The drag session's separate pasteboard compatibility code stays in `platform/drag_out/native.rs`.
- Same-folder file paste duplicates (`name (2).ext`); a same-folder drop does nothing.
  `app/drag/dropped.rs::Origin` distinguishes them. Cut tracking is process-local.
- Iced defaults are explicitly disabled to keep `web-colors` off and gamma-correct GPU text
  compositing on. Preserve the existing renderer/runtime features and the regression test;
  another dependency can re-enable a Cargo feature through feature unification.
- `libsandbox` may print `sandbox_extension_consume failed` when reading file clipboard URLs
  in the unsandboxed app. The known read succeeds; do not treat that system line as our failure.

## Settings, state and migrations

- `ecommander.json` contains settings only. Manual edits take effect after restart; there is
  no watcher. Settings changed through the app follow its existing live-apply paths.
- The agreed person-edited/runtime tables live in separate JSON files beside `ecommander.db`
  (names listed in `docs/ARCHITECTURE.md`). **Only `rc-db` owns these files**, through
  `Db::json_store()` / `JsonStore`; no second store, watcher or app/engine-side cache.
- Relational, secret-bearing and bulk-written data stays in SQLite. Do not migrate another
  settled table to JSON without the owner's approval. Use the same split for new tables.
- Keep table-specific APIs and validation in their `rc-db` modules. `JsonStore` handles shape,
  uniqueness and atomic private writes, not every table's business constraints.
- Legacy adoption copies rows to JSON before dropping the moved SQLite tables in
  `migrate::cross_over`. **Do not turn the drop into a SQL migration**: migrations run before
  adoption and would destroy upgrade data. Opening an old folder this way is irreversible
  for older builds. Adoption tests use `Db::open_an_older_folder` to seed legacy tables.
- Never edit an applied migration, even comments. Add new files and their SHA-384 pins to
  `crates/rc-db/migrations.sha384`. `scripts/migration-pin.sh` is absent; use `shasum -a 384`.
- Maintain `RETAINED_TABLES`, `DURABLE_TABLES` and their tests, including file-backed tables.
  Add secret columns to `SECRET_COLUMNS`; retain encrypted/base64 ciphertext storage.
- Backup/restore and settings export/import were removed by decision. Do not recreate them.
  `Db::copy_data_to` remains for internal portable-data copying; portable mode is refused on
  macOS and has no current UI entry point.

## Build and validation

```sh
cargo check -p ecommander                    # routine development check
cargo check --workspace --all-targets        # compile workspace, tests and lint targets
cargo test -p <affected-crate>               # test only affected crates
cargo test -p ecommander --test repo_lints    # repository rules
cargo run --bin ecommander                   # interactive development run
scripts/set-version.sh --check               # version consistency
scripts/target-diet.sh --report               # inspect build-cache duplication
```

- Do not run release builds during development, or package unless requested. For requested
  fast optimized builds use `cargo build --profile release-test`. Requested bundles use
  `scripts/package-macos.sh --profile release-test`, which stages
  `artifacts/macos/ecommander-<version>-macos-aarch64/eCommander.app` without a zip.
- Never run `cargo clean` unless requested. Prefer `scripts/target-diet.sh --report` / `--dry-run`
  before a targeted prune. Dev builds set `incremental = false`.
- Avoid `cargo fmt --all`: inherited formatting drift creates unrelated changes. Format only
  edited files with `rustfmt --edition 2024 --config skip_children=true <files>` and inspect the
  diff. Without `skip_children`, rustfmt also traverses child modules. Never revert pre-existing
  edits while cleaning up formatting.
- `app/harness.rs` drives `App::apply` without a window; use it for app behavior tests. Existing
  headless-renderer tests cover layout. Native interaction still needs a live macOS check.
- `repo_lints` covers catalogue/text rules, focus, labels, file length and recovery patterns.
  It is not exhaustive registry, command-reachability or dynamic catalogue-key coverage.
