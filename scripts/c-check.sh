#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Static checks of the C sources, built for the host (docs/static-analysis.md):
#   1. gcc -Wall -Wextra -Wconversion -Werror (C11) on every unit,
#   2. clang-tidy (.clang-tidy) and 3. cppcheck, both from a generated compile_commands.json,
#   4. the C test programs in C_SAN built with AddressSanitizer and UndefinedBehaviorSanitizer and
#      run (UBSan in trap mode only, with a note, where the ASan runtime is not installed).
# Findings that main is not yet clean for are counted in c-ratchet.txt ("tool check count  #
# reason, date"); a count may not rise. A gcc warning listed there for one file
# ("gcc file:warning 0  # ...") is not an error in that file.
#
#   scripts/c-check.sh            all three
#   scripts/c-check.sh --update   also lower the counts in c-ratchet.txt
set -euo pipefail
cd "$(dirname "$0")/.."
ROOT=$PWD

# ---- per-repository settings ----------------------------------------------------------------
# C_DIR: directory the units are compiled from; C_UNITS: the files (relative to C_DIR);
# C_FLAGS: defines and include paths of the host build.
# The sound kernels' C (built for the SHARC by sharc-cc in sound-bench), checked here as host C.
# cab_accel.c is not: it uses the SHARC fixed-point types (_Fract, <stdfix.h>, ISO/IEC TR 18037)
# that host compilers lack.
C_DIR=crates/sound-dsp/c
# With them: the C modules of the sound library, against the ABI header that soundc uses, and the
# host programs around soundc's voice allocation.
C_UNITS=(biquad.c lightamp.c ../../soundc/tests/host/voices.c ../../../studio/test/files/voices.c)
for f in library/[!t]*/*.c; do # (library/test needs what Faust generates)
    C_UNITS+=("../../../$f")
done
C_FLAGS=(-I. -I../../soundpack/abi -I../../../library/lib)
# C_SAN: test programs, "name:source source ..." (relative to C_DIR), run under the sanitizers.
C_SAN=(
    "voices_1:-DHX_NV=1u ../../soundc/tests/host/voices.c"
    "voices_4:-DHX_NV=4u ../../soundc/tests/host/voices.c"
)
# ---------------------------------------------------------------------------------------------

OUT=${C_OUT:-$ROOT/target/c-check}
RATCHET=$ROOT/c-ratchet.txt
UPDATE=0
[ "${1:-}" = --update ] && UPDATE=1
mkdir -p "$OUT"
fail=0
[ ${#C_UNITS[@]} -gt 0 ] || { echo "c-check: no C units configured"; exit 0; }

# The warning set. Missing field initializers are not warned: designated initializers zero the
# rest by definition (C11 6.7.9p19), and the code relies on that.
WARN=(-std=c11 -Wall -Wextra -Wconversion -Wshadow -Wno-missing-field-initializers)

python3 - "$ROOT/$C_DIR" "$OUT/compile_commands.json" "${C_UNITS[@]}" -- "${WARN[@]}" "${C_FLAGS[@]}" <<'EOF'
import json, sys
d, out = sys.argv[1], sys.argv[2]
i = sys.argv.index("--")
units, flags = sys.argv[3:i], sys.argv[i + 1:]
db = [{"directory": d, "file": u, "arguments": ["cc", *flags, "-c", u, "-o", "/dev/null"]} for u in units]
json.dump(db, open(out, "w"), indent=1)
EOF

# gcc: -Werror except the per-file warnings in the ratchet
echo "-- gcc ${WARN[*]} -Werror"
for u in "${C_UNITS[@]}"; do
    noerr=()
    while read -r w; do noerr+=("-Wno-error=$w"); done < <(
        awk -v f="$u" '$1 == "gcc" { split($2, a, ":"); if (a[1] == f) print a[2] }' "$RATCHET" 2>/dev/null)
    (cd "$C_DIR" && gcc "${WARN[@]}" -Werror "${noerr[@]}" "${C_FLAGS[@]}" -fsyntax-only "$u") || fail=1
done

# A tool that breaks finds nothing, and that must not look like clean code: each has to find the
# fault in a file made for it.
echo 'int f(void) { int a[2] = {0}; return a[2] + none; }' > "$OUT/control.c"
sees() { # sees TOOL PATTERN COMMAND...
    local tool=$1 pattern=$2 told
    shift 2
    told=$("$@" 2>&1) || true
    grep -qE "$pattern" <<<"$told" && return
    echo "FAIL $tool does not find a known fault:"; tail -5 <<<"$told"; fail=1
}
count() { # count TOOL < findings: "check" per line -> "TOOL check n"
    sort | uniq -c | awk -v t="$1" '{ print t, $2, $1 }'
}
echo "-- clang-tidy"
if command -v clang-tidy >/dev/null; then
    (cd "$C_DIR" && printf '%s\n' "${C_UNITS[@]}" |
        xargs -P "${C_JOBS:-2}" -n 4 clang-tidy -p "$OUT" --config-file="$ROOT/.clang-tidy" --quiet 2> "$OUT/clang-tidy.log") \
        > "$OUT/clang-tidy.txt" || [ $? = 123 ] || { echo "FAIL clang-tidy broke off"; tail -5 "$OUT/clang-tidy.log"; fail=1; }
    sees clang-tidy "control.c.* error: .*none" clang-tidy --config-file="$ROOT/.clang-tidy" --quiet "$OUT/control.c" --
    { grep -E ': (warning|error): ' "$OUT/clang-tidy.txt" || true; } | sort -u | sed -E 's/.*\[([^]]+)\]$/\1/' | count clang-tidy > "$OUT/counts.txt"
else
    echo "c-check: skip (clang-tidy not installed)"; [ "${LINT_STRICT:-0}" = 1 ] && fail=1
    : > "$OUT/counts.txt"
fi
echo "-- cppcheck"
if command -v cppcheck >/dev/null; then
    cppcheck --project="$OUT/compile_commands.json" --enable=warning,performance,portability \
        --inline-suppr --suppress=missingIncludeSystem -j "${C_JOBS:-2}" -q \
        --template='{file}:{line}: {severity}: {id}: {message}' 2> "$OUT/cppcheck.txt" || { echo "FAIL cppcheck broke off"; fail=1; }
    sees cppcheck arrayIndexOutOfBounds cppcheck --enable=warning --template='{id}' "$OUT/control.c"
    sort -u "$OUT/cppcheck.txt" | awk -F': ' '{ print $3 }' | count cppcheck >> "$OUT/counts.txt"
else
    echo "c-check: skip (cppcheck not installed)"; [ "${LINT_STRICT:-0}" = 1 ] && fail=1
fi

echo "-- sanitizers"
if [ ${#C_SAN[@]} -gt 0 ]; then
    SAN=("-fsanitize=address,undefined" -fno-sanitize-recover=all -fno-omit-frame-pointer)
    if ! echo 'int main(void){return 0;}' | gcc -x c "${SAN[@]}" -o "$OUT/san-probe" - 2>/dev/null; then
        echo "c-check: no ASan runtime here: UBSan in trap mode only"
        [ "${LINT_STRICT:-0}" = 1 ] && fail=1
        SAN=(-fsanitize=undefined -fsanitize-undefined-trap-on-error)
    fi
    for t in "${C_SAN[@]}"; do
        name=${t%%:*}
        read -ra srcs <<<"${t#*:}"
        if (cd "$C_DIR" && gcc "${WARN[@]}" -O1 -g "${SAN[@]}" "${C_FLAGS[@]}" "${srcs[@]}" -o "$OUT/$name" -lm) &&
            "$OUT/$name" > "$OUT/$name.log" 2>&1; then
            echo "$name: ok"
        else
            echo "FAIL sanitizer run $name (log: $OUT/$name.log)"; tail -20 "$OUT/$name.log"; fail=1
        fi
    done
fi

# compare with the ratchet
while read -r tool check n; do
    b=$(awk -v t="$tool" -v c="$check" '$1 == t && $2 == c { print $3 }' "$RATCHET" 2>/dev/null || true)
    b=${b:-0}
    if [ "$n" -gt "$b" ]; then
        echo "FAIL $tool $check: $n findings (baseline $b)"
        grep -hF "$check" "$OUT/clang-tidy.txt" "$OUT/cppcheck.txt" 2>/dev/null | grep -E ': (warning|error|portability|style|performance)' | head -20
        fail=1
    elif [ "$n" -lt "$b" ]; then
        echo "down $tool $check: $n (baseline $b)"
        if [ "$UPDATE" = 1 ]; then
            awk -v t="$tool" -v c="$check" -v n="$n" '$1 == t && $2 == c { $3 = n } { print }' "$RATCHET" > "$RATCHET.new" &&
                mv "$RATCHET.new" "$RATCHET"
        fi
    fi
done < "$OUT/counts.txt"
# entries whose findings are all gone
if [ -f "$RATCHET" ]; then
    while read -r tool check b _; do
        case "$tool" in clang-tidy|cppcheck) ;; *) continue ;; esac
        grep -q "^$tool $check " "$OUT/counts.txt" && continue
        [ "$b" = 0 ] && continue
        echo "down $tool $check: 0 (baseline $b)"
        if [ "$UPDATE" = 1 ]; then
            awk -v t="$tool" -v c="$check" '!($1 == t && $2 == c)' "$RATCHET" > "$RATCHET.new" &&
                mv "$RATCHET.new" "$RATCHET"
        fi
    done < <(grep -v '^#' "$RATCHET")
fi
[ "$fail" = 0 ] && echo "c-check: clean (within c-ratchet.txt)"
exit "$fail"
