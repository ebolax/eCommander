#!/usr/bin/env bash
#
# The build cache's diet: cargo keeps one tree per compilation unit, keyed by the unit's metadata
# hash, and it never throws a superseded one away. Every change of profile, of feature unification
# (a `-p` run where the last was `--workspace`) or of a dependency's hash leaves a whole copy of the
# unit behind - this checkout held 23 trees for rc-engine's library, 12 GiB of `.rcgu.o` for a unit
# that needs one, and 66 GiB under `target/debug` for a workspace that builds in about 4 GiB.
# `cargo clean` is the only other tool cargo offers, and it takes the useful half with it.
#
# What stays is the newest `--keep` trees of every unit, so the next build is still served from the
# cache; what goes is every older tree of the same unit, and with `--days` anything untouched for
# that long. Nothing here is invented: these are cargo's own outputs, and one it cannot find it
# rebuilds, so a run that deletes too much costs time and never correctness.
#
# Usage:
#   scripts/target-diet.sh                 # prune ./target, keeping one tree per unit
#   scripts/target-diet.sh --report        # what the cache holds and which units duplicate
#   scripts/target-diet.sh --keep 2        # two trees per unit instead of one
#   scripts/target-diet.sh --days 14       # and everything untouched for a fortnight
#   scripts/target-diet.sh --dry-run       # what would go, deleting nothing
#   scripts/target-diet.sh --all           # the whole cache, the way `cargo clean` does
#   scripts/target-diet.sh --target-dir D  # another checkout's or worktree's cache
#   scripts/target-diet.sh --fresh MINUTES # the grace for a tree a build may be writing (2)
#   scripts/target-diet.sh --incremental  # and every incremental tree, which a dev profile with
#                                         # `incremental = false` never writes again
#
# Run it while no build is going on. `scripts/cargo.sh` and `scripts/package-macos.sh` take the
# build lock (`scripts/lib/lock.sh`); this script does not: `flock` is missing on some macOS
# installs, deleting a cache needs no mutual exclusion, and the grace of `--fresh` is what keeps a
# running build's fresh trees.
#
# The rules it serves: AGENTS.md (a script is never over 500 lines), docs/ARCHITECTURE.md
# ("Conventions").
#
#   scripts/tests/target-diet.sh tests this script.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

