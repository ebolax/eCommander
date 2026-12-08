# shellcheck shell=bash
# Build all distributable archives in private staging and publish them after every tool succeeds.
rc_macos_artifacts() (
    set -euo pipefail
    local root="$1" app="$2" stage="$3" version="$4" name work image_root
    name="ecommander-$version-macos-aarch64"
    work="$(mktemp -d "$stage/.archives.XXXXXX")"
    trap 'rm -rf "$work"' EXIT

    echo "==> creating $name.zip"
    ditto -c -k --sequesterRsrc --keepParent "$app" "$work/$name.zip"

    echo "==> creating drag-to-Applications disk image"
    image_root="$work/image"
    mkdir -p "$image_root"
    ditto "$app" "$image_root/eCommander.app"
    ln -s /Applications "$image_root/Applications"
    codesign --verify --deep --strict "$image_root/eCommander.app"
    hdiutil create -volname "eCommander $version" -srcfolder "$image_root" \
        -fs HFS+ -format UDZO -o "$work/$name.dmg"
    hdiutil verify "$work/$name.dmg"

    echo "==> creating $version.zip source archive"
    python3 -I "$root/scripts/lib/source-archive.py" "$root" "$work/$version.zip" "$version"

    for archive in "$name.zip" "$name.dmg" "$version.zip"; do
        mv -f "$work/$archive" "$stage/$archive"
    done
)
