#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
"""Do the tests of the guitar sounds notice when a drive, an amplifier or a cabinet is broken? Tries the breakages of
guitar_breakages.json (breakages.py), which are made from the descriptions and tooltips of the sounds.

  python3 library/test/guitar_breakages.py [SOUND ...]

What only the record notices (character.py) counts as through: a record says that a sound changed, not that it is wrong."""
import functools
import sys

import breakages
import fx_rig
import sounds

RECORD = ": as recorded"
SHARE = 0.9  # of the breakages that must be noticed; the list is a sample, and what gets through stays in it
IN_C = {".c": ("test_library.py", "-k", "Items.test_cabinet", "-k", "Items.test_amplifier")}


# TRLC-LINKS: REQ-SND-141
def failures(library, sound):
    """What the tests in a library say against a sound, without the comparison with its record."""
    path = breakages.source(library, sound)[0]
    rows = breakages.said(library, *IN_C.get(path.suffix, ("families.py", path)))
    failed = [s for s in rows if s.startswith("FAIL") and RECORD not in s]
    return failed or [s for s in rows if fx_rig.CRASHED.search(s) and not s.startswith(("ok", "FAIL"))]


# TRLC-LINKS: REQ-SND-141
@functools.cache
def whole(_, sound):
    """Whether the sound as it is has no fault."""
    return not failures(sounds.LIB, sound)


# TRLC-LINKS: REQ-SND-141
def first_failures(library, sound):
    """(test, what it says); what was measured comes before where a test stopped."""
    return "the tests", sorted(failures(library, sound), key=lambda line: bool(fx_rig.CRASHED.search(line)))


if __name__ == "__main__":
    sys.exit(breakages.run(__file__, breakages.Tests(first_failures, whole, fx_rig.CRASHED, SHARE), sys.argv[1:]))
