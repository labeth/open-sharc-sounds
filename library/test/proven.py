#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
"""Whether soundc proves every memory access of the sounds, but for those in library/unproven.txt.

  python3 library/test/proven.py SOUND...      paths as seen from the repository

A sound that is not proven and not in the list is a fault, and so is one of the list that is proven."""
import concurrent.futures as cf
import os
import sys

import sounds

AT_ONCE = 3


# TRLC-LINKS: REQ-SND-073
def prove(path):
    """(whether soundc proves the sound, what it says)"""
    env = {**os.environ, "FAUST": str(sounds.FAUST_SIR)}
    r = sounds.run([sounds.SOUNDC, "prove", sounds.LIB.parent / path], env=env)
    return r.returncode == 0, (r.stderr + r.stdout).strip()


# TRLC-LINKS: REQ-SND-073
def fault(path, proven, listed):
    """What is wrong with a sound, or None."""
    if proven and path in listed:
        return f"{path}: proven, so it has to leave library/unproven.txt"
    return None if proven or path in listed else f"{path}: not proven"


# TRLC-LINKS: REQ-SND-073
def faults(paths, listed, check=prove):
    """The faults of all these sounds, each with what soundc says of it."""
    with cf.ThreadPoolExecutor(AT_ONCE) as pool:
        found = list(pool.map(check, paths))
    wrong = ((fault(p, proven, listed), text) for p, (proven, text) in zip(paths, found, strict=True))
    return [f"{what}\n{text}" for what, text in wrong if what]


if __name__ == "__main__":
    wrong_ones = faults(sys.argv[1:], sounds.UNPROVEN)
    print(*wrong_ones, f"memory accesses: {len(sys.argv) - 1} sounds, {len(wrong_ones)} faults", sep="\n")
    sys.exit(bool(wrong_ones))
