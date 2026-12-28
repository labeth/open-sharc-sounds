#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
"""Which sounds a change can affect, and which tests check them (ADR-SND-CI-LIBRARY).

  python3 library/test/changed.py [BASE]     what differs from the commit BASE; default: every sound

Prints one line per test directory and sound, separated by a tab; paths are relative to the
repository. A sound is affected by its own files and by every file that it includes, also through
other files. A change to the tests affects every sound that they check. A change to what builds the
sounds can affect them all; it is tried on the first sound of each group of the library in each test
directory, and the weekly run takes the rest."""
import re
import subprocess
import sys
from pathlib import Path

import check

ROOT = Path(__file__).resolve().parents[2]
ABI = "crates/soundpack/abi"
SHARED = ("library/lib", ABI)
INCLUDE = re.compile(r'(?:\b(?:import|library|component)\s*\(\s*|#\s*include\s*)"([^"]+)"')
BUILDERS = ("crates/soundc/", "crates/sound-dsp/", "crates/soundpack/src/", "scripts/library-tests.sh",
            "scripts/unit-tools.sh", "TOOLCHAIN_REF", "Cargo.lock")
EFFECTS, INSTRUMENTS, NOTES = "library/test", "library/test/inst", "library/midi/test"


# TRLC-LINKS: REQ-SND-424
def includes(root, path):
    """The files that a source names; a name is looked up beside it and in the shared directories."""
    source = root / path
    text = source.read_text() if source.is_file() else ""
    return {(where / name).resolve().relative_to(root).as_posix()
            for name in INCLUDE.findall(text)
            for where in (source.parent, *(root / s for s in SHARED))
            if (where / name).resolve().is_relative_to(root)}


# TRLC-LINKS: REQ-SND-424
def closure(root, path):
    """The source and every file that it includes, directly or not."""
    seen, todo = set(), [path]
    while todo:
        file = todo.pop()
        if file not in seen:
            seen.add(file)
            todo += includes(root, file)
    return seen


# TRLC-LINKS: REQ-SND-424
def every(root):
    """All sounds of the library: Faust sources, and C sources with a description of their controls. Those that only the
    tests play do not count."""
    library = root / "library"
    found = [*library.rglob("*.dsp"),
             *(u.with_suffix("").with_suffix(".c") for u in library.rglob("*.ui.json"))]
    return sorted(p.relative_to(root).as_posix() for p in found if not p.is_relative_to(library / "test"))


# TRLC-LINKS: REQ-SND-424
def suites(root, sound):
    """The test directories that check a sound."""
    if sound.startswith("library/midi/"):
        return [NOTES, INSTRUMENTS]
    family = sound.split("/")[1]
    found = [INSTRUMENTS] if family in ("synth", "keys", "drums") else []
    return found if check.elsewhere(root / sound) else [EFFECTS, *found]


# TRLC-LINKS: REQ-SND-424
def tested_again(suite, sound, file):
    """Whether a changed file of the tests concerns the sound in this test directory."""
    if file.startswith(f"{EFFECTS}/records/"):
        return suite == EFFECTS and Path(file).stem == Path(sound).parent.name
    return file.startswith(f"{suite}/") and not (suite == EFFECTS and file.startswith(f"{INSTRUMENTS}/"))


# TRLC-LINKS: REQ-SND-424
def kind(sound):
    return Path(sound).parent, Path(sound).suffix


# TRLC-LINKS: REQ-SND-424
def concerns(root, sound, changed):
    """Whether a changed file is one of the sound, or one that it uses."""
    used, own = closure(root, sound), str(Path(sound).with_suffix("")) + "."
    return any(f in used or f.startswith(own) for f in changed)


# TRLC-LINKS: REQ-SND-424
def affected(root, changed):
    """[(test directory, sound)] for the changed files; None means that everything has changed."""
    pairs = [(suite, sound) for sound in every(root) for suite in suites(root, sound)]
    if changed is None:
        return pairs
    touched = {sound for sound in every(root) if concerns(root, sound, changed)}
    again = [(suite, sound) for suite, sound in pairs
             if sound in touched or any(tested_again(suite, sound, f) for f in changed)]
    return with_first_of_each(pairs, again) if any(f.startswith(BUILDERS) for f in changed) else again


# TRLC-LINKS: REQ-SND-424
def with_first_of_each(pairs, again):
    """Those of `pairs` that are in `again`, and one of every kind that has none before it."""
    out, tried = [], set()
    for suite, sound in pairs:
        if (suite, sound) in again or (suite, *kind(sound)) not in tried:
            out.append((suite, sound))
            tried.add((suite, *kind(sound)))
    return out


# TRLC-LINKS: REQ-SND-424
def differences(root, base):
    """The files that differ between the commit base and HEAD, deleted and renamed ones included."""
    run = subprocess.run(["git", "-C", str(root), "diff", "--name-only", "--no-renames", base, "HEAD"],
                         capture_output=True, text=True, check=True)
    return run.stdout.splitlines()


if __name__ == "__main__":
    changes = differences(ROOT, sys.argv[1]) if sys.argv[1:] else None
    for line in affected(ROOT, changes):
        print(*line, sep="\t")
