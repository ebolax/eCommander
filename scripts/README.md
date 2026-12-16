# scripts/

Build and packaging helpers for the macOS-only eCommander fork.

| Script | What it does |
| --- | --- |
| `package-macos.sh [--profile release\|release-test]` | Builds `ecommander` for `aarch64-apple-darwin` and stages `artifacts/macos/ecommander-<ver>-macos-aarch64/eCommander.app` - the bundle, its icon, Info.plist and the documents - signed ad hoc. It writes a folder, never an archive. |
| `cargo.sh <cargo arguments...>` | Optional wrapper that runs a compiling cargo command under the build lock. Not required for normal development; `cargo run -p ecommander` works directly. |
| `target-diet.sh [--report\|--dry-run\|--all] [--keep N] [--days N] [--incremental] [--target-dir DIR]` | Prunes `target/`: keeps the newest tree of every compilation unit and drops the superseded ones cargo leaves behind, which is how a cache reaches tens of gigabytes. `--all` is `cargo clean`. |

## Libraries (`scripts/lib/`)

| File | What it holds |
| --- | --- |
| `icns.py` | Builds the `.icns` from `crates/rcommander/resources/brand/eCommander-icon.png`. |
| `jobs.sh` | Parallelism defaults used by `package-macos.sh`. |
| `lock.sh` | Build lock helpers used by the packaging script. |
| `package.sh` | Shared package logic: the one version guard, the documents beside the program, the portable-mode refusal. |
| `tool-versions.sh` | Pinned tool versions for CI. |

## Tests (`scripts/tests/`)

| Test | Covers |
| --- | --- |
| `package-macos.sh` | The staged bundle: its layout, Info.plist, icon, VERSION.txt, ad hoc signature and the profile and argument checks. |
| `cargo.sh` | The cargo lock wrapper (optional). |
| `target-diet.sh` | The cache pruner: newest tree per unit, `--keep`, `--days`, the fresh-tree grace, and refusing a directory that is no cargo target. |
| `package.sh` | The version and commit guards, and the portable-mode rule, over a scratch git tree. |
