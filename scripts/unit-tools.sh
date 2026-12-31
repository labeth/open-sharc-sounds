#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
# Builds what the library's tests need to play a sound on the simulated unit: the engine image of
# open-helixlt-firmware, and dsp-render, which runs it on two simulated DSPs.
#
#   scripts/unit-tools.sh DIR          DIR/dsp-render, DIR/engine.ldr and DIR/engine.map, unless
#                                      they are there and built from the sources as they are now
#   scripts/unit-tools.sh --sources    what they are built from, one line each (the key of CI's cache)
#
# Needs git, cargo, python3 and the sibling repositories open-helixlt-firmware, open-helix-sim,
# open-helixlt-sdk, open-sharc-toolchain and open-sharc-sim next to this one. Writes nothing in the
# siblings.
set -euo pipefail
cd "$(dirname "$0")/.."
root=$PWD
beside=$(cd .. && pwd)

# The commit of each source and, if files are changed, a sum of the changes.
sources() {
    local repo path
    while read -r repo path; do
        echo "$(basename "$repo") $path $(git -C "$repo" rev-parse "HEAD:$path")" \
            "$(git -C "$repo" diff HEAD -- "$path" | sha256sum | cut -c1-12)"
    done <<EOF
$root scripts/unit-tools.sh
$root crates/soundpack
$root Cargo.toml
$beside/open-helixlt-firmware dsp
$beside/open-helix-sim crates
$beside/open-helixlt-sdk crates
$beside/open-sharc-toolchain crates
EOF
}

if [ "${1:-}" = --sources ]; then
    sources
    exit 0
fi
[ $# -eq 1 ] || { echo "usage: scripts/unit-tools.sh DIR | --sources" >&2; exit 2; }
mkdir -p "$1"
out=$(cd "$1" && pwd)
now=$(sources)
if [ "$(cat "$out/sources" 2>/dev/null)" = "$now" ] \
    && [ -f "$out/dsp-render" ] && [ -f "$out/engine.ldr" ] && [ -f "$out/engine.map" ]; then
    exit 0
fi
rm -f "$out/sources"
export CARGO_TARGET_DIR=$out/build
cargo build --release --locked --manifest-path "$beside/open-sharc-toolchain/Cargo.toml" -p sharc-cc -p sharc-binutils
cargo build --release --locked --manifest-path "$beside/open-helixlt-firmware/dsp/Cargo.toml" -p dsp-render
SHARC_TOOLCHAIN_BIN=$out/build/release SHARC_TOOLCHAIN_SRC=$beside/open-sharc-toolchain \
    HELIXLT_SDK=$beside/open-helixlt-sdk SOUND_MODULE_ABI=$root/crates/soundpack/abi \
    OUT_DIR=$out/image "$beside/open-helixlt-firmware/dsp/build.sh"
cp "$out/image/engine.ldr" "$out/image/engine.map" "$out/build/release/dsp-render" "$out"
echo "$now" > "$out/sources"
