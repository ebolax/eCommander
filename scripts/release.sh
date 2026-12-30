#!/usr/bin/env bash
# Publish a stable eCommander release from a clean main checkout.
# --dry-run builds local packages without changing Git or contacting GitHub.
# RC_REPACK=1 rebuilds the tagged commit and replaces only its DMG and ZIP.
set -euo pipefail
root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)

fail() {
    echo "!! $*" >&2
    exit 1
}

clean_main() {
    local status
    [[ "$(git symbolic-ref --short -q HEAD)" == main ]] || fail "Check out main first."
    status="$(git status --porcelain --untracked-files=normal)"
    [[ -z "$status" ]] || fail "Commit or stash pending changes first."
}

usage() {
    cat <<'HELP'
Usage: scripts/release.sh X.Y.Z
       scripts/release.sh --dry-run [--profile release|release-test] [X.Y.Z]
       scripts/release.sh cargo <cargo arguments...>
       scripts/release.sh schema-change <tag> [repository]

A bare version publishes from clean main. --dry-run builds local packages only.
Set RC_REPACK=1 to replace existing packages or re-upload the assets of a tagged release.
HELP
}

# Keep the migration comparison available for update manifests.
schema_change() (
    [[ $# -ge 1 && $# -le 2 ]] || {
        echo "usage: scripts/release.sh schema-change <tag> [<repository>]" >&2
        exit 2
    }
    TAG="$1"
    REPO="${2:-$root}"
    MIGRATIONS="crates/rc-db/migrations"

    changed() {
        echo true
        [[ -n "${1:-}" ]] && echo "schema change: $1" >&2
        exit 0
    }

    git -C "$REPO" rev-parse --verify --quiet "$TAG^{commit}" > /dev/null \
        || changed "$TAG is no commit here"

    # The release before $TAG on its channel, by SemVer precedence of the tag names; for an untagged
    # commit-ish, the channel of the version given as RC_SCHEMA_VERSION.
    previous="$(git -C "$REPO" tag --list 'v*' | python3 -c '
import re, sys
pattern = re.compile(r"^v(\d+)\.(\d+)\.(\d+)(?:-beta\.(\d+))?$")
def key(tag):
    major, minor, patch, beta = pattern.match(tag).groups()
    return (int(major), int(minor), int(patch), 1 if beta is None else 0, int(beta or 0))
tag = sys.argv[1]
if not pattern.match(tag):
    sys.exit(0)
beta = "-beta." in tag
earlier = [
    line.strip() for line in sys.stdin
    if pattern.match(line.strip())
    and ("-beta." in line) == beta
    and key(line.strip()) < key(tag)
]
if earlier:
    print(max(earlier, key=key))
    ' "${RC_SCHEMA_VERSION:-$TAG}")" || changed "the tags could not be read"
    [[ -n "$previous" ]] || changed "no release before $TAG on its channel"

    if git -C "$REPO" diff --quiet "$previous" "$TAG" -- "$MIGRATIONS"; then
        echo "no schema change since $previous" >&2
        echo false
    else
        echo "the migrations changed since $previous" >&2
        echo true
    fi
)

case ${1:-} in
    -h|--help) usage; exit 0 ;;
    schema-change) shift; schema_change "$@"; exit 0 ;;
esac

# The same lock covers Cargo, packaging and cache pruning.
take_lock() {
    [[ "${RC_NO_LOCK:-0}" != 1 ]] || return 0
    if ! command -v flock >/dev/null; then
        echo "Warning: flock unavailable. Builds are not serialized." >&2
        return 0
    fi
    exec 9>>"${RC_LOCK_FILE:-/tmp/rc-build.lock}"
    flock -w "${RC_LOCK_WAIT:-7200}" 9 || { echo "Cannot acquire the build lock" >&2; exit 199; }
}

