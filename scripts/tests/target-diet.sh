#!/usr/bin/env bash
#
# scripts/target-diet.sh on a cache that is made up rather than built: the newest tree of a unit
# stays and every older tree of that same unit goes, a tree of another unit is never its duplicate,
# --keep leaves two, --dry-run deletes nothing, --days also takes what is old enough to be
# forgotten, --incremental clears the incremental trees whole, a tree written moments ago is left
# for a build that may be using it, and a directory that is no cargo target is refused.
#
# Pure bash with BSD `date -v` and `touch -t` (macOS, the only target of this fork); a second.
#
#   scripts/tests/target-diet.sh
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
DIET="$ROOT/scripts/target-diet.sh"
SCRATCH="$(mktemp -d)"
trap 'rm -rf "$SCRATCH"' EXIT

# shellcheck source=lib/expect.sh
source "$ROOT/scripts/tests/lib/expect.sh"

TARGET="$SCRATCH/target"
CACHE="$TARGET/debug"
NOW="$(date +%Y%m%d%H%M)"
NEAR="$(date -v-2d +%Y%m%d%H%M)"
OLD="$(date -v-40d +%Y%m%d%H%M)"
MINUTES="$(date -v-3M +%Y%m%d%H%M)"

# One unit tree, as cargo leaves it: the fingerprint names the unit, `out` holds the bulk.
mkunit() { # $1 package, $2 unit hash, $3 fingerprint, $4 stamp
    local dir="$CACHE/build/$1/$2"
    mkdir -p "$dir/fingerprint" "$dir/out"
    printf '{}\n' > "$dir/fingerprint/$3.json"
    head -c 4096 /dev/zero > "$dir/out/lib$1-$2.rlib"
    touch -t "$4" "$dir/fingerprint/$3.json" "$dir/out/lib$1-$2.rlib"
    touch -t "$4" "$dir"
}

# One loose artifact named `<what>-<hash>[.ext]`, in `deps`, `incremental` or `examples`.
mkfile() { # $1 directory, $2 name, $3 stamp
    mkdir -p "$1"
    head -c 4096 /dev/zero > "$1/$2"
    touch -t "$3" "$1/$2"
}

build_cache() {
    rm -rf "$TARGET"
    mkdir -p "$CACHE"
    printf 'Signature: 8a477f597d1594f4c9b1e0d5b2a9c3e7\n' > "$TARGET/CACHEDIR.TAG"
    mkunit rc-engine aaa1111111 lib-rc_engine "$OLD"
    mkunit rc-engine bbb2222222 lib-rc_engine "$NEAR"
    mkunit rc-engine ccc3333333 lib-rc_engine "$NOW"
    mkunit rc-engine ddd4444444 example-perf "$OLD"
    mkunit rc-db eee5555555 lib-rc-db "$OLD"
    mkunit rc-db fff6666666 lib-rc-db "$NOW"
    mkfile "$CACHE/incremental" rc_engine-ggg7777777 "$OLD"
    mkfile "$CACHE/incremental" rc_engine-hhh8888888 "$NOW"
    mkfile "$CACHE/deps" librc_engine-jjj9999999.rlib "$OLD"
    mkfile "$CACHE/deps" librc_engine-kkk1111111.rlib "$NOW"
    mkfile "$CACHE/examples" perf-lll2222222 "$OLD"
    mkfile "$CACHE/examples" perf-mmm3333333 "$NOW"
    mkfile "$CACHE" ecommander "$NOW"
}

# The six superseded trees of the fixture, and nothing else.
six_victims() {
    [[ ! -e "$CACHE/build/rc-engine/aaa1111111" ]] || return 1
    [[ ! -e "$CACHE/build/rc-engine/bbb2222222" ]] || return 1
    [[ ! -e "$CACHE/build/rc-db/eee5555555" ]] || return 1
    [[ ! -e "$CACHE/incremental/rc_engine-ggg7777777" ]] || return 1
    [[ ! -e "$CACHE/deps/librc_engine-jjj9999999.rlib" ]] || return 1
    [[ ! -e "$CACHE/examples/perf-lll2222222" ]] || return 1
}

# ---------------------------------------------------------------- the arguments and the guard

mkdir -p "$SCRATCH/plain folder"
run_status "$DIET" --target-dir "$SCRATCH/plain folder"
expect_status "a directory that holds no cache is refused, even when it exists" 3

run_status "$DIET" --target-dir "$SCRATCH/never made"
expect_status "a cache that is not there is not an error" 0

run_status "$DIET" --keep
expect_status "--keep wants a number" 2

run_status "$DIET" --days
expect_status "--days wants a number too" 2

run_status "$DIET" --nonsense
expect_status "an unknown argument is usage" 2

run_status "$DIET" --help
expect_status "--help is the usage" 0
expect_output "which names the script" "scripts/target-diet.sh"

# ------------------------------------------------------------------------------ the report

build_cache
run_status "$DIET" --target-dir "$TARGET" --report
expect_status "the report runs" 0
expect_output "counting the duplicates it would take" "6 trees"

