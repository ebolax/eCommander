#!/bin/bash
# Prune eCommander Cargo caches while builds and packaging are idle.
# Usage: scripts/target-diet.sh [options]
#   --report          Summarize candidates without deleting anything
#   --dry-run         List candidates without deleting anything
#   --keep N          Retain the newest N hashes per group (default 1)
#   --days N          Also remove entries older than N days
#   --fresh MINUTES   Protect recent entries (default 2, except with --all)
#   --incremental     Drop all eligible incremental entries
#   --all             Clear debug, release-test and release profiles, including Apple Silicon profiles
#   --target-dir DIR  Use a different Cargo cache (default ./target at the project root)
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

KEEP=1
DAYS=0
FRESH=2
DRY=0
ALL=0
REPORT=0
INCREMENTAL=0
TARGET="${CARGO_TARGET_DIR:-}"

usage() {
    sed -n '2,/^set -euo/p' "$0" | sed '$d; s/^# \{0,1\}//'
}

die() {
    echo "!! $1" >&2
    exit "${2:-1}"
}

while [[ $# -gt 0 ]]; do
    case "$1" in
        --keep)
            [[ $# -ge 2 && "$2" =~ ^[0-9]+$ ]] || die "--keep wants a number" 2
            KEEP="$2"
            shift 2
            ;;
        --days)
            [[ $# -ge 2 && "$2" =~ ^[0-9]+$ ]] || die "--days wants a number of days" 2
            DAYS="$2"
            shift 2
            ;;
        --fresh)
            [[ $# -ge 2 && "$2" =~ ^[0-9]+$ ]] || die "--fresh wants a number of minutes" 2
            FRESH="$2"
            shift 2
            ;;
        --target-dir)
            [[ $# -ge 2 && -n "$2" ]] || die "--target-dir wants a directory" 2
            TARGET="$2"
            shift 2
            ;;
        --dry-run) DRY=1; shift ;;
        --all) ALL=1; shift ;;
        --report) REPORT=1; shift ;;
        --incremental) INCREMENTAL=1; shift ;;
        -h | --help)
            usage
            exit 0
            ;;
        *) die "unknown argument '$1' (scripts/target-diet.sh --help)" 2 ;;
    esac
done

[[ "$KEEP" -ge 1 ]] || die "--keep wants at least one tree per unit" 2

TARGET="${TARGET:-$ROOT/target}"
[[ "$TARGET" = /* ]] || TARGET="$PWD/$TARGET"

if [[ ! -d "$TARGET" ]]; then
    echo "No Cargo cache at $TARGET"
    exit 0
fi
TARGET=$(cd "$TARGET" && pwd -P)
ROOT=$(cd "$ROOT" && pwd -P)
case "$TARGET/" in
    //|"$ROOT/"|"$ROOT/artifacts/"*) die "Refusing to clean $TARGET" 3 ;;
esac
cd "$TARGET"
if [[ ! -f .rustc_info.json ]] && ! grep -q 'created by cargo' CACHEDIR.TAG 2>/dev/null; then
    die "$TARGET is not a Cargo target directory" 3
fi

# Share the build lock for destructive runs. Reports never modify Cargo output.
if [[ "$DRY" == 0 && "$REPORT" == 0 && "${RC_NO_LOCK:-0}" != 1 ]]; then
    if command -v flock >/dev/null; then
        exec 9>>"${RC_LOCK_FILE:-/tmp/rc-build.lock}"
        flock -w "${RC_LOCK_WAIT:-7200}" 9 || die "Cannot acquire the build lock" 199
    else
        echo "Warning: flock unavailable. Ensure Cargo is idle." >&2
    fi
fi

list=$(mktemp)
trap 'rm -f "$list"' EXIT
now=$(date +%s)
fresh=$((now - 10#$FRESH * 60))
cutoff=$((now - 10#$DAYS * 86400))

# Process a single Cargo family at a time. Keep all object files with the
# same hash together. Build scripts and their output directories are distinct.
candidates() {
    local family="$1"
    [[ -d "$family" && ! -L "$family" ]] || return 0
    (
        cd "$family"
        if [[ "$family" == */build ]]; then
            for script in ./*/build-script-build; do
                [[ -f "$script" ]] && echo "script ${script%/*}"
            done
        fi
        find . -mindepth 1 -maxdepth 1 \( -type f -o -type d \) \
            -exec stat -f '%m %N' {} +
    ) | awk -v family="$family" '
            $1 == "script" {scripts[$2]=1; next}
            $2 ~ /^\.\/[A-Za-z0-9_.-]+$/ && NF == 2 {
                name = substr($2,3)
                if (!match(name, /-[a-z0-9]+(\.|$)/)) next
                stem = substr(name,1,RSTART-1)
                hash = substr(name,RSTART+1,RLENGTH-1)
                sub(/\.$/,"",hash)
                if (family ~ /\/incremental$/) {
                    if (length(hash) != 13) next
                } else if (length(hash) != 16 || hash ~ /[^0-9a-f]/) next
                if ($2 in scripts) stem = stem "/script"
                if (name ~ /[.]rlib$/) stem = stem "/rlib"
                print $1, stem, hash, name
            }' | sort -k1,1nr | awk -v keep="$KEEP" -v fresh="$fresh" -v days="$DAYS" \
        -v cutoff="$cutoff" -v incremental="$INCREMENTAL" -v dir="$family" '
        {
            key = $2
            unit = key "/" $3
            if (!(unit in prune)) {
                rank[key]++
                prune[unit] = $1 <= fresh && (rank[key] > keep ||
                    (days > 0 && $1 < cutoff) || (incremental && dir ~ /\/incremental$/))
            }
            if (prune[unit]) print dir "/" $4
        }'
}

for profile in debug release-test release aarch64-apple-darwin/{debug,release-test,release}; do
    [[ -d "$profile" && ! -L "$profile" ]] || continue
    [[ "$profile" != */* || ! -L aarch64-apple-darwin ]] || continue
    if [[ "$ALL" == 1 ]]; then
        echo "$profile" >> "$list"
    else
        for family in build deps incremental examples; do
            candidates "$profile/$family" >> "$list"
        done
    fi
done

count=$(awk 'END {print NR}' "$list")
if [[ "$count" == 0 ]]; then
    echo "No eligible entries in $TARGET"
    exit 0
fi
# Only generated relative paths with simple Cargo names reach xargs.
size=$(xargs du -sk < "$list" | awk '{sum += $1} END {printf "%.1f MiB", sum/1024}')
if [[ "$DRY" == 1 || "$REPORT" == 1 ]]; then
    if [[ "$DRY" == 1 ]]; then sed 's/^/would delete /' "$list"; fi
    echo "$TARGET: $count entries eligible ($size)"
else
    xargs rm -rf -- < "$list"
    echo "$TARGET: removed $count entries ($size estimated)"
fi
