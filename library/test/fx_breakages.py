#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
"""Do the effects' tests notice when a sound is broken? Tries the breakages of fx_breakages.json (breakages.py).

  python3 library/test/fx_breakages.py [SOUND ...]"""
import functools
import sys
from pathlib import Path

import breakages
import fx_rig
import sounds
import test_effects


# TRLC-LINKS: REQ-SND-842
def failures(library, script, sound):
    """What a test in a library says against a sound."""
    return [s for s in breakages.said(library, script, Path(sound).name)
            if s.startswith("FAIL") or (fx_rig.CRASHED.search(s) and not s.startswith("ok"))]


# TRLC-LINKS: REQ-SND-842
@functools.cache
def whole(script, sound):
    """A test proves nothing about a breakage if the whole sound fails it."""
    return not failures(sounds.LIB, script, sound)


# TRLC-LINKS: REQ-SND-842
def first_failures(library, sound):
    """(test, what it says) of the first test in a library that finds something against a sound; one that only
    stops with an exception comes last."""
    crash = None, []
    for test in test_effects.EVERY:
        script = Path(test.__file__).name
        found = failures(library, script, sound) if sound in test.TABLE else []
        if any(line.startswith("FAIL") and not fx_rig.CRASHED.search(line) for line in found):
            return script, [line for line in found if not fx_rig.CRASHED.search(line)]
        if found:
            crash = script, found
    return crash


if __name__ == "__main__":
    sys.exit(breakages.run(__file__, breakages.Tests(first_failures, whole, fx_rig.CRASHED), sys.argv[1:]))
