#!/bin/bash
# Check or update the eCommander workspace and lockfile.
set -euo pipefail
cd "$(dirname "$0")/.."

usage() {
    echo "Usage: scripts/set-version.sh [X.Y.Z[-pre]] [--check]"
}

check=0
wanted=""
for arg in "$@"; do
    case "$arg" in
        --check) check=1 ;;
        -h|--help) usage; exit 0 ;;
        *)
            [[ -z "$wanted" && -n "$arg" ]] || { usage >&2; exit 2; }
            wanted=${arg#v}
            number='(0|[1-9][0-9]*)'
            part="($number|[0-9A-Za-z-]*[A-Za-z-][0-9A-Za-z-]*)"
            pattern="^$number[.]$number[.]$number(-$part([.]$part)*)?$"
            [[ "$wanted" =~ $pattern ]] || { usage >&2; exit 2; }
            ;;
    esac
done

package_version() {
    awk -F '"' '/^\[/ {in_package = ($0 == "[workspace.package]")}
        in_package && /^version *=/ {print $2; exit}' Cargo.toml
}

current=$(package_version)
[[ -n "$current" ]] || { echo "Missing workspace version" >&2; exit 1; }
if [[ "$check" == 0 && -z "$wanted" ]]; then
    echo "$current"
    exit 0
fi

verify() {
    local version="$1" manifest name
    [[ "$(package_version)" == "$version" ]] || {
        echo "Expected eCommander $version in Cargo.toml" >&2
        exit 1
    }
    # The workspace covers crates/*, excluding the separately versioned vendor patch.
    for manifest in crates/*/Cargo.toml; do
        name=$(awk -F '"' '
            /^\[/ {pkg = ($0 == "[package]")}
            pkg && /^name *=/ {name = $2}
            pkg && /^version[.]workspace *= *true$/ {inherits = 1}
            END {if (!inherits || !name) exit 1; print name}' "$manifest") || {
            echo "$manifest must inherit the workspace version" >&2
            exit 1
        }
        awk -F '"' -v name="$name" -v expected="$version" '
            function check() {
                if (pkg == name && !source) {
                    count++
                    if (ver != expected) mismatch = 1
                }
            }
            /^\[\[package\]\]/ {check(); pkg = ver = ""; source = 0}
            /^name = / {pkg = $2}
            /^version = / {ver = $2}
            /^source = / {source = 1}
            END {check(); exit (count != 1 || mismatch)}' Cargo.lock || {
            echo "Expected $name $version in Cargo.lock" >&2
            exit 1
        }
    done
}

if [[ "$check" == 1 ]]; then
    verify "${wanted:-$current}"
    tag=${RELEASE_TAG:-}
    if [[ "${GITHUB_REF_TYPE:-}" == tag ]]; then tag=$GITHUB_REF_NAME; fi
    if [[ -n "$tag" && "$tag" != "v$current" ]]; then
        echo "Release tag $tag differs from v$current" >&2
        exit 1
    fi
    echo "eCommander $current verified"
    exit 0
fi

backup=$(mktemp -d)
cp -p Cargo.toml Cargo.lock "$backup/"
rollback() {
    cp -p "$backup/Cargo.toml" "$backup/Cargo.lock" .
    rm -rf "$backup"
}
trap rollback EXIT
trap 'exit 1' HUP INT TERM
sed "/^\[workspace\.package\]/,/^\[/ s/^version *= .*/version = \"$wanted\"/" Cargo.toml > "$backup/updated.toml"
cat "$backup/updated.toml" > Cargo.toml
cargo update --offline --workspace
verify "$wanted"
trap - EXIT
rm -rf "$backup"
echo "$wanted"
