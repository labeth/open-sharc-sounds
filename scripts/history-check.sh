#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# ENGMODEL-OWNER-UNIT: FU-SND-POLICY
# Fails when HEAD holds commits of another history than this repository's: every line of descent begins at the commit
# in scripts/first-commit, and every author and committer has a noreply address, as commits here have had from the start.
#
#   scripts/history-check.sh        needs the whole history (in a workflow: fetch-depth 0)
set -euo pipefail
cd "$(dirname "$0")/.."
first=$(cat scripts/first-commit)
[ "$(git rev-parse --is-shallow-repository)" = false ] || { echo "history: this clone is shallow, so nothing can be checked" >&2; exit 2; }
roots=$(git rev-list --max-parents=0 HEAD)
[ "$roots" = "$first" ] || { echo "history: HEAD goes back to" "$roots" "and not to $first alone" >&2; exit 1; }
others=$(git log --format='%h %ae%n%h %ce' HEAD | grep -vE ' (([0-9]+\+)?[A-Za-z0-9-]+@users\.noreply\.github\.com|noreply@github\.com)$' | sort -u || true)
if [ -n "$others" ]; then
    echo "history: commits without a noreply address: $(cut -d' ' -f1 <<<"$others" | sort -u | paste -sd' ')" >&2
    cat >&2 <<'END'
To mend commits that are not pushed yet, with the address from https://github.com/settings/emails:
  git config user.email YOUR-NUMBER+YOUR-NAME@users.noreply.github.com && git rebase --exec 'git commit --amend --no-edit --reset-author' origin/main
END
    exit 1
fi
echo "history: $(git rev-list --count HEAD) commits, all from $first"
