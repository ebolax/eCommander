#!/usr/bin/env bash
#
# The one version of eCommander: `[workspace.package] version` in Cargo.toml. Every crate takes
# it with `version.workspace = true`; Cargo.lock repeats it for each workspace crate.
#
# Usage:
#   scripts/set-version.sh                 # print the current version
#   scripts/set-version.sh X.Y.Z           # set it and bring Cargo.lock along
#   scripts/set-version.sh --check         # every crate takes the workspace version, and
#                                          # Cargo.lock agrees; exit 1 otherwise
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
# shellcheck source=lib/workspace-version.sh
source "$ROOT/scripts/lib/workspace-version.sh"
cd "$ROOT"

usage() {
    echo "usage: scripts/set-version.sh [X.Y.Z] [--check]" >&2
    exit 2
}

wanted=""
check=0
for argument in "$@"; do
    case "$argument" in
        --check) check=1 ;;
        -*) usage ;;
        *)
            [[ -z "$wanted" ]] || usage
            wanted="$argument"
            ;;
    esac
done

if [[ -n "$wanted" && ! "$wanted" =~ ^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?$ ]]; then
    echo "!! '$wanted' is not a version (X.Y.Z, optionally -pre)" >&2
    exit 2
fi

current="$(rc_workspace_version < Cargo.toml)"
if [[ -z "$current" ]]; then
    echo "!! Cargo.toml has no [workspace.package] version" >&2
    exit 1
fi

# The problems with the version as written: a crate with a version of its own, a Cargo.lock entry
# of a workspace crate (no `source`) with another version.
problems() {
    local manifest name
    for manifest in crates/*/Cargo.toml; do
        [[ -e "$manifest" ]] || continue
        if ! grep -qx 'version.workspace = true' "$manifest"; then
            echo "$manifest: does not take the workspace version (version.workspace = true)"
        fi
    done
    [[ -f Cargo.lock ]] || { echo "Cargo.lock is missing"; return 0; }
    for manifest in crates/*/Cargo.toml; do
        [[ -e "$manifest" ]] || continue
        name="$(sed -n '/^\[package\]/,/^\[/p' "$manifest" | sed -n 's/^name = "\(.*\)"/\1/p' | head -n 1)"
        awk -v name="$name" -v want="$1" '
            /^\[\[package\]\]/ { if (n == name && !src) found = v; n = ""; v = ""; src = 0 }
            /^name = /    { n = $3; gsub(/"/, "", n) }
            /^version = / { v = $3; gsub(/"/, "", v) }
            /^source = /  { src = 1 }
            END {
                if (n == name && !src) found = v
                if (found == "") print "Cargo.lock: no entry for " name
                else if (found != want) print "Cargo.lock: " name " is " found ", not " want
            }' Cargo.lock
    done
}

if [[ "$check" -eq 1 ]]; then
    status=0
    if [[ -n "$wanted" && "$wanted" != "$current" ]]; then
        echo "!! the workspace version is $current, not $wanted"
        status=1
    fi
    found="$(problems "$current")"
    if [[ -n "$found" ]]; then
        echo "!! the version copies disagree with Cargo.toml ($current):"
        printf '   %s\n' "$found"
        echo "   scripts/set-version.sh $current brings Cargo.lock along"
        status=1
    fi
    [[ "$status" -ne 0 ]] || echo "==> version $current, every copy agrees"
    exit "$status"
fi

if [[ -z "$wanted" ]]; then
    echo "$current"
    exit 0
fi

sed -i '' "/^\[workspace\.package\]/,/^\[/ s/^version = \"$current\"/version = \"$wanted\"/" Cargo.toml
[[ "$(rc_workspace_version < Cargo.toml)" == "$wanted" ]] || {
    echo "!! failed to set the workspace version to $wanted" >&2
    exit 1
}
cargo update --workspace >/dev/null
echo "$wanted"
