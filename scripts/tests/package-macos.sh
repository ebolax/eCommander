#!/usr/bin/env bash
#
# scripts/package-macos.sh without a compiler (RC-100-44): a copy of the repository in a scratch
# folder, with stand-ins on PATH for `cargo` (writes a fake executable where the build would
# leave it) and `codesign` (notes its calls). The staged bundle is what is read back: the layout
# of eCommander.app, the executable bit, Info.plist with the bundle id and the version (a
# pre-release cut to its three numbers), the icon, VERSION.txt, and the ad hoc signature over the
# bundle. Also an unknown profile and an unknown switch.
#
# Requires macOS ditto; cargo, codesign and hdiutil use stand-ins.
#
#   scripts/tests/package-macos.sh
# shellcheck disable=SC2016,SC2034  # the conditions are single-quoted on purpose: expect_true
# evaluates them, and reads the variables they name
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
SCRATCH="$(mktemp -d)"
trap 'rm -rf "$SCRATCH"' EXIT
TREE="$SCRATCH/repo"
BIN="$SCRATCH/bin"
CODESIGN_LOG="$SCRATCH/codesign.log"

# shellcheck source=lib/expect.sh
source "$ROOT/scripts/tests/lib/expect.sh"

mkdir -p "$TREE/scripts/lib" "$TREE/crates/rcommander/resources/brand" \
    "$TREE/crates/rcommander/resources/licenses" "$BIN"
cp "$ROOT/scripts/package-macos.sh" "$TREE/scripts/"
cp "$ROOT/scripts/lib/jobs.sh" "$ROOT/scripts/lib/lock.sh" "$ROOT/scripts/lib/package.sh" \
    "$ROOT/scripts/lib/workspace-version.sh" "$ROOT/scripts/lib/icns.py" \
    "$ROOT/scripts/lib/macos-artifacts.sh" "$ROOT/scripts/lib/source-archive.py" "$TREE/scripts/lib/"
printf '%s\n' '#!/usr/bin/env bash' 'exit 0' > "$TREE/scripts/set-version.sh"
printf '%s\n' '[workspace]' '' '[workspace.package]' 'version = "1.2.3-beta.1"' > "$TREE/Cargo.toml"
printf '%s\n' '/artifacts/' '/target/' > "$TREE/.gitignore"
printf 'readme\n' > "$TREE/README.md"
printf 'licence\n' > "$TREE/LICENSE"
printf 'notice\n' > "$TREE/NOTICE"
printf 'texts\n' > "$TREE/crates/rcommander/resources/licenses/THIRD-PARTY-LICENSES"

printf 'unrar licence\n' > "$TREE/crates/rcommander/resources/licenses/unrar-rs-LICENSE"

# A PNG of $2 x $2 pixels as far as a reader of its header can tell, into $1.
python3 -I - "$TREE/crates/rcommander/resources/brand/eCommander-icon.png" << 'PY'
import struct
import sys


def png(size):
    return (
        b"\x89PNG\r\n\x1a\n"
        + struct.pack(">I", 13)
        + b"IHDR"
        + struct.pack(">II", size, size)
        + b"\x08\x06\x00\x00\x00rest"
    )


with open(sys.argv[1], "wb") as handle:
    handle.write(png(512))
PY

# The stand-in: cargo leaves an executable where `cargo build --target T --profile P` would.
cat > "$BIN/cargo" << 'SH'
#!/usr/bin/env bash
target="" profile=""
while [[ $# -gt 0 ]]; do
    case "$1" in
        --target) target="$2"; shift 2 ;;
        --profile) profile="$2"; shift 2 ;;
        *) shift ;;
    esac
done
mkdir -p "target/$target/$profile"
printf '#!/bin/sh\necho fake ecommander\n' > "target/$target/$profile/ecommander"
chmod 755 "target/$target/$profile/ecommander"
SH
printf '%s\n' '#!/usr/bin/env bash' 'echo "$*" >> "$RC_FAKE_CODESIGN_LOG"' > "$BIN/codesign"
cat > "$BIN/hdiutil" << 'SH'
#!/usr/bin/env bash
set -euo pipefail
if [[ "$1" == verify ]]; then
    [[ -s "$2" ]]
    exit
fi
[[ "${RC_FAKE_DMG_FAIL:-0}" != 1 ]] || exit 1
src="" dest=""
while [[ $# -gt 0 ]]; do
    case "$1" in
        -srcfolder) src="$2"; shift 2 ;;
        -o) dest="$2"; shift 2 ;;
        *) shift ;;
    esac
