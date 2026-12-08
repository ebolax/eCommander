#!/usr/bin/env bash
#
# Builds the macOS release on Apple Silicon and creates an app bundle, app ZIP,
# drag-to-Applications DMG and source ZIP in the versioned output directory:
#   artifacts/macos/ecommander-<version>-macos-aarch64/
#     eCommander.app
#     ecommander-<version>-macos-aarch64.zip
#     ecommander-<version>-macos-aarch64.dmg
#     <version>.zip
#   Contents/Info.plist          bundle id org.ebolax.ecommander, the version from Cargo.toml
#   Contents/MacOS/ecommander    the executable
#   Contents/Resources/          ecommander.icns, README.md, LICENSE, NOTICE,
#                                THIRD-PARTY-LICENSES and VERSION.txt.
# signed ad hoc (`codesign --sign -`), not notarised: Gatekeeper asks once.
#
# Usage:
#   scripts/package-macos.sh                           # the release profile
#   scripts/package-macos.sh --profile release-test    # a test package, built much faster
#
# The version is held by scripts/set-version.sh --check first.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
# shellcheck source=lib/jobs.sh
source "$ROOT/scripts/lib/jobs.sh"
# Sourced before the `cd`, because the lock library resolves this script's own path from $0.
# shellcheck source=lib/lock.sh
source "$ROOT/scripts/lib/lock.sh"
rc_take_lock "$@"
# shellcheck source=lib/package.sh
source "$ROOT/scripts/lib/package.sh"
# shellcheck source=lib/macos-artifacts.sh
source "$ROOT/scripts/lib/macos-artifacts.sh"
cd "$ROOT"

BUNDLE_ID="org.ebolax.ecommander"
# The oldest macOS the binary is built for; Rust's own floor for aarch64-apple-darwin.
MINIMUM_SYSTEM="11.0"

profile=release
usage="usage: scripts/package-macos.sh [--profile release|release-test]"
while [[ $# -gt 0 ]]; do
    case "$1" in
        --profile)
            [[ $# -ge 2 ]] || { echo "$usage" >&2; exit 2; }
            profile="$2"; shift 2
            ;;
        *) echo "$usage" >&2; exit 2 ;;
    esac
done
case "$profile" in release | release-test) ;; *) echo "!! unknown profile '$profile'" >&2; exit 2 ;; esac
TARGET="aarch64-apple-darwin"
for tool in codesign ditto hdiutil python3 git; do
    command -v "$tool" > /dev/null || { echo "!! $tool is missing; package on macOS with developer tools installed" >&2; exit 1; }
done

version="$(rc_package_version "$ROOT")"
# Apple allows at most three integers in both version keys: 1.2.0-beta.1 is 1.2.0 there.
bundle_version="${version%%[-+]*}"
OUT="$ROOT/artifacts/macos"
STAGE="$OUT/ecommander-$version-macos-aarch64"
APP="$STAGE/eCommander.app"
echo "==> packaging eCommander $version for $TARGET (profile: $profile, jobs: $JOBS)"

# The commit and the time of the build. The bundle is a folder written in place, so its own
# VERSION.txt is what the guard reads: one version never names two builds.
rc_package_commit_now="$(rc_package_commit)"
rc_package_guard_text "$STAGE/eCommander.app/Contents/Resources/VERSION.txt" "$rc_package_commit_now" || exit 1
RC_BUILD_COMMIT="$rc_package_commit_now"
RC_BUILD_TIME="$(date -u +%Y-%m-%dT%H:%M:%SZ)"
export RC_BUILD_COMMIT RC_BUILD_TIME

echo "==> building ecommander"
CARGO_BUILD_JOBS="$JOBS" cargo build --locked --profile "$profile" --target "$TARGET" \
    -j "$JOBS" -p ecommander

binary="${CARGO_TARGET_DIR:-$ROOT/target}/$TARGET/$profile/ecommander"
[[ -f "$binary" ]] || { echo "!! the build left no $binary" >&2; exit 1; }

echo "==> assembling $APP"
rm -rf "$STAGE"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
install -m 755 "$binary" "$APP/Contents/MacOS/ecommander"
rc_package_payload "$APP/Contents/Resources" "$version" "$TARGET" "$profile"
# The brand icon lives beside the crate's resources.
python3 -I "$ROOT/scripts/lib/icns.py" "$APP/Contents/Resources/ecommander.icns" \
    crates/rcommander/resources/brand/eCommander-icon.png
cat > "$APP/Contents/Info.plist" << PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleDevelopmentRegion</key>
    <string>en</string>
    <key>CFBundleDisplayName</key>
    <string>eCommander</string>
    <key>CFBundleExecutable</key>
    <string>ecommander</string>
    <key>CFBundleIconFile</key>
    <string>ecommander</string>
    <key>CFBundleIdentifier</key>
    <string>$BUNDLE_ID</string>
    <key>CFBundleInfoDictionaryVersion</key>
    <string>6.0</string>
    <key>CFBundleName</key>
    <string>eCommander</string>
    <key>CFBundlePackageType</key>
    <string>APPL</string>
    <key>CFBundleShortVersionString</key>
    <string>$bundle_version</string>
    <key>CFBundleVersion</key>
    <string>$bundle_version</string>
    <key>LSApplicationCategoryType</key>
    <string>public.app-category.utilities</string>
    <key>LSMinimumSystemVersion</key>
    <string>$MINIMUM_SYSTEM</string>
    <key>NSHighResolutionCapable</key>
    <true/>
</dict>
</plist>
PLIST
if command -v plutil > /dev/null; then
    plutil -lint "$APP/Contents/Info.plist"
fi

echo "==> signing ad hoc"
codesign --force --deep --sign - "$APP"
codesign --verify --deep --strict "$APP"

rc_macos_artifacts "$ROOT" "$APP" "$STAGE" "$version"

echo "==> done"
ls -la "$STAGE"
