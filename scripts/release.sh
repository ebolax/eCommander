#!/usr/bin/env bash
# Publish a stable macOS release from a clean main checkout.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."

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

number='(0|[1-9][0-9]*)'
if [[ $# != 1 || ! ${1:-} =~ ^$number\.$number\.$number$ ]]; then
    echo "usage: scripts/release.sh X.Y.Z" >&2
    exit 2
fi
version="$1"
tag="v$version"
clean_main
current="$(scripts/set-version.sh)"
if [[ "$(printf '%s\n' "$current" "$version" | sort -V | tail -1)" != "$version" ]]; then
    fail "Version $version is older than $current."
fi

# Keep Markdown subheadings, but omit the version heading and surrounding blank lines.
notes="$(awk -v version="$version" '
    $1 == "##" {
        selected = ($2 == version)
        if (selected) count++
        next
    }
    selected && (started || /[^[:space:]]/) { print; started = 1 }
    END { if (count != 1 || !started) exit 1 }
' CHANGELOG.md)" || fail "Expected one non-empty section for ## $version in CHANGELOG.md."

# Use the push destination even when gh has a different default repository.
url="$(git remote get-url --push origin)"
case "$url" in
    git@github.com:*) repo="${url#git@github.com:}" ;;
    https://github.com/*) repo="${url#https://github.com/}" ;;
    ssh://git@github.com/*) repo="${url#ssh://git@github.com/}" ;;
    *) fail "Expected a GitHub SSH or HTTPS URL for origin." ;;
esac
repo="github.com/${repo%.git}"
gh auth status --hostname github.com
remote_tag="$(git ls-remote --refs origin "refs/tags/$tag")"
if [[ -n "$remote_tag" ]]; then
    [[ "$current" == "$version" && "${remote_tag%%[[:space:]]*}" == "$(git rev-parse HEAD)" ]] ||
        fail "Remote tag $tag already exists at another revision."
    if gh release view "$tag" --repo "$repo" >/dev/null; then
        fail "Release $tag already exists."
    fi
fi
if git show-ref --verify --quiet "refs/tags/$tag"; then
    [[ "$current" == "$version" && "$(git rev-parse "refs/tags/$tag")" == "$(git rev-parse HEAD)" ]] ||
        fail "Local tag $tag already exists at another revision."
fi

# Commit first so the package records the exact revision we will tag.
if [[ "$current" != "$version" ]]; then
    scripts/set-version.sh "$version"
    scripts/set-version.sh "$version" --check
    git add -- Cargo.toml Cargo.lock
    git diff --cached Cargo.toml
    git commit --only -m "Update to $version" -- Cargo.toml Cargo.lock
fi
clean_main
commit="$(git rev-parse HEAD)"
scripts/package-macos.sh --profile release
name="ecommander-$version-macos-aarch64"
stage="artifacts/macos/$name"
[[ -s "$stage/$name.dmg" && -s "$stage/$name.zip" ]] || fail "Missing DMG or ZIP."
clean_main
[[ "$(git rev-parse HEAD)" == "$commit" ]] || fail "HEAD changed during packaging."

# A retry after a failed push or upload can reuse the same lightweight tag.
if ! git show-ref --verify --quiet "refs/tags/$tag"; then
    git tag "$tag" "$commit"
fi
[[ "$(git rev-parse "refs/tags/$tag")" == "$commit" ]] || fail "Tag $tag changed."
git push --atomic origin "$commit:refs/heads/main" "$commit:refs/tags/$tag"
gh release create "$tag" "$stage/$name.dmg" "$stage/$name.zip" \
    --repo "$repo" --verify-tag --title "eCommander $tag" --notes-file - --latest <<< "$notes"