# Let Cargo read the project defaults unless the caller supplies an override.
if [[ -z ${CARGO_BUILD_JOBS:-} ]]; then
    jobs=${RC_JOBS:-}
    if [[ -n $jobs && ! $jobs =~ ^[1-9][0-9]*$ ]]; then fail "RC_JOBS must be a positive integer"; fi
    # Workspace Clippy runs need a lower memory ceiling.
    if [[ ${1:-} == cargo && ${2:-} == clippy ]]; then
        for argument in "$@"; do
            [[ $argument != -- ]] || break
            if [[ $argument == --workspace ]]; then
                limit=${RC_CLIPPY_JOBS:-2}
                [[ $limit =~ ^[1-9][0-9]*$ ]] || fail "RC_CLIPPY_JOBS must be a positive integer"
                if [[ -z $jobs || $jobs -gt $limit ]]; then jobs=$limit; fi
                break
            fi
        done
    fi
    if [[ -n $jobs ]]; then export CARGO_BUILD_JOBS="$jobs"; fi
fi

if [[ "${RC_NO_SCCACHE:-0}" != 1 && -z "${RUSTC_WRAPPER:-}" ]] && command -v sccache >/dev/null; then
    export RUSTC_WRAPPER=sccache CARGO_INCREMENTAL=0 SCCACHE_CACHE_SIZE="${SCCACHE_CACHE_SIZE:-40G}"
fi

