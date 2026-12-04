#!/usr/bin/env bash
#
# scripts/lib/package.sh without a build (RC-080-41): a scratch repository at a known commit, and
# the guards every package run makes before it builds. A package of the same version from another
# commit, from a dirty tree, with no readable VERSION.txt, from a failing
# scripts/set-version.sh --check or with an empty version stops the run; RC_REPACK=1 replaces it.
# A stage that carries the portable mode's marker, or a data folder beside the program, is never
# packaged (RC-100-95).
#
# The scripts for Windows and Linux this once drove (package-windows.sh, package-linux.sh) are
# gone with those platforms; what they called is tested here directly, and scripts/package-macos.sh
# has its own test (scripts/tests/package-macos.sh).
#
# Pure bash and python3, a second.
#
#   scripts/tests/package.sh
# shellcheck disable=SC2016  # the conditions are single-quoted on purpose: expect_true evaluates them
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
SCRATCH="$(mktemp -d)"
trap 'rm -rf "$SCRATCH"' EXIT
TREE="$SCRATCH/repo"

# shellcheck source=lib/expect.sh
source "$ROOT/scripts/tests/lib/expect.sh"

mkdir -p "$TREE/scripts/lib"
cp "$ROOT/scripts/lib/package.sh" "$ROOT/scripts/lib/workspace-version.sh" "$TREE/scripts/lib/"
printf '%s\n' '#!/usr/bin/env bash' '[[ "${RC_FAKE_VERSION_CHECK:-ok}" == ok ]]' \
    > "$TREE/scripts/set-version.sh"
printf '%s\n' '[workspace]' '' '[workspace.package]' 'version = "1.2.3"' > "$TREE/Cargo.toml"
printf '%s\n' '/artifacts/' > "$TREE/.gitignore"
chmod +x "$TREE/scripts/set-version.sh"
git -C "$TREE" init -q
git -C "$TREE" add -A
git -C "$TREE" -c user.name=test -c user.email=test@example.invalid commit -qm tree
HEAD_COMMIT="$(git -C "$TREE" rev-parse --short=8 HEAD)"
ZIP="$TREE/artifacts/macos/ecommander-1.2.3-macos-aarch64.zip"

# Runs one of the library's functions, with the scratch tree as the working directory.
library() {
    run_status bash -c 'cd "$1" && source scripts/lib/package.sh && shift; "$@"' _ "$TREE" "$@"
}

# A zip package whose VERSION.txt names commit $1.
zip_built_from() {
    mkdir -p "$(dirname "$ZIP")"
    python3 -I - "$ZIP" "$1" << 'PY'
import sys
import zipfile

with zipfile.ZipFile(sys.argv[1], "w") as package:
    package.writestr("ecommander-1.2.3-macos-aarch64/VERSION.txt",
                     f"eCommander 1.2.3\ncommit {sys.argv[2]}\nbuilt now\n")
PY
}

guard() {
    library rc_package_guard "$ZIP" "ecommander-1.2.3-macos-aarch64/VERSION.txt" "$1"
}

library rc_package_guard "$TREE/missing.zip" "x/VERSION.txt" "$HEAD_COMMIT"
expect_status "no package yet: the build may start" 0

zip_built_from deadbeef
guard "$HEAD_COMMIT"
expect_status "the same version from another commit stops the run" 1
expect_output "and names both commits" "built from commit deadbeef; this build is $HEAD_COMMIT"

RC_REPACK=1 library rc_package_guard "$ZIP" "ecommander-1.2.3-macos-aarch64/VERSION.txt" \
    "$HEAD_COMMIT"
expect_status "RC_REPACK=1 replaces it" 0

zip_built_from "$HEAD_COMMIT"
guard "$HEAD_COMMIT"
expect_status "the same commit builds again" 0

touch "$TREE/untracked.txt"
dirty="$(git -C "$TREE" status --porcelain | wc -l | tr -d ' ')"
expect "an untracked file makes the tree dirty" "1" "$dirty"
guard "$HEAD_COMMIT-dirty"
expect_status "a package of a clean commit is not taken for a dirty build" 1

rm -f "$TREE/untracked.txt"
zip_built_from "$HEAD_COMMIT-dirty"
guard "$HEAD_COMMIT"
expect_status "a package from a dirty tree is never taken for this build" 1

printf 'not a zip\n' > "$ZIP"
guard "$HEAD_COMMIT"
expect_status "a package without a readable VERSION.txt stops the run" 1
expect_output "and says so" "built from commit (not readable)"
rm -f "$ZIP"

# The staged bundle's plain VERSION.txt (package-macos.sh writes a folder, never an archive).
TEXT="$TREE/stage/eCommander.app/Contents/Resources/VERSION.txt"
mkdir -p "$(dirname "$TEXT")"
printf '%s\n' "eCommander 1.2.3" "commit deadbeef" "built now" > "$TEXT"
library rc_package_guard_text "$TEXT" "$HEAD_COMMIT"
expect_status "a bundle from another commit stops the run" 1
expect_output "and names both commits" "built from commit deadbeef; this build is $HEAD_COMMIT"
printf '%s\n' "eCommander 1.2.3" "commit $HEAD_COMMIT" "built now" > "$TEXT"
library rc_package_guard_text "$TEXT" "$HEAD_COMMIT"
expect_status "the same commit's bundle is replaced" 0

# The version the package is named by.
library rc_package_version "$TREE"
expect_status "the workspace version reads" 0
expect_output "and is the one Cargo.toml holds" "1.2.3"
cp "$TREE/Cargo.toml" "$SCRATCH/Cargo.toml"
printf '%s\n' '[workspace]' > "$TREE/Cargo.toml"
library rc_package_version "$TREE"
expect_status "an empty version stops the run" 1
expect_output "and is named" "no [workspace.package] version"
cp "$SCRATCH/Cargo.toml" "$TREE/Cargo.toml"

# The portable mode (RC-100-95): a stage with the marker, or with data beside the program, is
# never packaged.
STAGES="$SCRATCH/stages"
zip_stage() {
    rm -f "$STAGES/stage.zip"
    run_status bash -c 'source "$1/scripts/lib/package.sh" && rc_package_zip "$2" stage "$3"' \
        _ "$ROOT" "$STAGES" "$STAGES/stage.zip"
}
mkdir -p "$STAGES/stage"
printf 'program\n' > "$STAGES/stage/ecommander"
chmod +x "$STAGES/stage/ecommander"
zip_stage
expect_status "a stage without marker or data beside the program is zipped" 0
expect_true "the zip is written" '[[ -f "$STAGES/stage.zip" ]]'

: > "$STAGES/stage/ecommander.portable"
zip_stage
expect_status "the portable marker stops the zip" 1
expect_output "and is named" "stage/ecommander.portable"
expect_true "no zip is written" '[[ ! -e "$STAGES/stage.zip" ]]'
rm -f "$STAGES/stage/ecommander.portable"

mkdir -p "$STAGES/stage/data"
run_status bash -c 'source "$1/scripts/lib/package.sh" && rc_package_unportable "$2"' \
    _ "$ROOT" "$STAGES/stage"
expect_status "data beside the program is refused" 1
rm -rf "$STAGES/stage/data"
run_status bash -c 'source "$1/scripts/lib/package.sh" && rc_package_unportable "$2"' \
    _ "$ROOT" "$STAGES/stage"
expect_status "without it the stage is packable" 0

finish_tests package
