#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# ENGMODEL-OWNER-UNIT: FU-SND-POLICY
# Runs a command as the complete run of one commit, so that its result counts for that commit.
#
#   scripts/clean-run.sh [--allow NAME REASON]... BUILD LOG COMMAND...
#
# Cargo tells two checkouts apart by the times of their files: with one build directory for both, the
# tests of the second may run the code of the first. So BUILD becomes CARGO_TARGET_DIR, and it has to be
# new or left by a run of the same sources: the checkout of the current directory and its neighbours
# (../open-*, whose crates are built too), each with its commit and its real path. All of them hold
# nothing but their commits; --allow lets the neighbour NAME have changes, for a REASON that the log
# keeps. A neighbour that is a link leads to a detached commit or to main, not to another branch; the
# links beside its real place count too. A source with a scripts/first-commit has to pass its history check. A run
# fails if any source is another one when it ends. BUILD and LOG belong outside the checkout or where git
# ignores them.
#
# LOG begins with the sources and with the checksums of the tools that the environment names; it ends
# with "passed COMMIT" or "failed COMMIT".
set -euo pipefail
shopt -s nullglob inherit_errexit
# TRLC-LINKS: REQ-SND-089
refuse() {
    echo "clean-run: $1" >&2
    exit 2
}

# The name under which each source stands beside the others, and its real path. A source that is a link brings the links
# beside its real place with it, because its own steps can go through them.
# TRLC-LINKS: REQ-SND-089, REQ-SND-129
places() {
    local d real name next
    echo "checkout $root"
    for d in "$root"/../open-*; do
        real=$(realpath "$d")
        [ "$real" != "$root" ] || continue
        name=$(basename "$d")
        echo "$name $real"
        [ -L "$d" ] || continue
        for next in "$(dirname "$real")"/open-*; do
            [ ! -L "$next" ] || echo "$name>$(basename "$next") $(realpath "$next")"
        done
    done
}

# What a checkout holds beside its commit: empty, or a checksum of it.
# TRLC-LINKS: REQ-SND-089
changes() {
    [ -n "$(git -C "$1" status --porcelain)" ] || return 0
    (cd "$1" && git diff --binary HEAD && git ls-files -oz --exclude-standard | xargs -0r sha256sum) |
        sha256sum | cut -d' ' -f1
}

# One line for each source: its name, path, commit and changes.
# TRLC-LINKS: REQ-SND-089
sources() {
    local all name place at more
    all=$(places)
    while read -r name place; do
        at=$(git -C "$place" rev-parse HEAD)
        more=$(changes "$place")
        echo "$name: $place $at${more:+ with changes $more}"
    done <<< "$all"
}

# TRLC-LINKS: REQ-SND-089
refuse_changes() {
    local line name
    while read -r line; do
        name=${line%%:*}
        case $line in
        *" with changes "*) [ -n "${allowed[$name]:-}" ] || refuse "$name holds changes that are not in its commit" ;;
        esac
    done <<< "$from"
}

# A source that knows where its history begins has to stand on it.
# TRLC-LINKS: REQ-SND-128
refuse_histories() {
    local name place _ told
    while read -r name place _; do
        if [ ! -e "$place/scripts/first-commit" ]; then
            [ ! -e "$place/scripts/history-check.sh" ] || echo "$name history: not checked, no scripts/first-commit yet"
            continue
        fi
        told=$(bash "$place/scripts/history-check.sh" 2>&1) || refuse "${name%:} does not stand on its history: $told"
        echo "$name $told"
    done <<< "$from"
}

# A link leads to a fixed commit: a detached one, or main. The commit of any other branch can move.
# TRLC-LINKS: REQ-SND-129
refuse_moving() {
    local name place branch real
    real=$(realpath "$root/..")
    while read -r name place _; do
        [ "$(dirname "$place")" != "$real" ] || continue
        branch=$(git -C "$place" branch --show-current)
        case $branch in "" | main) ;; *) refuse "${name%:} leads to $place, which is on the branch $branch" ;; esac
    done <<< "$from"
}

# TRLC-LINKS: REQ-SND-089
tools() {
    local name
    for name in SOUNDC DSP_RENDER ENGINE_LDR FAUST FAUST_SIR; do
        [ -z "${!name:-}" ] || echo "$name: $(sha256sum "${!name}")"
    done
}

# All of the work, in a function: bash has then read this whole file before it begins, so that a run ends as it
# began although somebody replaces the file meanwhile.
# TRLC-LINKS: REQ-SND-089
main() {
    declare -A allowed=()
    while [ "${1:-}" = --allow ]; do
        allowed[$2]=$3
        shift 3
    done
    [ $# -ge 3 ] || { sed -n '4,19s/^# \?//p' "$0" >&2; exit 2; }
    mkdir -p "$(dirname "$2")"
    log=$(realpath "$2")
    root=$(git rev-parse --show-toplevel)
    commit=$(git rev-parse HEAD)

    [ -z "${allowed[checkout]:-}" ] || refuse "the checkout itself can hold no changes"
    from=$(sources)
    refuse_changes
    refuse_moving
    histories=$(refuse_histories)
    if [ -e "$1" ] && [ "$(cat "$1/built-from" 2>/dev/null)" != "$from" ]; then
        refuse "$1 was not left by a run of these sources"
    fi
    mkdir -p "$1"
    CARGO_TARGET_DIR=$(realpath "$1")
    export CARGO_TARGET_DIR
    echo "$from" > "$CARGO_TARGET_DIR/built-from"
    shift 2
    {
        echo "$from"
        [ -z "$histories" ] || echo "$histories"
        for name in "${!allowed[@]}"; do echo "allowed: changes in $name: ${allowed[$name]}"; done
        echo "build: $CARGO_TARGET_DIR"
        tools
        echo "command: $*"
    } > "$log"
    word=passed
    "$@" 2>&1 | tee -a "$log" || word=failed
    to=$(sources)
    {
        echo "sources at the end:"
        echo "$to"
    } >> "$log"
    [ "$to" = "$from" ] || word="the sources changed during the run: failed"
    echo "$word $commit" | tee -a "$log"
    [ "$word" = passed ]
}

main "$@"; exit
