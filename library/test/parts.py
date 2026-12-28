#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
"""The tests of every sound, divided among several computers (ADR-SND-CI-LIBRARY); scripts/library-tests.sh calls it.

  python3 library/test/parts.py list N             the groups of each of N parts
  python3 library/test/parts.py run K N OUT        the groups of part K; results and costs go to OUT
  python3 library/test/parts.py finish N OUT...    the tests that every group skipped, then the check

A group is one run of unittest: the tests of a test directory over a few sounds, or tests that do not go over the
sounds. A test that needs several sounds together is skipped by every group. `finish` runs it over the whole
library, with the costs that the parts have measured (LIBRARY_COSTS). It fails unless every test of every
directory has passed somewhere, and every sound was tested in each of its directories and proven."""
import ast
import concurrent.futures as cf
import json
import os
import subprocess
import sys
import tempfile
from pathlib import Path

import changed

SIZE = 5
OVER = ("reports()", "qualities()", "judged(")  # how a test of library/test goes over the sounds
SECONDS = {changed.EFFECTS: 70, changed.INSTRUMENTS: 180, changed.NOTES: 220}  # of processor, for each sound
CLASS_SECONDS = 250  # and for the tests of one class that do not go over the sounds
GROUP = str(Path(__file__).with_name("group.py"))
# a command that runs a group, for a workstation that keeps the results of groups whose files are the same
RUNNER = os.environ.get("LIBRARY_RUNNER", "").split()
AT_ONCE = int(os.environ.get("LIBRARY_AT_ONCE", "3"))


# TRLC-LINKS: REQ-SND-424
def written(path):
    """(class, test, its text) for every test of a file."""
    text = path.read_text()
    cases = (c for c in ast.parse(text).body if isinstance(c, ast.ClassDef))
    tests = ((c.name, f) for c in cases for f in c.body if isinstance(f, ast.FunctionDef))
    return [(f"{path.stem}.{case}", f.name, ast.get_source_segment(text, f)) for case, f in tests if f.name.startswith("test")]


# TRLC-LINKS: REQ-SND-424
def apart(root):
    """{class: tests} of library/test for those that do not go over the sounds; they need to run only once."""
    found = {}
    tests = [t for path in sorted((root / changed.EFFECTS).glob("test_*.py")) for t in written(path)]
    for case, name, text in tests:
        if not any(call in text for call in OVER):
            found.setdefault(case, []).append(f"{case}.{name}")
    return found


# TRLC-LINKS: REQ-SND-424
def groups(root):
    """Every group: its test directory, its sounds, the tests to run or to leave out, the expected seconds."""
    once = apart(root)
    out = [{"suite": changed.EFFECTS, "sounds": [], "only": tests, "without": [], "seconds": CLASS_SECONDS}
           for tests in once.values()]
    sounds = {}
    for suite, sound in changed.affected(root, None):
        sounds.setdefault(suite, []).append(sound)
    left_out = [t for tests in once.values() for t in tests]
    for suite, names in sounds.items():
        for i in range(0, len(names), SIZE):
            some = names[i:i + SIZE]
            out.append({"suite": suite, "sounds": some, "only": [], "seconds": SECONDS[suite] * len(some),
                        "without": left_out if suite == changed.EFFECTS else []})
    return out


# TRLC-LINKS: REQ-SND-424
def divide(found, n):
    """N parts of about the same cost: each group goes to the part that has least so far."""
    parts = [[] for _ in range(n)]
    for group in sorted(found, key=lambda g: -g["seconds"]):
        min(parts, key=lambda p: sum(g["seconds"] for g in p)).append(group)
    if not all(parts):
        sys.exit(f"{len(found)} groups do not fill {n} parts")
    return parts


# TRLC-LINKS: REQ-SND-424
def start(group, files, costs=None):
    """Runs a group in a process of its own; its log, its result and the costs that it measured go to FILES.*;
    `costs` is a file with the costs of other groups."""
    out, name = files.parent, files.name
    result = out / f"{name}.result"
    (out / f"{name}.group").write_text(json.dumps(group))
    env = {**os.environ, "LIBRARY_PATHS": " ".join(group["sounds"]), "LIBRARY_COSTS_OUT": str(out / f"{name}.costs")}
    if costs:
        env["LIBRARY_COSTS"] = str(costs)
    with (out / f"{name}.log").open("w") as log:
        command = [*RUNNER, sys.executable, "-W", "ignore", GROUP, str(out / f"{name}.group"), str(result)]
        done = subprocess.run(command, cwd=changed.ROOT, env=env, stdout=log, stderr=subprocess.STDOUT, check=False)
    passed = done.returncode == 0 and result.is_file()
    what = " ".join(group["sounds"]) or f"{len(group['only'])} tests"
    print(f"{name}: {'passed' if passed else 'FAILED'}: {group['suite']}: {what}", flush=True)
    if not passed:
        print((out / f"{name}.log").read_text()[-6000:], flush=True)
    return passed


