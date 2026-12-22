#!/bin/bash
# Build the four reviewed sibling checkouts or import a directory of local packages.
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
out="$root/src-tauri/macos"
unset CARGO_TARGET_DIR
prepare() {
    local repo=$1 name=$2 digest=$3
    local source="$root/../$repo" archive="$name-macos-arm64.tar.gz"
    local packages="${MACOS_PACKAGES:-}"
    if [[ -z "$packages" ]]; then
        [[ $(uname -m) == arm64 && $(uname -s) == Darwin ]] || exit 1
        (cd "$source" && bash package-macos.sh)
        packages="$source/target/release"
    fi
    tar -tzf "$packages/$archive" >/dev/null
    cp "$packages/$archive" "$out/$archive"
    shasum -a 256 "$out/$archive" | cut -d' ' -f1 > "$out/$digest.sha256"
}
prepare save-urls SaveUrls save
prepare planora Planora planora
prepare remindo Remindo remindo
prepare snapper Snapper snapper
