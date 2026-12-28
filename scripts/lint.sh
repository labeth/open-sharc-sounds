#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Every static check CI runs, locally: run it before merging to main (docs/static-analysis.md).
#
#   scripts/lint.sh            all steps
#   scripts/lint.sh clippy deny   only these steps
#
# Steps: fmt clippy nostd ratchet deny machete typos shell python limits actions ts c kani
# A tool that is not installed is skipped with a note; CI sets LINT_STRICT=1, which makes a
# missing tool an error. Install: cargo install --locked cargo-deny cargo-machete@0.9.1
# typos-cli@1.40.0; pip install --user ruff; go install github.com/rhysd/actionlint/cmd/actionlint@v1.7.7.
set -euo pipefail
cd "$(dirname "$0")/.."
ROOT=$PWD

# ---- per-repository settings ----------------------------------------------------------------
# Cargo workspaces (directories with a [workspace] Cargo.toml) checked by fmt/clippy/deny/machete.
WORKSPACES=(. studio/bridge studio/screen studio/convert studio/builder studio/unit studio/src-tauri)
# Workspaces checked by deny and machete only (e.g. embedded-only workspaces); default: WORKSPACES.
DENY_WORKSPACES=()
# no_std crates also checked for the embedded targets: "workspace:package:target[:features]"
# (features: none = the defaults, "-" = no default features, else --no-default-features --features).
NOSTD=(
    ".:soundpack:thumbv7em-none-eabihf:-"
)
# C checks (compile with warnings, clang-tidy, cppcheck): scripts/c-check.sh, if present.
# ---------------------------------------------------------------------------------------------

[ ${#DENY_WORKSPACES[@]} -gt 0 ] || DENY_WORKSPACES=("${WORKSPACES[@]}")
STRICT=${LINT_STRICT:-0}
FAILED=()
have() {
    if command -v "$1" >/dev/null 2>&1; then return 0; fi
    if [ "$STRICT" = 1 ]; then
        echo "lint: $1 is not installed (LINT_STRICT=1)" >&2
        FAILED+=("$1")
    else
        echo "lint: skip ($1 not installed)"
    fi
    return 1
}
step() { echo; echo "==> $*"; }
run() { "$@" || FAILED+=("$CUR"); }
inws() { # inws DIR CMD...: run CMD in workspace DIR
    local w=$1; shift
    pushd "$w" >/dev/null
    "$@" || FAILED+=("$CUR ($w)")
    popd >/dev/null
}

own_packages() { # -p flags for this workspace's own packages (not sibling path dependencies)
    cargo metadata --no-deps --format-version 1 |
        python3 -c 'import json,sys; m=json.load(sys.stdin); ids=set(m["workspace_members"]); print(" ".join("-p "+p["name"] for p in m["packages"] if p["id"] in ids))'
}

s_fmt() {
    local w pk
    for w in "${WORKSPACES[@]}"; do
        pk=$(cd "$w" && own_packages)
        # shellcheck disable=SC2086 # one word per -p flag
        inws "$w" cargo fmt --check $pk
    done
}
ratchet_allows() { # -A flags for the lints lint-ratchet.toml counts in workspace $1
    [ -f "$ROOT/lint-ratchet.toml" ] || return 0
    python3 "$ROOT/scripts/lint-ratchet.py" --config "$ROOT/lint-ratchet.toml" --allow-flags "$1"
}
s_clippy() {
    local w a
    for w in "${WORKSPACES[@]}"; do
        a=$(ratchet_allows "$w")
        # shellcheck disable=SC2086 # one word per flag
        inws "$w" cargo clippy --workspace --all-targets -- -D warnings $a
    done
}
s_nostd() {
    local e w p t f a feat
    for e in "${NOSTD[@]}"; do
        IFS=: read -r w p t f <<<"$e"
        a=$(ratchet_allows "$w")
        feat=()
        if [ "$f" = - ]; then feat=(--no-default-features)
        elif [ -n "$f" ]; then feat=(--no-default-features --features "$f"); fi
        # shellcheck disable=SC2086 # one word per -A flag
        inws "$w" cargo clippy -p "$p" --target "$t" "${feat[@]}" -- -D warnings $a
    done
}
s_ratchet() {
    [ -f lint-ratchet.toml ] || return 0
    run python3 scripts/lint-ratchet.py --config lint-ratchet.toml
}
s_deny() {
    have cargo-deny || return 0
    local w
    for w in "${DENY_WORKSPACES[@]}"; do
        inws "$w" cargo deny check # deny.toml of the root, found from there
    done
}
s_machete() {
    have cargo-machete || return 0
    # Findings listed in machete-allow.txt ("crate dependency  # reason, date") are accepted.
    local out new
    # it ends with 1 when it has found some, and with more when it broke
    out=$(for w in "${DENY_WORKSPACES[@]}"; do (cd "$w" && cargo machete 2>/dev/null || [ $? = 1 ] || echo "$w -- machete" $'\n\tbroke'); done |
        awk '/ -- /{c=$1; next} /^\t/{gsub(/\t/,""); print c, $0}')
    new=$(printf '%s\n' "$out" | while read -r c d; do
        [ -n "$c" ] || continue
        grep -qE "^$c $d( |$)" machete-allow.txt 2>/dev/null || echo "$c $d"
    done)
    if [ -n "$new" ]; then
        echo "unused dependencies (remove them, or list them in machete-allow.txt with a reason):"
        echo "$new"
        FAILED+=(machete)
    fi
}
s_typos() {
    have typos || return 0
    run typos
}
tracked() { git ls-files -- "$@" ; }
s_shell() {
    have shellcheck || return 0
    local f
    mapfile -t f < <(tracked '*.sh')
    [ ${#f[@]} -eq 0 ] || run shellcheck --severity=warning "${f[@]}"
}
s_python() {
    have ruff || return 0
    local f
    mapfile -t f < <(tracked '*.py')
    [ ${#f[@]} -eq 0 ] || run ruff check "${f[@]}"
}
s_limits() { # the limits in the tests are those of the requirements (REQ-SND-081)
    run python3 -m unittest discover scripts
    run python3 scripts/limits_check.py
}
s_actions() {
    have actionlint || return 0
    [ -d .github/workflows ] || return 0
    run actionlint
}
s_ts() { # Sound Studio: format, lint, types (strict, no allowed errors) and tests
    have npm || return 0
    pushd studio >/dev/null
    [ -d node_modules ] || npm ci --no-fund --no-audit
    npm run --silent check || FAILED+=("ts")
    popd >/dev/null
}
s_c() {
    [ -x scripts/c-check.sh ] || return 0
    run scripts/c-check.sh
}

s_kani() { # the record of the proofs belongs to these sources; the proofs run in a job of their own
    [ -x scripts/kani.sh ] || return 0
    run scripts/kani.sh --fits
}

ALL=(fmt clippy nostd ratchet deny machete typos shell python limits actions ts c kani)
STEPS=("$@")
[ ${#STEPS[@]} -gt 0 ] || STEPS=("${ALL[@]}")
for CUR in "${STEPS[@]}"; do
    step "$CUR"
    "s_$CUR"
done
echo
if [ ${#FAILED[@]} -gt 0 ]; then
    echo "lint: FAILED: ${FAILED[*]}"
    exit 1
fi
echo "lint: all checks passed"
