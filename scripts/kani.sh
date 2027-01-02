#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Kani proof harnesses (`#[cfg(kani)] #[kani::proof]`) of the content formats (soundpack): the field
# reader never panics and keeps its bounds, and the incremental CRC-32 equals the one-shot CRC, on
# any input within the harness's size. Tool version: docs/static-analysis.md (Kani 0.68.0).
# The run is recorded with `engkani record` in model/generated/kani/results.json (committed): the
# engineering model counts a harness as proof only with a current, passing, non-vacuous recorded run.
#
#   scripts/kani.sh           run every crate's harnesses and rewrite the committed record
#   scripts/kani.sh --check   run them and fail when the committed record differs from this run; writes nothing here
#   scripts/kani.sh --fits    run nothing: fail when a crate has changed since its record (before a commit; lint.sh)
set -euo pipefail
cd "$(dirname "$0")/.."
CRATES=(crates/soundpack)
committed=model/generated/kani/results.json
# The sum of a crate's sources as engkani records it: every Cargo.toml, Cargo.lock and .rs file with its own sum.
source_sum() (
    cd "$1"
    find . \( -name target -o -name '.?*' \) -prune -o -type f \( -name '*.rs' -o -name Cargo.toml -o -name Cargo.lock \) \
        -printf '%P\n' | LC_ALL=C sort | while read -r f; do
        printf '%s\0%s\n' "$f" "$(sha256sum <"$f" | cut -c1-64)"
    done | sha256sum | cut -c1-64
)
if [ "${1:-}" = --fits ]; then
    for c in "${CRATES[@]}"; do
        sums=$(jq -r --arg d "../$c" '.harnesses[] | select(.crateDir == $d) | .sourceSha256' "$committed" | sort -u)
        if [ "$sums" != "$(source_sum "$c")" ]; then
            echo "kani: $c has changed since its record; run scripts/kani.sh and commit $committed" >&2
            exit 1
        fi
    done
    echo "kani: the record fits the sources of ${#CRATES[@]} crate(s)"
    exit 0
fi
# The number of checks depends on it (397 or 376 for one harness), and the record holds that number.
export CARGO_INCREMENTAL=0
work=$(mktemp -d); trap 'rm -rf "$work"' EXIT
results=$committed
[ "${1:-}" != --check ] || results=$work/results.json
for c in "${CRATES[@]}"; do
    echo "== cargo kani $c"
    # a failing harness still writes its row; engkani exits 1 for it below
    (cd "$c" && nice cargo kani) >"$work/log" 2>&1 || true
    tail -n 3 "$work/log"
    engkani record --model model/engmod.yml --crate "$c" --log "$work/log" --results "$results"
done
if [ "${1:-}" = --check ] && ! diff -u "$committed" "$results"; then
    echo "kani: $committed is not the record of this run; run scripts/kani.sh and commit it" >&2
    exit 1
fi
