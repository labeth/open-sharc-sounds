#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
"""What a sound sounds like, in numbers, and whether it still does.

  python3 library/test/character.py --record [FILE ...]    writes the records of these sounds

character.h measures a sound under its default setting and every preset. records/CLASS.json keeps the
result of every sound as somebody last accepted it. A record says nothing about whether a sound is good:
identity.py says what it must be, and a listener decides. It makes every change visible."""

import json
import math
import sys
import tempfile
from pathlib import Path

import check
import lint
import sounds

RECORDS = Path(__file__).resolve().parent / "records"
CLASSES = ("drive", "amp", "cab", "dynamics", "eq")
# How far a value may move: dB, or the share of a time.
TOLERANCE = {"level": 0.7, "bands": 1.0, "harmonics": 1.5, "curve": 0.7}
FLOOR = {"bands": -70, "harmonics": -60, "curve": -80}  # what is weaker counts as this
TIME_SHARE, TIME_MS = 0.2, 6
ALIAS_FLOOR, ALIAS_WORSE = -90, 3
GATES = ("Gate",)  # a closed gate hides the response


class Voice:
    """The measurements of one sound under one setting, by what they mean."""

    # TRLC-LINKS: REQ-SND-822
    def __init__(self, row):
        self.name = row["name"]
        self.preset = self.name.removeprefix("preset:").replace("_", " ")
        self.row = row

    # TRLC-LINKS: REQ-SND-822
    def band(self, low, high=None):
        """Mean response in dB of the third octaves from low to high Hz."""
        high = high or low
        first, last = (round(3 * math.log2(f / 25)) for f in (low, high))
        part = self.row["bands"][first : last + 1]
        return sum(part) / len(part)

    # TRLC-LINKS: REQ-SND-822
    def peak(self, low, high):
        """The frequency of the strongest third octave between low and high Hz."""
        first, last = (round(3 * math.log2(f / 25)) for f in (low, high))
        part = self.row["bands"][first : last + 1]
        return 25 * 2 ** ((first + part.index(max(part))) / 3)

    # TRLC-LINKS: REQ-SND-822
    def harmonic(self, touch, n):
        """dB of harmonic n against the fundamental for a soft (0), played (1) or hard (2) note."""
        return self.row["harmonics"][touch][n - 1]

    # TRLC-LINKS: REQ-SND-822
    def distortion(self, touch=1):
        """dB of the strongest of the harmonics 2 to 6."""
        return max(self.harmonic(touch, n) for n in range(2, 7))

    # TRLC-LINKS: REQ-SND-822
    def rise(self, low, high):
        """dB the output rises while a tone rises from low to high dBFS (tens from -60 to 0)."""
        curve = self.row["curve"]
        return curve[high // 10 + 6] - curve[low // 10 + 6]


# TRLC-LINKS: REQ-SND-822
def rows(sound):
    """The default and the presets, as settings of the harness."""
    presets, _ = lint.presets(sound)
    return [r for r in check.settings(sound, presets, 0) if r[0] not in ("min", "max")]


# TRLC-LINKS: REQ-SND-822
def opened(sound, table):
    """The settings with the gate inside a drive or an amplifier off."""
    at = [
        i for i, c in enumerate(sound.controls) if c.label in GATES and c.meta.get("unit") == "dB"
    ]
    return [
        (name, [sound.controls[i].lo if i in at else v for i, v in enumerate(values)])
        for name, values in table
    ]


# TRLC-LINKS: REQ-SND-822
def measure(sound, table, what="character"):
    return sound.measured(table, what)


# TRLC-LINKS: REQ-SND-822
def flat(value, floor):
    """The numbers of a nested list, weak ones raised to the floor."""
    if isinstance(value, list):
        return [x for v in value for x in flat(v, floor)]
    return [max(value, floor)]


# TRLC-LINKS: REQ-SND-822
def largest(key, a, b):
    """The largest difference between two measurements of one kind."""
    was, now = (flat(r[key], FLOOR.get(key, -200)) for r in (a, b))
    return max(abs(x - y) for x, y in zip(was, now, strict=True))


# TRLC-LINKS: REQ-SND-822
def shifted(old, new):
    """Step times that changed; the overshoot is in dB."""
    limits = [1] + [max(TIME_MS, TIME_SHARE * abs(v)) for v in old[1:]]
    names = ("overshoot", "attack", "release")
    return [
        f"{name} changed from {a:g} to {b:g}"
        for name, a, b, limit in zip(names, old, new, limits, strict=True)
        if abs(a - b) > limit
    ]


# TRLC-LINKS: REQ-SND-822
def dirtier(old, new):
    """Tones that alias more than they did."""
    return [
        f"{b:.0f} dB off the harmonics of a {tone} kHz tone, was {a:.0f}"
        for tone, a, b in zip(("1.25", "4.2"), old, new, strict=True)
        if b > max(a, ALIAS_FLOOR) + ALIAS_WORSE
    ]


# TRLC-LINKS: REQ-SND-822
def moved(old, new):
    """What changed between two measurements of the same setting."""
    most = {key: largest(key, old, new) for key in TOLERANCE}
    return (
        [f"{key} changed by {most[key]:.1f} dB" for key in most if most[key] > TOLERANCE[key]]
        + shifted(old["timing"], new["timing"])
        + dirtier(old["alias"], new["alias"])
    )


# TRLC-LINKS: REQ-SND-822
def compare(sound, now):
    """Differences of a sound from its record."""
    kept = load(sound.path.parent.name).get(sound.path.stem)
    if kept is None:
        return ["has no record"]
    if [r["name"] for r in kept] != [r["name"] for r in now]:
        return ["the record has other presets"]
    return [f"{a['name']}: {text}" for a, b in zip(kept, now, strict=True) for text in moved(a, b)]


# TRLC-LINKS: REQ-SND-822
def load(cls):
    path = RECORDS / f"{cls}.json"
    return json.loads(path.read_text()) if path.exists() else {}


# TRLC-LINKS: REQ-SND-822
def store(cls, table):
    """One line per setting, so that a difference reads as one."""
    body = ",\n".join(
        f'"{name}": [\n' + ",\n".join(json.dumps(r) for r in table[name]) + "\n]"
        for name in sorted(table)
    )
    RECORDS.mkdir(exist_ok=True)
    (RECORDS / f"{cls}.json").write_text("{\n" + body + "\n}\n")


# TRLC-LINKS: REQ-SND-822
def main(argv):
    if argv[:1] != ["--record"]:
        sys.exit(__doc__)
    for path in check.sources(argv[1:] or [sounds.LIB / c for c in CLASSES]):
        with tempfile.TemporaryDirectory(prefix="snd-") as work:
            sound = sounds.load(path, work)
            table = load(path.parent.name)
            table[path.stem] = measure(sound, opened(sound, rows(sound)))
            store(path.parent.name, table)
            print("recorded", path.parent.name, path.stem)


if __name__ == "__main__":
    main(sys.argv[1:])
