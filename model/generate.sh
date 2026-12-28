#!/usr/bin/env bash
# Validate the engineering model and regenerate model/generated/ (AsciiDoc, decisions, views, trace matrix).
# Needs the engineering-model-go CLIs (engdoc, engview, engtrace; engquint with ENGQUINT; the version is EMG_COMMIT in
# .github/workflows/ci.yml) on PATH or in ~/.local/bin, and a workspace file that maps the sibling models to their
# checkouts: ENGMOD_WORK, or one found above this checkout (open-helixlt scripts/workspace.sh writes it).
#
# ENGQUINT=run or both checks the committed Quint modules of the behavior machines (model/generated/quint) first, so
# that their evidence counts; ENGQUINT=generate rewrites them and checks in both modes. Quint and Apalache come from
# ENGMOD_QUINT and QUINT_HOME; ENGQUINT_ARGS adds bounds, e.g. --timeout 60m.
set -euo pipefail
cd "$(dirname "$0")/.."
PATH="$PATH:$HOME/.local/bin"   # CLIs already on PATH (CI: go install) come first
out=model/generated
mkdir -p "$out"
quint_check() {
    # shellcheck disable=SC2086
    engquint check --model model/engmod.yml --mode "$1" --out "$out/quint" ${ENGQUINT_ARGS:-}
}
case "${ENGQUINT:-}" in
    "") ;;
    generate)
        rm -f "$out"/quint/*.qnt
        engquint generate --model model/engmod.yml --out "$out/quint"
        quint_check both ;;
    run|both) quint_check "$ENGQUINT" ;;
    *) echo "ENGQUINT must be run, both or generate" >&2; exit 2 ;;
esac
# engdoc is the validation gate: any error at tier product fails here. The code root is this checkout.
engdoc --model model/engmod.yml --code-root "$PWD" --out "$out/ARCHITECTURE.adoc" --decisions-out "$out/DECISIONS.adoc"
engtrace --model model/engmod.yml --code-root "$PWD" --out "$out/TRACE-MATRIX.json"
rm -rf "$out/views"
engview --model model/engmod.yml --out-dir "$out/views"
echo "model OK; generated into $out"
