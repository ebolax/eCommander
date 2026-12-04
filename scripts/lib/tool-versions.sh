# shellcheck shell=bash
#
# The development tools' versions, one source each. Rust is rust-toolchain.toml's `channel`; the
# rest are pinned here. A GitHub workflow cannot source this file where an action takes the
# version as a literal (`tool: nextest@...`), so `.github/actions/rust-tests-cache/action.yml`
# holds the same number and points here (RC-110-33).
#
# Pinned for platforms this fork does not build for went with them: cargo-xwin (the Windows
# cross-build), wasm-tools (the plugin guest), komac (winget) and nfpm (deb and rpm).
#
#   source "$ROOT/scripts/lib/tool-versions.sh"
#   echo "$RC_NEXTEST_VERSION"
#   rc_rust_version "$ROOT"          # 1.100.0
#   rc_user_tools_path               # ~/.local/bin in front of PATH, unless it leads it

# shellcheck disable=SC2034  # read by the scripts that source this file
RC_NEXTEST_VERSION="0.9.152"
# shellcheck disable=SC2034
RC_SHELLCHECK_VERSION="0.11.0"
# shellcheck disable=SC2034
RC_SHELLCHECK_SHA256="8c3be12b05d5c177a04c29e3c78ce89ac86f1595681cab149b65b97c4e227198"
# gitleaks: the secret scan of a preflight; pinned for the CI download. A local install may be
# any recent one.
# shellcheck disable=SC2034
RC_GITLEAKS_VERSION="8.30.1"
# shellcheck disable=SC2034
RC_GITLEAKS_SHA256="551f6fc83ea457d62a0d98237cbad105af8d557003051f41f3e7ca7b3f2470eb"
# Fuzzing (RC-080-72): cargo-fuzz needs a nightly for libFuzzer's sanitizer flags, pinned by date
# so a finding reproduces; the main workspace stays on rust-toolchain.toml's stable.
# shellcheck disable=SC2034
RC_FUZZ_NIGHTLY="nightly-2026-10-01"
# shellcheck disable=SC2034
RC_CARGO_FUZZ_VERSION="0.13.2"

# The Rust toolchain checkout $1 pins: rust-toolchain.toml's `channel`.
rc_rust_version() {
    sed -n 's/^channel = "\(.*\)"$/\1/p' "$1/rust-toolchain.toml" | head -n 1
}

# Puts ~/.local/bin in front of PATH unless it is on it already: the pinned tools a user installs
# (docs/development.md: shellcheck through uv) sit there, and a shell started without the profile
# lacks it - check.sh then finds an older system shellcheck and fails `shellcheck-version`
# (0.10.0, 2026-10-30). The one place for it: check.sh and release-start.sh both call this.
rc_user_tools_path() {
    [[ -n "${HOME:-}" ]] || return 0
    # In front even when it is on PATH already: behind /usr/bin the system's tool still wins.
    case "$PATH" in
        "$HOME/.local/bin:"*) ;;
        *) export PATH="$HOME/.local/bin:$PATH" ;;
    esac
}
