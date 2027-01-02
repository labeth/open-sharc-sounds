#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
# The tests of the sound library, for CI and for a workstation (ADR-SND-CI-LIBRARY).
#
#   scripts/library-tests.sh           every sound
#   scripts/library-tests.sh part K N OUT       part K of N of every sound; its results go to OUT
#   scripts/library-tests.sh finish N OUT...    the tests that need several sounds, and the check that nothing
#                                               is missing in the N parts (library/test/parts.py)
#   scripts/library-tests.sh BASE      the sounds that the changes since the commit BASE can affect;
#                                      every sound if BASE is not in the history
#
# Each sound is also built by soundc and measured on the simulated DSP, and the modules that play an
# item of the user's library play on the simulated unit. A test whose tool is missing fails
# (library/test/needs.py).
#
# Needs git, gcc, cmake, cargo, python3 with mido, numpy and scipy (or with pip, which then installs
# them in target/), and the sibling repositories of scripts/unit-tools.sh next to this one. Writes nothing in
# the siblings. Environment:
#   FAUST, FAUST_SIR   Faust with the SIR backend, used as it is (FAUST_LIBS: its libraries); without
#                      them it is built from the toolchain's sources when these have changed
#   LIBRARY_FAUST      the directory of that build, default target/faust-sir of this repository
#   SOUNDC             the module compiler, used as it is; without it the one of this checkout is built
#   DSP_RENDER, ENGINE_LDR   dsp-render and the engine image, used as they are; without them
#                      scripts/unit-tools.sh builds both
#   LIBRARY_UNIT       the directory of that build, default target/unit-tools
set -euo pipefail
cd "$(dirname "$0")/.."
root=$PWD
toolchain=$(cd ../open-sharc-toolchain && pwd)
out=$(mktemp -d)
trap 'rm -rf "$out"' EXIT

divided=()
case "${1:-}" in
    part) divided=(run "${@:2}") ;;
    finish) divided=("$@") ;;
esac
base=()
if [ $# -gt 0 ] && [ ${#divided[@]} -eq 0 ]; then
    if git cat-file -e "$1^{commit}" 2>/dev/null; then
        base=("$1")
    else
        echo "library tests: no commit '$1' to compare with, so every sound"
    fi
fi
python3 library/test/changed.py "${base[@]}" > "$out/sounds"
if [ ! -s "$out/sounds" ]; then
    echo "library tests: this change affects no sound"
    exit 0
fi
cut -f1 "$out/sounds" | sort | uniq -c

if [ -z "${FAUST:-}" ] && [ -z "${FAUST_SIR:-}" ]; then
    faust=${LIBRARY_FAUST:-$root/target/faust-sir}
    sources=$(git -C "$toolchain" rev-parse HEAD:tools/faust-sir)
    if [ "$(cat "$faust/sources" 2>/dev/null)" != "$sources" ]; then
        "$toolchain/tools/faust-sir/build.sh" "$faust"
        echo "$sources" > "$faust/sources"
    fi
    FAUST=$faust/bin/faust FAUST_SIR=$faust/bin/faust-sir FAUST_LIBS=$faust/share/faust
elif [ -z "${FAUST:-}" ] || [ -z "${FAUST_SIR:-}" ]; then
    echo "library tests: set both FAUST and FAUST_SIR, or neither" >&2
    exit 2
fi
export FAUST FAUST_SIR FAUST_LIBS=${FAUST_LIBS:-$(dirname "$FAUST")/../share/faust}
export FAUST_C=$FAUST FAUST_LIB=$FAUST_LIBS
echo "library tests: Faust is $FAUST"

packages=$root/target/library-python
export PYTHONPATH=$packages
# A name from each: a cache can leave empty folders behind, and Python imports an empty folder without an error.
if ! python3 -c 'from mido import Message; from numpy import zeros; from scipy.signal import lfilter' 2>/dev/null; then
    python3 -m pip install --quiet --upgrade --target "$packages" --requirement library/test/requirements.txt
fi

if [ -z "${SOUNDC:-}" ]; then
    cargo build --release -p soundc
    SOUNDC=${CARGO_TARGET_DIR:-$root/target}/release/soundc
fi
if [ -z "${DSP_RENDER:-}" ] && [ -z "${ENGINE_LDR:-}" ]; then
    unit=${LIBRARY_UNIT:-$root/target/unit-tools}
    scripts/unit-tools.sh "$unit"
    DSP_RENDER=$unit/dsp-render ENGINE_LDR=$unit/engine.ldr
elif [ -z "${DSP_RENDER:-}" ] || [ -z "${ENGINE_LDR:-}" ]; then
    echo "library tests: set both DSP_RENDER and ENGINE_LDR, or neither" >&2
    exit 2
fi
export SOUNDC DSP_RENDER ENGINE_LDR LIBRARY_SHARC=1 TESTS_REQUIRE_TOOLS=1

if [ ${#divided[@]} -gt 0 ]; then
    python3 library/test/parts.py "${divided[@]}"
    exit
fi

failed=()
echo "== memory accesses"
mapfile -t all < <(cut -f2 "$out/sounds" | sort -u)
python3 library/test/proven.py "${all[@]}" || failed+=("memory accesses")
mapfile -t suites < <(cut -f1 "$out/sounds" | sort -u)
for suite in "${suites[@]}"; do
    echo "== $suite"
    LIBRARY_PATHS=$(awk -F '\t' -v suite="$suite" '$1 == suite { print $2 }' "$out/sounds")
    export LIBRARY_PATHS
    python3 -m unittest discover "$suite" || failed+=("$suite")
done
if [ ${#failed[@]} -gt 0 ]; then
    echo "library tests: failed in ${failed[*]}"
    exit 1
fi