# TRLC-LINKS: REQ-SND-424, REQ-SND-073
def run(k, n, out):
    out.mkdir(parents=True, exist_ok=True)
    part = divide(groups(changed.ROOT), n)[k - 1]
    firsts = {suite: {s for s in changed.every(changed.ROOT) if changed.suites(changed.ROOT, s)[0] == suite} for suite in SECONDS}
    to_prove = sorted(s for g in part for s in g["sounds"] if s in firsts[g["suite"]])
    prove = [sys.executable, str(Path(__file__).with_name("proven.py")), *to_prove]
    ok = not to_prove or subprocess.run(prove, cwd=changed.ROOT, check=False).returncode == 0
    (out / f"proven_{k}.json").write_text(json.dumps(to_prove if ok else []))
    with cf.ThreadPoolExecutor(AT_ONCE) as pool:
        results = pool.map(lambda g: start(g[1], out / f"group_{k}_{g[0]}"), enumerate(part))
        return all([*results, ok])


# TRLC-LINKS: REQ-SND-424
def names(root, suite):
    """The tests of a directory, as unittest itself finds them there."""
    command = [sys.executable, "-W", "ignore", GROUP, suite]
    return subprocess.run(command, cwd=root, capture_output=True, text=True, check=True).stdout.split()


# TRLC-LINKS: REQ-SND-424
def rest(results, tests):
    """The tests that have passed in no group, by directory; `tests` are all tests of each directory."""
    passed = {suite: {t for r in results if r["suite"] == suite for t in r["passed"]} for suite in tests}
    return {suite: sorted(set(all_of) - passed[suite]) for suite, all_of in tests.items() if set(all_of) - passed[suite]}


# TRLC-LINKS: REQ-SND-424
def faults(results, tests, sounds):
    """What speaks against a complete run: `sounds` are the pairs of test directory and sound."""
    found = [f"{suite}: {t}: failed" for suite, t in sorted({(r["suite"], t) for r in results for t in r["failed"]})]
    found += [f"{suite}: {t}: passed nowhere" for suite, left in rest(results, tests).items() for t in left]
    tested = {(r["suite"], s) for r in results for s in r["sounds"]}
    return found + [f"{suite}: {sound}: not tested" for suite, sound in sorted(set(sounds) - tested)]


# TRLC-LINKS: REQ-SND-073
def unproven(parts, sounds):
    """The sounds whose memory accesses no part has proven."""
    proven = {s for part in parts for s in part}
    return [f"{sound}: not proven" for sound in sorted({s for _, s in sounds} - proven)]


# TRLC-LINKS: REQ-SND-424
def finish(n, folders):
    """Runs what every group skipped, and checks the results of all parts."""
    results = [json.loads(p.read_text()) for f in folders for p in sorted(f.rglob("*.result"))]
    proven = [json.loads(p.read_text()) for f in folders for p in sorted(f.rglob("proven_*.json"))]
    if len(proven) != n:
        sys.exit(f"{len(proven)} parts have a result, not {n}")
    sounds = changed.affected(changed.ROOT, None)
    tests = {suite: names(changed.ROOT, suite) for suite in sorted({s for s, _ in sounds})}
    with tempfile.TemporaryDirectory() as folder:
        costs = Path(folder) / "costs"
        together = {k: v for f in folders for p in sorted(f.rglob("*.costs")) for k, v in json.loads(p.read_text()).items()}
        costs.write_text(json.dumps(together))
        for i, (suite, left) in enumerate(rest(results, tests).items()):
            group = {"suite": suite, "sounds": [], "only": left, "without": []}
            start(group, Path(folder) / f"rest_{i}", costs)
            result = Path(folder) / f"rest_{i}.result"
            results += [json.loads(result.read_text())] if result.is_file() else []
    found = faults(results, tests, sounds) + unproven(proven, sounds)
    count = sum(map(len, tests.values()))
    print("\n".join(found) or f"complete: {count} tests, {len(sounds)} pairs of test directory and sound, in {n} parts")
    return not found


# TRLC-LINKS: REQ-SND-424
def main(args):
    match args:
        case ["list", n]:
            for k, part in enumerate(divide(groups(changed.ROOT), int(n)), 1):
                print(f"{k}: {len(part)} groups, {sum(g['seconds'] for g in part) // 60} min")
            return 0
        case ["run", k, n, out] if 1 <= int(k) <= int(n):
            return 0 if run(int(k), int(n), Path(out).resolve()) else 1
        case ["finish", n, *folders]:
            return 0 if finish(int(n), [Path(f).resolve() for f in folders]) else 1
        case _:
            print(__doc__, file=sys.stderr)
            return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