KEEP=1
DAYS=0
FRESH=2
DRY=0
ALL=0
REPORT=0
INCREMENTAL=0
TARGET=""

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
            [[ $# -ge 2 ]] || die "--target-dir wants a directory" 2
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
TARGET="${TARGET%/}"

# KiB of a path, as `du` counts it; a path that cannot be measured counts as nothing.
kib() {
    du -sk "$1" 2> /dev/null | awk '{ print $1 }'
}

human() {
    awk -v k="${1:-0}" 'BEGIN {
        if (k >= 1048576) printf "%.1f GiB", k / 1048576
        else if (k >= 1024) printf "%.0f MiB", k / 1024
        else printf "%d KiB", k
    }'
}

# Whether $1 is a cargo target directory, so a wrong `--target-dir` cannot empty something else.
# cargo marks its cache with CACHEDIR.TAG (at the root, or per `--target` triple) and remembers the
# compiler in .rustc_info.json; a real cache has one of them.
is_target() {
    local dir="$1"
    [[ -d "$dir" ]] || return 1
    if [[ -f "$dir/CACHEDIR.TAG" || -f "$dir/.rustc_info.json" ]]; then
        return 0
    fi
    [[ -n "$(find "$dir" -mindepth 2 -maxdepth 2 -name CACHEDIR.TAG -print -quit 2> /dev/null)" ]]
}

if [[ ! -d "$TARGET" ]]; then
    echo "==> $TARGET does not exist; nothing to do"
    exit 0
fi
is_target "$TARGET" || die "$TARGET is not a cargo target directory (no CACHEDIR.TAG, no .rustc_info.json)" 3

NOW="$(date +%s)"
DAYCUT=0
if [[ "$DAYS" -gt 0 ]]; then
    DAYCUT=$((NOW - DAYS * 86400))
fi
FRESH_CUT=$((NOW - FRESH * 60))

LIST="$(mktemp -d)"
trap 'rm -rf "$LIST"' EXIT

# ---------------------------------------------------------------- the whole cache (--all)

if [[ "$ALL" -eq 1 ]]; then
    total=0
    entries=0
    for entry in "$TARGET"/* "$TARGET"/.[!.]*; do
        [[ -e "$entry" ]] || continue
        size="$(kib "$entry")"
        total=$((total + size))
        entries=$((entries + 1))
        if [[ "$DRY" -eq 1 ]]; then
            printf 'would delete %s  %s\n' "$(human "$size")" "$entry"
            continue
        fi
        rm -rf -- "$entry"
    done
    if [[ "$DRY" -eq 1 ]]; then
        echo "==> $entries entries, $(human "$total"): what --all would take"
    else
        echo "==> $TARGET is empty, the way \`cargo clean\` leaves it"
    fi
    exit 0
fi

# ------------------------------------------------------- the trees cargo leaves behind
#
# A profile root is `target/debug`, `target/release-test` or `target/<triple>/<profile>`. A root
# under a triple is not descended into twice: the outer `target/debug` and the inner
# `target/aarch64-apple-darwin/release-test` are separate caches.

profile_roots() {
    local dir
    for dir in "$TARGET"/*/ "$TARGET"/*/*/; do
        [[ -d "$dir" ]] || continue
        case "$dir" in */build/* | */deps/* | */incremental/*) continue ;; esac
        if [[ -d "$dir/build" || -d "$dir/deps" || -d "$dir/incremental" || -d "$dir/examples" ]]; then
            printf '%s\n' "${dir%/}"
        fi
    done
}

# `mtime <TAB> unit <TAB> tree` for every `build/<pkg>/<hash>` under $1. The unit is the set of
# fingerprints cargo left in the tree (`lib-rc_engine`, `test-integration-test-live_sftp`, ...), so
# that a tree of one unit is never taken for a duplicate of a tree of another. Both finds run once
# over the whole `build/` tree: this checkout holds thirty thousand of them, and a `stat` per
# directory would spend minutes on the walk.
emit_build() { # $1 = a profile root's build directory
    local base="$1"
    [[ -d "$base" ]] || return 0
    find "$base" -mindepth 4 -maxdepth 4 -type f -path '*/fingerprint/*' -name '*.json' \
        2> /dev/null | awk '
        {
            path = $0
            sub(/\.json$/, "", path)
            if (!match(path, /\/fingerprint\//)) next
            tree = substr(path, 1, RSTART - 1)
            unit = substr(path, RSTART + RLENGTH)
            pkg = tree
            sub(/\/[^\/]*$/, "", pkg)
            sub(/.*\//, "", pkg)
            print tree "\t" pkg "/" unit ","
        }
    ' > "$LIST/units"
    find "$base" -mindepth 2 -maxdepth 2 -type d -exec stat -f '%m %N' {} + 2> /dev/null \
        > "$LIST/trees"
    # FILENAME, not FNR == NR: an empty `units` file would otherwise make the first tree look like
    # a key line and the whole walk would group under one key.
    awk -F '\t' -v OFS='\t' -v units="$LIST/units" '
        FILENAME == units && NF == 2 { key[$1] = key[$1] $2; next }
        {
            tree = $0
            stamp = tree
            sub(/[^0-9].*$/, "", stamp)
            sub(/^[0-9]+[ \t]/, "", tree)
            print stamp, (tree in key ? key[tree] : "tree/" tree), tree
        }
    ' "$LIST/units" "$LIST/trees"
}

# `mtime <TAB> group <TAB> path` for the children of $1, grouped by name with cargo's unit hash
# taken out, so that `librc_engine-abf5910444049f65.rlib` and `librc_engine-90fc995e8ce61872.rlib`
# count as two trees of one unit. Used on `incremental/`, `deps/`, `examples/` and a root's files.
emit_named() {
    local dir="$1"
    [[ -d "$dir" ]] || return 0
    find "$dir" -mindepth 1 -maxdepth 1 \( -type f -o -type d \) -exec stat -f '%m %N' {} + \
        2> /dev/null | awk -v OFS='\t' '
        {
            path = $0
            stamp = path
            sub(/[^0-9].*$/, "", stamp)
            sub(/^[0-9]+[ \t]/, "", path)
            name = path
            sub(/.*\//, "", name)
            # cargo names an artifact `<what>-<unit hash>[.ext]`. The group is the name without that
            # hash, keeping only the final extension: every `.rcgu.o` of one crate belongs to one
            # unit, so its superseded copies go together. The hash is base 36 (an incremental tree
            # is `ecommander-057gs459r9wxh`), and a digit is what tells it from an ordinary second
            # word of a name: `read-fonts`, `tokio-util` and `num-traits` stay themselves.
            stem = name
            n = split(name, parts, "-")
            if (n > 1) {
                last = parts[n]
                hash = last
                sub(/[._].*$/, "", hash)
                if (length(hash) >= 5 && hash ~ /^[0-9a-z]+$/ && hash ~ /[0-9]/) {
                    head = ""
                    for (i = 1; i < n; i++) head = head (i > 1 ? "-" : "") parts[i]
                    ext = ""
                    if (match(last, /\.[^.]*$/)) ext = substr(last, RSTART)
                    stem = head ext
                }
            }
            print stamp, stem, path
        }
    '
}

# What the grouping calls a duplicate: every tree of a unit beyond the newest `--keep`, and with
# `--days` anything older than that. A tree written in the last `--fresh` minutes is left alone, so
# a build that is running keeps what it is using.
victims() {
    sort -t "$(printf '\t')" -k1,1nr | awk -F '\t' -v keep="$KEEP" -v fresh="$FRESH_CUT" \
        -v daycut="$DAYCUT" '
        {
            stamp = $1; path = $3
            seen[$2]++                       # the rank counts every tree of the unit
            if (stamp > fresh) next          # a build may be writing this one
            if (daycut > 0 && stamp < daycut) { print path; next }
            if (seen[$2] > keep) print path
        }
    '
}

# Every candidate of one profile root, grouped.
candidates() { # $1 = the profile root
    local root="$1"
    emit_build "$root/build"
    emit_named "$root/deps"
    emit_named "$root/incremental"
    emit_named "$root/examples"
    # The root's loose files (the built binary, its `.d`, its `.dSYM`). The family directories above
    # are pruned tree by tree and never dropped whole.
    emit_named "$root" | awk -F '\t' '$2 !~ /^(build|deps|incremental|examples|doc|out|fingerprint)$/'
}

# Everything under one profile root's `incremental/`: --keep does not apply, because a dev profile
# that says `incremental = false` never writes one again and none of them is worth keeping.
drop_incremental() { # $1 = the profile root
    local file stamp size
    [[ -d "$1/incremental" ]] || return 0
    for file in "$1/incremental"/*; do
        [[ -e "$file" ]] || continue
        stamp="$(stat -f '%m' "$file" 2> /dev/null)" || continue
        [[ "$stamp" -le "$FRESH_CUT" ]] || continue
        size="$(kib "$file")"
        if [[ "$DRY" -eq 1 ]]; then
            printf 'would delete %s  %s\n' "$(human "$size")" "${file#"$TARGET"/}"
        else
            rm -rf -- "$file"
        fi
        freed=$((freed + size))
        pruned=$((pruned + 1))
    done
}

# -------------------------------------------------------------------------- the report

if [[ "$REPORT" -eq 1 ]]; then
    echo "==> $TARGET"
    du -sh "$TARGET"/* 2> /dev/null | sort -h | sed 's/^/    /'
    echo "==> units kept more than once (--keep $KEEP)"
    while read -r root; do
        candidates "$root" > "$LIST/raw"
        victims < "$LIST/raw" > "$LIST/go"
        count="$(grep -c . "$LIST/go")" || count=0
        [[ "$count" -gt 0 ]] || continue
        size=0
        while IFS= read -r path; do size=$((size + $(kib "$path"))); done < "$LIST/go"
        printf '    %s: %s trees, %s to free\n' "${root#"$TARGET"/}" "$count" "$(human "$size")"
    done < <(profile_roots)
    exit 0
fi

# ------------------------------------------------------------------------------ pruning

freed=0
pruned=0
while read -r root; do
    candidates "$root" > "$LIST/raw"
    victims < "$LIST/raw" > "$LIST/go"
    while IFS= read -r path; do
        [[ -n "$path" && -e "$path" ]] || continue
        size="$(kib "$path")"
        if [[ "$DRY" -eq 1 ]]; then
            printf 'would delete %s  %s\n' "$(human "$size")" "${path#"$TARGET"/}"
        else
            rm -rf -- "$path"
        fi
        freed=$((freed + size))
        pruned=$((pruned + 1))
    done < "$LIST/go"
    if [[ "$INCREMENTAL" -eq 1 ]]; then
        drop_incremental "$root"
    fi
done < <(profile_roots)

if [[ "$DRY" -eq 1 ]]; then
    echo "==> $pruned trees, $(human "$freed"): what the diet would take"
else
    echo "==> $pruned trees removed, $(human "$freed") freed; $TARGET holds $(human "$(kib "$TARGET")")"
fi
