# scripts/

Build and packaging helpers for the macOS-only eCommander fork.

| Script | What it does |
| --- | --- |
| `package-macos.sh [--profile release\|release-test]` | Builds the ad hoc signed Apple Silicon app, ZIP and DMG under `artifacts/macos/ecommander-<ver>-macos-aarch64/`. |
| `release.sh X.Y.Z` | Builds and publishes a stable GitHub release with notes from CHANGELOG.md, DMG and ZIP, marked Latest. |
| `cargo.sh <cargo arguments...>` | Optional wrapper that runs a compiling cargo command under the build lock. Not required for normal development; `cargo run -p ecommander` works directly. |
| `target-diet.sh [--report\|--dry-run\|--all] [--keep N] [--days N] [--incremental] [--target-dir DIR]` | Prunes `target/`: keeps the newest tree of every compilation unit and drops the superseded ones cargo leaves behind, which is how a cache reaches tens of gigabytes. `--all` is `cargo clean`. |

## Publishing

Commit the release notes in `CHANGELOG.md` under a heading such as `## 1.1.8 - 2026-12-31`.
The script uses the Markdown below that heading up to the next `##` heading.
Missing, empty or duplicate sections stop the release before any version changes.
Run `scripts/release.sh 1.1.8` with the desired version on a clean `main` branch.
Authenticate with `gh auth login` first and make sure you can push to GitHub's `origin`.
The script commits only Cargo.toml and Cargo.lock if the version changes, then runs
the release build. Choose a new version if the existing package came from another commit.

After packaging, the script pushes main (including any local commits) and the matching
`vX.Y.Z` tag atomically, then publishes immediately with `--latest`. A failed build
leaves the version commit in place. If publication fails after the push, retry the
same command on the same commit. Check GitHub for a partial draft if the upload failed.

## Libraries (`scripts/lib/`)

| File | What it holds |
| --- | --- |
| `icns.py` | Builds the `.icns` from `crates/rcommander/resources/brand/eCommander-icon.png`. |
| `jobs.sh` | Parallelism defaults used by `package-macos.sh`. |
| `lock.sh` | Build lock helpers used by the packaging script. |
| `package.sh` | Shared package logic: the one version guard, the documents beside the program, the portable-mode refusal. |

## Tests (`scripts/tests/`)

| Test | Covers |
| --- | --- |
| `release.sh` | Version changes, incomplete builds, local pushes, upload retries and release arguments with a simulated GitHub CLI. |
| `package-macos.sh` | The staged bundle: its layout, Info.plist, icon, VERSION.txt, ad hoc signature and the profile and argument checks. |
| `cargo.sh` | The cargo lock wrapper (optional). |
| `target-diet.sh` | The cache pruner: newest tree per unit, `--keep`, `--days`, the fresh-tree grace, and refusing a directory that is no cargo target. |
| `package.sh` | The version and commit guards, and the portable-mode rule, over a scratch git tree. |