# ------------------------------------------------------------- the newest tree of each unit

build_cache
run_status "$DIET" --target-dir "$TARGET" --dry-run
expect_status "a dry run succeeds" 0
expect_output "naming the oldest library tree" "build/rc-engine/aaa1111111"
expect_output "naming the second-newest one" "build/rc-engine/bbb2222222"
expect_output "naming the old incremental tree" "incremental/rc_engine-ggg7777777"
expect_output "naming the old rlib" "deps/librc_engine-jjj9999999.rlib"
expect_output "naming the old example" "examples/perf-lll2222222"
expect_true "without deleting anything" '[[ -d "$CACHE/build/rc-engine/aaa1111111" ]] && [[ -f "$CACHE/deps/librc_engine-jjj9999999.rlib" ]]'

build_cache
run_status "$DIET" --target-dir "$TARGET"
expect_status "the diet runs" 0
expect_output "saying how many trees it took" "6 trees removed"
expect_true "and taking exactly the six superseded ones" six_victims
expect_true "keeping the newest library tree" '[[ -d "$CACHE/build/rc-engine/ccc3333333" ]]'
expect_true "keeping a tree of another unit, however old" '[[ -d "$CACHE/build/rc-engine/ddd4444444" ]]'
expect_true "keeping the newest of every other unit" '[[ -d "$CACHE/build/rc-db/fff6666666" ]] && [[ -e "$CACHE/incremental/rc_engine-hhh8888888" ]] && [[ -e "$CACHE/deps/librc_engine-kkk1111111.rlib" ]] && [[ -e "$CACHE/examples/perf-mmm3333333" ]]'
expect_true "leaving the built binary of the root alone" '[[ -e "$CACHE/ecommander" ]]'
expect_true "and the cache marker" '[[ -f "$TARGET/CACHEDIR.TAG" ]]'

build_cache
run_status "$DIET" --target-dir "$TARGET" --keep 2
expect_status "two trees per unit stay" 0
expect_true "so the second-newest library tree survives" '[[ -d "$CACHE/build/rc-engine/bbb2222222" ]]'
expect_true "while the oldest does not" '[[ ! -e "$CACHE/build/rc-engine/aaa1111111" ]]'

# --------------------------------------------------------------------------- --days, --fresh

build_cache
run_status "$DIET" --target-dir "$TARGET" --days 20
expect_status "the age cut runs" 0
expect_true "taking even a tree that is the newest of its unit, once it is old enough" '[[ ! -e "$CACHE/build/rc-engine/ddd4444444" ]]'
expect_true "but leaving what was built recently" '[[ -d "$CACHE/build/rc-engine/ccc3333333" ]]'

mkunit rc-vault ppp1111111 lib-rc_vault "$MINUTES"
mkunit rc-vault ppp2222222 lib-rc_vault "$NOW"
run_status "$DIET" --target-dir "$TARGET" --fresh 60
expect_status "a run with an hour of grace succeeds" 0
expect_true "and leaves both trees of a unit it cannot be sure is idle" '[[ -d "$CACHE/build/rc-vault/ppp1111111" ]] && [[ -d "$CACHE/build/rc-vault/ppp2222222" ]]'

run_status "$DIET" --target-dir "$TARGET" --fresh 0
expect_status "with no grace the run succeeds" 0
expect_true "and the superseded tree of that unit goes" '[[ -d "$CACHE/build/rc-vault/ppp2222222" ]] && [[ ! -e "$CACHE/build/rc-vault/ppp1111111" ]]'

# ------------------------------------------------------------------------ --incremental, --all

build_cache
run_status "$DIET" --target-dir "$TARGET" --incremental --fresh 0
expect_status "the incremental trees go whole" 0
expect_true "including the newest one" '[[ ! -e "$CACHE/incremental/rc_engine-hhh8888888" ]]'
expect_true "while the other families keep theirs" '[[ -d "$CACHE/build/rc-engine/ccc3333333" ]]'

build_cache
run_status "$DIET" --target-dir "$TARGET" --all --dry-run
expect_status "a dry --all deletes nothing" 0
expect_output "but says what it would take" "would delete"
expect_true "so the cache is still there" '[[ -d "$CACHE/build/rc-engine/ccc3333333" ]]'

build_cache
run_status "$DIET" --target-dir "$TARGET" --all
expect_status "--all empties the cache" 0
expect_true "leaving the directory itself" '[[ -d "$TARGET" && -z "$(ls -A "$TARGET")" ]]'

# --------------------------------------------------------------------------- nothing to prune

rm -rf "$TARGET"
mkdir -p "$CACHE/build/only/one/fingerprint"
printf 'Signature: 8a477f597d1594f4c9b1e0d5b2a9c3e7\n' > "$TARGET/CACHEDIR.TAG"
printf '{}\n' > "$CACHE/build/only/one/fingerprint/lib-only.json"
run_status "$DIET" --target-dir "$TARGET"
expect_status "a cache with no duplicate is not an error" 0
expect_output "and it says so in numbers" "0 trees removed"

finish_tests target-diet