if [[ ${1:-} == cargo ]]; then
    shift
    [[ $# -gt 0 ]] || { usage >&2; exit 2; }
    take_lock
    # Keep the lock in this shell so background processes cannot inherit it.
    cargo "$@" 9>&-
    exit 0
fi
cd "$root"

# Keep temporary files and directory changes scoped to this build.
build_package() (
    target=aarch64-apple-darwin
    cache="${CARGO_TARGET_DIR:-$root/target}"
    [[ "$cache" == /* ]] || cache="$root/$cache"
    revision=$(git rev-parse --short=8 HEAD 2>/dev/null || echo unknown)
    if [[ "$current" != "$version" || -n "$(git status --porcelain 2>/dev/null)" ]]; then
        revision="$revision-dirty"
    fi
    previous="$output/eCommander.app/Contents/Resources/VERSION.txt"
    if [[ "$repack" == 0 && ( -e "$output/eCommander.app" || -e "$output/$name.zip" || -e "$output/$name.dmg" ) ]]; then
        [[ "$revision" != unknown && "$revision" != *-dirty && -f "$previous" ]] &&
            grep -Fxq "commit $revision" "$previous" ||
            fail "Existing package has another or unknown revision. Use RC_REPACK=1 to replace it."
    fi
    export RC_BUILD_COMMIT="$revision"
    RC_BUILD_TIME=$(date -u +%Y-%m-%dT%H:%M:%SZ)
    export RC_BUILD_TIME
    mkdir -p "$cache"
    mkdir -p "$artifacts"
    stage=$(mktemp -d "$artifacts/.ecommander-release.XXXXXXXX")
    trap 'rm -rf "$stage"' EXIT

    if [[ "$dry_run" == 1 && "$current" != "$version" ]]; then
        # Compile a versioned copy while reusing the project Cargo cache.
        mkdir -p "$stage/source/.cargo"
        cp .cargo/config.toml "$stage/source/.cargo/"
        cp -R Cargo.toml Cargo.lock rust-toolchain.toml crates vendor scripts LICENSE NOTICE README.md "$stage/source/"
        cd "$stage/source"
        scripts/set-version.sh "$version"
    fi
    scripts/set-version.sh "$version" --check
    cargo build --locked -p ecommander --bin ecommander --profile "$profile" \
        --target "$target" --target-dir "$cache" 9>&-

    app="$stage/image/eCommander.app"
    contents="$app/Contents"
    mkdir -p "$contents/MacOS" "$contents/Resources"
    install -m 755 "$cache/$target/$profile/ecommander" "$contents/MacOS/ecommander"
    resources="$contents/Resources"
    install -m 644 LICENSE NOTICE README.md crates/rcommander/resources/licenses/{THIRD-PARTY-LICENSES,unrar-rs-LICENSE} "$resources/"
    printf '%s\n' "eCommander $version" "commit $revision" "built $RC_BUILD_TIME" \
        "target $target, profile $profile" > "$resources/VERSION.txt"

    # The shared 1024px PNG is the native ic10 entry of an ICNS file.
    python3 -I - "$resources/ecommander.icns" <<'PYICON'
from pathlib import Path
import struct
import sys

png = Path("crates/rcommander/resources/brand/eCommander-icon.png").read_bytes()
if not png.startswith(b"\x89PNG\r\n\x1a\n") or struct.unpack(">II", png[16:24]) != (1024, 1024):
    sys.exit("Expected a 1024x1024 brand PNG")
Path(sys.argv[1]).write_bytes(struct.pack(">4sI4sI", b"icns", len(png)+16, b"ic10", len(png)+8) + png)
PYICON

    cat > "$contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "https://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleIdentifier</key><string>org.ebolax.ecommander</string>
  <key>CFBundleDevelopmentRegion</key><string>en</string>
  <key>CFBundleDisplayName</key><string>eCommander</string>
  <key>CFBundleInfoDictionaryVersion</key><string>6.0</string>
  <key>LSApplicationCategoryType</key><string>public.app-category.utilities</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>CFBundleName</key><string>eCommander</string>
  <key>CFBundleExecutable</key><string>ecommander</string>
  <key>CFBundleIconFile</key><string>ecommander.icns</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>${version%%-*}</string>
  <key>CFBundleVersion</key><string>${version%%-*}</string>
  <key>LSMinimumSystemVersion</key><string>11.0</string>
  <key>NSPrincipalClass</key><string>NSApplication</string>
</dict>
</plist>
PLIST

    plutil -lint "$contents/Info.plist"
    codesign --force --sign - "$app"
    codesign --verify --strict "$app"
    if [[ $(lipo -archs "$contents/MacOS/ecommander") != arm64 ]]; then
      echo "Expected an Apple Silicon executable." >&2
      exit 1
    fi

    # Both archives contain the same signed app. Only the DMG needs an install link.
    ditto -c -k --sequesterRsrc --keepParent "$app" "$stage/$name.zip"
    unzip -tq "$stage/$name.zip"
    ln -s /Applications "$stage/image/Applications"
    hdiutil create -quiet -volname "eCommander" -srcfolder "$stage/image" \
      -fs HFS+ -format UDZO "$stage/$name.dmg"
    hdiutil verify -quiet "$stage/$name.dmg"

    # Leave other versions and unrelated files alone when rebuilding a release.
    mkdir -p "$output"
    if [[ -e "$output/eCommander.app" ]]; then
      mv "$output/eCommander.app" "$stage/previous.app"
    fi
    if ! mv "$app" "$output/"; then
        if [[ -d "$stage/previous.app" ]]; then mv "$stage/previous.app" "$output/eCommander.app"; fi
        fail "Could not install the new app bundle"
    fi
    mv -f "$stage/$name.dmg" "$stage/$name.zip" "$output/"
    printf 'Local release ready in %s\n' "$output"
)

repack=${RC_REPACK:-0}
[[ "$repack" == 0 || "$repack" == 1 ]] || fail "RC_REPACK must be 0 or 1."
dry_run=0
profile=release
if [[ ${1:-} == --dry-run ]]; then
    dry_run=1
    shift
    if [[ ${1:-} == --profile ]]; then
        profile=${2:-}
        [[ "$profile" == release || "$profile" == release-test ]] || fail "Unknown profile: $profile"
        shift 2
    fi
    if [[ $# == 0 ]]; then set -- "$(scripts/set-version.sh)"; fi
fi
number='(0|[1-9][0-9]*)'
if [[ $# != 1 || ! ${1:-} =~ ^$number\.$number\.$number$ ]]; then
    usage >&2
    exit 2
fi
version="$1"
tag="v$version"
name="ecommander-$version-macos-aarch64"
artifacts="$root/artifacts"
output="$artifacts/$name"
[[ $(uname -s) == Darwin && $(uname -m) == arm64 ]] || fail "Packaging requires macOS on Apple Silicon."
take_lock
scripts/set-version.sh --check
current="$(scripts/set-version.sh)"
if [[ "$repack" == 1 && "$current" != "$version" ]]; then
    fail "Repack requires the checked-out version $current."
fi
if [[ "$(printf '%s\n' "${current%%-*}" "$version" | sort -V | tail -1)" != "$version" ]]; then
    fail "Version $version is older than $current."
fi

if [[ "$dry_run" == 1 ]]; then
    build_package
    echo "Local build only. No GitHub upload."
    exit 0
fi

if [[ "$repack" == 0 ]]; then
    notes="$(awk -v version="$version" '
        $1 == "##" {
            selected = ($2 == version || $2 == "[" version "]")
            if (selected) count++
            next
        }
        selected && (started || /[^[:space:]]/) { print; started = 1 }
        END { if (count != 1 || !started) exit 1 }
    ' CHANGELOG.md)" || fail "Expected one non-empty section for ## $version in CHANGELOG.md."
fi

clean_main
git rev-parse --verify HEAD >/dev/null || fail "Commit the project first."
# Use the push destination even when gh has a different default repository.
url="$(git remote get-url --push --all origin)"
case "$url" in
    git@github.com:*) repo="${url#git@github.com:}" ;;
    https://github.com/*) repo="${url#https://github.com/}" ;;
    ssh://git@github.com/*) repo="${url#ssh://git@github.com/}" ;;
    *) fail "Expected a GitHub SSH or HTTPS URL for origin." ;;
esac
repo="github.com/$(printf '%s' "${repo%.git}" | tr '[:upper:]' '[:lower:]')"
[[ "$repo" == github.com/ebolax/ecommander ]] || fail "Expected origin to point to ebolax/eCommander."
gh auth status --hostname github.com
remote_commit() {
    if [[ "$repack" == 0 ]]; then
        git ls-remote --refs "$url" "refs/tags/$tag" | awk '{print $1}'
        return
    fi
    # Prefer the commit behind an annotated tag, or the lightweight tag itself.
    git ls-remote "$url" "refs/tags/$tag" "refs/tags/$tag^{}" |
        awk '/\^\{\}$/ {peeled=$1; next} {ref=$1} END {print (peeled ? peeled : ref)}'
}
remote_tag="$(remote_commit)"
if [[ "$repack" == 1 ]]; then
    [[ "$remote_tag" == "$(git rev-parse HEAD)" ]] || fail "Remote tag $tag must exist and point to HEAD."
    gh release view "$tag" --repo "$repo" >/dev/null || fail "Cannot access existing release $tag."
elif [[ -n "$remote_tag" ]]; then
    [[ "$current" == "$version" && "$(git rev-parse HEAD)" == "$remote_tag" ]] ||
        fail "Remote tag $tag already exists at another revision."
    if gh release view "$tag" --repo "$repo" >/dev/null; then
        fail "Release $tag already exists."
    fi
fi
if git show-ref --verify --quiet "refs/tags/$tag"; then
    local_ref="refs/tags/$tag"
    if [[ "$repack" == 1 ]]; then local_ref+="^{}"; fi
    [[ "$current" == "$version" && "$(git rev-parse "$local_ref")" == "$(git rev-parse HEAD)" ]] ||
        fail "Local tag $tag already exists at another revision."
fi

# Build from the revision that will be tagged.
if [[ "$current" != "$version" ]]; then
    scripts/set-version.sh "$version"
    scripts/set-version.sh "$version" --check
    git add -- Cargo.toml Cargo.lock
    git diff --cached Cargo.toml
    git commit --only -m "Update to $version" -- Cargo.toml Cargo.lock
    current="$version"
fi
clean_main
commit="$(git rev-parse HEAD)"
build_package
[[ -s "$output/$name.dmg" && -s "$output/$name.zip" ]] || fail "Missing DMG or ZIP."
clean_main
[[ "$(git rev-parse HEAD)" == "$commit" ]] || fail "HEAD changed during packaging."

if [[ "$repack" == 1 ]]; then
    [[ "$(remote_commit)" == "$commit" ]] || fail "Remote tag $tag changed during packaging."
    # Replace one at a time so a failed upload leaves the other format available.
    for ext in dmg zip; do
        gh release upload "$tag" "$output/$name.$ext" --repo "$repo" --clobber
    done
    exit 0
fi

# A retry after a failed push or upload can reuse the same lightweight tag.
if ! git show-ref --verify --quiet "refs/tags/$tag"; then
    git tag "$tag" "$commit"
fi
[[ "$(git rev-parse "refs/tags/$tag")" == "$commit" ]] || fail "Tag $tag changed."
git push --atomic origin "$commit:refs/heads/main" "$commit:refs/tags/$tag"
gh release create "$tag" "$output/$name.dmg" "$output/$name.zip" \
    --repo "$repo" --verify-tag --title "eCommander $tag" --notes-file - --latest <<< "$notes"
