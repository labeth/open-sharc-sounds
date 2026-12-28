#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
"""Whether two sounds of a class are too much alike to have both.

  python3 library/test/twins.py          the closest pairs of drives, amplifiers and cabinets

Two ways to compare, and a pair must be apart in both. "gain": a phrase of chords and notes goes through every
sound with little, medium and full gain (the first control; a cabinet has none and plays its default).
"touch": a chord played softly, normally and hard goes through the default setting, a drive or an amplifier into
one cabinet. The distance of two sounds is the largest of the three."""

import concurrent.futures as cf
import sys
import tempfile
from itertools import combinations
from pathlib import Path

import measures
import sounds
from rig import Rig, strum

CLASSES = {"drive": (0.3, 0.6, 1), "amp": (0.3, 0.6, 1), "cab": (0,)}
# dB. Turning the Treble of an amplifier by 3 of its 10 moves the same measure by 0.7 to 1.6 dB.
APART = 1.5


TOUCHES = (-38, -24, -14)  # dBFS RMS of the chord
CABINET = sounds.LIB / "cab/g412woody.dsp"


# TRLC-LINKS: REQ-SND-824
def by_gain(rig, _):
    """What is heard of the phrase at each gain."""
    first = rig.sound.controls[0]
    gains = [v for v in CLASSES[rig.sound.cls] if v]
    settings = [{first.label: first.lo + v * (first.hi - first.lo)} for v in gains] or [{}]
    return [measures.Played(row) for row in rig.measured("played", *settings)]


# TRLC-LINKS: REQ-SND-824
def by_touch(rig, box):
    """What is heard of the chord at each touch, with a gate open."""
    gate = rig.controls.get("Gate")
    values = {"Gate": gate.lo} if gate and gate.meta.get("unit") == "dB" else {}
    chords = [strum(level) for level in TOUCHES]
    if rig.sound.cls == "cab":
        rows = [rig.run("heard", [x], values)[0] for x in chords[1:2]]
    else:
        rows = [box.run("heard", [rig.play(x, **values)], {})[0] for x in chords]
    return [measures.Played(row) for row in rows]


WAYS = {"gain": by_gain, "touch": by_touch}


# TRLC-LINKS: REQ-SND-824
def heard(path):
    """(name, {way: what is heard})."""
    with tempfile.TemporaryDirectory(prefix="snd-") as work, tempfile.TemporaryDirectory(prefix="snd-") as other:
        rig, box = Rig(path, Path(work)), Rig(CABINET, Path(other))
        return path.stem, {way: listen(rig, box) for way, listen in WAYS.items()}


# TRLC-LINKS: REQ-SND-824
def pairs(cls):
    """[(distance, one, other, way)] of a class, the closest first."""
    with cf.ThreadPoolExecutor(2) as pool:
        got = list(pool.map(heard, sorted((sounds.LIB / cls).glob("*.dsp"))))
    return sorted((max(p.distance(q) for p, q in zip(f[way], g[way], strict=True)), a, b, way)
                  for (a, f), (b, g) in combinations(got, 2) for way in WAYS)


# TRLC-LINKS: REQ-SND-824
def errors(cls):
    """A figure that is not a number fails as well: every comparison with it is false."""
    compared = pairs(cls)
    if not compared:
        return [f"{cls}: no two sounds were compared"]
    return [f"{a} and {b} are only {d:.1f} dB apart by {way}" for d, a, b, way in compared if not d >= APART]


if __name__ == "__main__":
    for name in CLASSES:
        for distance, one, other, how in pairs(name)[:12]:
            print(f"{distance:4.1f} dB  {name}: {one}, {other} by {how}")
    sys.exit(any(errors(name) for name in CLASSES))
