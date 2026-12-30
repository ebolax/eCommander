#!/usr/bin/env bash
# Exercise real commits, tags and atomic pushes without building or contacting GitHub.
set -euo pipefail
root="$(cd "$(dirname "$0")/../.." && pwd)"
scratch="$(mktemp -d)"
trap 'rm -rf "$scratch"' EXIT
cd "$scratch"
git init --bare -q remote.git
git init -q -b main repo
cd repo
git config user.name test
git config user.email test@example.invalid
git config commit.gpgSign false
git config tag.gpgSign false
git remote add origin "$scratch/remote.git"
mkdir scripts "$scratch/bin"
cp "$root/scripts/release.sh" scripts/
export REAL_GIT="$(command -v git)"
export PATH="$scratch/bin:$PATH"
cat > "$scratch/bin/git" <<'SH'
#!/usr/bin/env bash
if [[ "$*" == "remote get-url --push origin" ]]; then
    echo git@github.com:test/eCommander.git
else
    exec "$REAL_GIT" "$@"
fi
SH
cat > "$scratch/bin/gh" <<'SH'
#!/usr/bin/env bash
case "$*" in
    "auth status --hostname github.com") exit 0 ;;
    "release view "*) [[ -f ../published ]] ;;
    "release create "*) [[ -z ${FAIL_UPLOAD:-} ]] || exit 1; cat > ../notes; echo "$*" > ../published ;;
    *) exit 1 ;;
esac
SH
cat > scripts/set-version.sh <<'SH'
#!/usr/bin/env bash
if [[ $# == 0 ]]; then
    cat Cargo.toml
elif [[ ${2:-} == --check ]]; then
    [[ "$(cat Cargo.toml)" == "$1" && "$(cat Cargo.lock)" == "$1" ]]
else
    echo "$1" > Cargo.toml
    echo "$1" > Cargo.lock
fi
SH
cat > scripts/package-macos.sh <<'SH'
#!/usr/bin/env bash
set -eu
[[ "$*" == "--profile release" ]]
name="ecommander-$(cat Cargo.toml)-macos-aarch64"
mkdir -p "artifacts/macos/$name"
base="artifacts/macos/$name/$name"
git rev-parse HEAD > "$base.zip"
if [[ -z ${SKIP_DMG:-} ]]; then cp "$base.zip" "$base.dmg"; fi
SH
chmod +x scripts/*.sh "$scratch/bin/"*
echo /artifacts/ > .gitignore
scripts/set-version.sh 1.0.0
cat > CHANGELOG.md <<'MD'
## 1.0.10 - 2026-12-30

- A different release.

## 1.0.3

## 1.0.1 - 2026-12-29

### Added

- Keep **Markdown**.

## 1.0.0

- Older notes.
MD
git add scripts .gitignore Cargo.toml Cargo.lock CHANGELOG.md
git commit -qm initial

reject() {
    if scripts/release.sh "$@"; then
        echo "Unexpected success for $*" >&2
        exit 1
    fi
}
reject 1.0.1-beta
reject 0.9.0
reject 1.0.2
reject 1.0.3
scripts/set-version.sh 1.0.0 --check
touch pending
reject 1.0.1
mv pending ../pending
SKIP_DMG=1 reject 1.0.1
[[ ! -e ../published && -z "$(git ls-remote origin)" ]]
commit="$(git rev-parse HEAD)"
scripts/set-version.sh 1.0.1 --check
FAIL_UPLOAD=1 reject 1.0.1
[[ ! -e ../published ]]
[[ "$(git --git-dir=../remote.git rev-parse refs/tags/v1.0.1)" == "$commit" ]]
scripts/release.sh 1.0.1
base=artifacts/macos/ecommander-1.0.1-macos-aarch64/ecommander-1.0.1-macos-aarch64
[[ "$(cat "$base.zip")" == "$commit" ]]
[[ "$(git --git-dir=../remote.git rev-parse refs/heads/main)" == "$commit" ]]
[[ "$(git --git-dir=../remote.git rev-parse refs/tags/v1.0.1)" == "$commit" ]]
[[ "$(cat ../published)" == "release create v1.0.1 $base.dmg $base.zip --repo github.com/test/eCommander --verify-tag --title eCommander v1.0.1 --notes-file - --latest" ]]
printf '### Added\n\n- Keep **Markdown**.\n' | diff - ../notes
reject 1.0.1
echo "Release tests passed."
