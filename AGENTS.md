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
- Do not replace Iced, and do not introduce a new GUI or database technology.
- Reuse the existing file-operation infrastructure (`rc-ops`, `rc-vfs`); do not add
  one-off file I/O in the app layer.
- Keep macOS ARM compatibility; it is the only supported target.
- Do not bump the workspace version. The owner manages releases manually.
- Explain your changes and any remaining limitation when you finish.

## Comments and docs

- Comments and doc comments are English only.
- Comments explain **why**, naming the rule or decision they serve (e.g. `RC-100-09`),
  not what the next line of Rust obviously does.
- User-visible text is never a literal in code: add keys to all four catalogues in
  `crates/rcommander/locales/` (`en`, `de`, `es`, `fr`).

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
```

- Run tests only for affected crates; the full suite takes minutes.
- Never run a release build during development; use `cargo check`. For a quick
  optimized package use `cargo build --profile release-test` or
  `scripts/package-macos.sh --profile release-test`.
- Never run `cargo clean` unless the owner asks; keep incremental artifacts.
- Do not package anything during development; only `scripts/package-macos.sh` produces
  a bundle, into `artifacts/macos/ecommander-<version>-macos-aarch64/eCommander.app`
  (it stages a folder and writes no `.zip`).

## Known trap

`cargo fmt --all` currently fails: files behind `cfg(windows)` and
`cfg(all(unix, not(target_os = "macos")))` were deleted while their `mod` declarations
remain, and rustfmt resolves modules regardless of cfg. Format only the files you touched
(`rustfmt <file>`) and treat fixing the declarations as separate work. See
`docs/PROJECT_STATE.md`, Known issues.

## Settings and data

- Settings live in **`ecommander.json`** beside the database, not in SQLite. They are
  hand-editable; a change takes effect only after a restart, by design (no file watcher).
- Do not move restore digests into the JSON file: they stay as rows inside the database
  so a program that can write files beside it cannot forge them.
- The SQLite `settings` table is retained solely for those internal rows.
- Connections, secrets, host keys, history, tabs, workspaces and the rest stay in SQLite
  (`eCommander.db`); do not migrate them to JSON.