done
[[ -x "$src/eCommander.app/Contents/MacOS/ecommander" ]]
[[ "$(readlink "$src/Applications")" == /Applications ]]
[[ "$(find "$src" -mindepth 1 -maxdepth 1 | wc -l | tr -d ' ')" == 2 ]]
printf 'verified drag-to-Applications layout\n' > "$dest"
SH
chmod +x "$TREE"/scripts/*.sh "$BIN"/*
git -C "$TREE" init -q
git -C "$TREE" add -A
git -C "$TREE" -c user.name=test -c user.email=test@example.invalid commit -qm tree
STAGE="$TREE/artifacts/macos/ecommander-1.2.3-beta.1-macos-aarch64"
APP="$STAGE/eCommander.app"
CONTENTS="eCommander.app/Contents"

package() {
    run_status env PATH="$BIN:$PATH" RC_NO_LOCK=1 RC_MIN_FREE_MB=0 RC_NO_SCCACHE=1 \
        RC_FAKE_CODESIGN_LOG="$CODESIGN_LOG" "$TREE/scripts/package-macos.sh" "$@"
}

# What the bundle holds: one line per file, `<path under the stage> <mode in octal>`.
stage_listing() {
    (cd "$STAGE" && find . -type f -print0 | xargs -0 stat -f '%N %Sp') | sed 's|^\./||'
}
stage_member() {
    cat "$STAGE/$1"
}

package
expect_status "the bundle is staged" 0
expect_true "under the folder of its version" '[[ -d "$STAGE" ]]'
listing="$(stage_listing)"
expect_true "the executable is in Contents/MacOS, executable" \
    'grep -qx "$CONTENTS/MacOS/ecommander -rwxr-xr-x" <<< "$listing"'
for member in Info.plist Resources/README.md Resources/LICENSE Resources/NOTICE \
    Resources/THIRD-PARTY-LICENSES Resources/VERSION.txt Resources/ecommander.icns; do
    expect_true "eCommander.app holds Contents/$member" 'grep -q "^$CONTENTS/$member " <<< "$listing"'
done
for archive in ecommander-1.2.3-beta.1-macos-aarch64.zip ecommander-1.2.3-beta.1-macos-aarch64.dmg 1.2.3-beta.1.zip; do
    expect_true "release contains $archive" '[[ -s "$STAGE/$archive" ]]'
done
if python3 -I - "$STAGE" << 'PYTEST'
import stat
import sys
import zipfile
from pathlib import Path
stage = Path(sys.argv[1])
with zipfile.ZipFile(stage / "ecommander-1.2.3-beta.1-macos-aarch64.zip") as archive:
    executable = archive.getinfo("eCommander.app/Contents/MacOS/ecommander")
    assert executable.external_attr >> 16 & stat.S_IXUSR
with zipfile.ZipFile(stage / "1.2.3-beta.1.zip") as archive:
    assert archive.read("eCommander-1.2.3-beta.1/README.md") == b"readme\n"
    assert all("/artifacts/" not in name for name in archive.namelist())
PYTEST
then
    ok "app ZIP preserves executable permissions and source ZIP contains source"
else
    fail "release ZIP contents"
fi
expect_true "no plugin folder comes back" '! grep -q "Resources/plugins/" <<< "$listing"'

plist="$(stage_member "$CONTENTS/Info.plist")"
expect_true "Info.plist names the bundle id" \
    'grep -A1 CFBundleIdentifier <<< "$plist" | grep -q "<string>org.ebolax.ecommander</string>"'
expect_true "and the executable" \
    'grep -A1 CFBundleExecutable <<< "$plist" | grep -q "<string>ecommander</string>"'
expect_true "and the version without its pre-release part" \
    'grep -A1 CFBundleShortVersionString <<< "$plist" | grep -q "<string>1.2.3</string>"'
expect_true "in both version keys" \
    'grep -A1 "<key>CFBundleVersion</key>" <<< "$plist" | grep -q "<string>1.2.3</string>"'
if python3 -I -c 'import plistlib, sys; plistlib.loads(sys.stdin.buffer.read())' <<< "$plist"; then
    ok "Info.plist is a property list"
else
    fail "Info.plist is a property list" "$plist"
fi

version_txt="$(stage_member "$CONTENTS/Resources/VERSION.txt")"
expect_true "VERSION.txt names the full version, the commit and the target" \
    'grep -qx "eCommander 1.2.3-beta.1" <<< "$version_txt" && grep -q "^commit [0-9a-f]\{8\}$" <<< "$version_txt" && grep -q "target aarch64-apple-darwin, profile release" <<< "$version_txt"'
stage_member "$CONTENTS/Resources/ecommander.icns" > "$SCRATCH/icon.icns"
expect "the icon is an icns file" "icns" "$(head -c 4 "$SCRATCH/icon.icns")"
expect_true "the bundle is signed ad hoc and verified" \
    'grep -qx -- "--force --deep --sign - $APP" "$CODESIGN_LOG" && grep -q -- "--verify --deep --strict" "$CODESIGN_LOG"'

package
expect_status "the same commit packs again" 0

package --profile release-test
expect_status "the test profile packs too" 0

run_status env PATH="$BIN:$PATH" RC_NO_LOCK=1 RC_MIN_FREE_MB=0 RC_NO_SCCACHE=1 \
    RC_FAKE_CODESIGN_LOG="$CODESIGN_LOG" RC_FAKE_DMG_FAIL=1 "$TREE/scripts/package-macos.sh"
expect_status "disk image failure stops packaging" 1
expect_true "failed archives are not published and temporary staging is removed" \
    '[[ "$(find "$STAGE" -mindepth 1 -maxdepth 1 | wc -l | tr -d " ")" == 1 ]]'

package --profile nowhere
expect_status "an unknown profile is refused" 2

package --arch x86_64
expect_status "an arch is no longer a choice: the one target is Apple Silicon" 2

finish_tests package-macos
