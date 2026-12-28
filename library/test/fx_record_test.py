#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
"""Whether an effect still sounds as it did when somebody last accepted it: the net under the rules of the other files.

  python3 library/test/fx_record_test.py [SOUND ...]             compares with records/CLASS.json
  python3 library/test/fx_record_test.py --record [SOUND ...]    writes the records of these sounds

A record says that a sound changed and not which form is right; RECORD-ONLY.md names the parts that nothing but a
record holds. It does not keep the sound, but SUMS sums of its samples, each with other random signs. The sums of the
difference between two sounds are the differences of their sums, and the mean of their squares is on the average the
energy of that difference (W. B. Johnson, J. Lindenstrauss, 1984): so the record tells how far a sound has moved."""
import functools
import json
import math
import sys
import tempfile

import character
import fx_rig
import numpy as np
from fx_move_test import names
from fx_signal import FS, burst, plucked, silence

SUMS = 24  # the energy of a difference is found within 2 dB or so
MOVED = -50  # dB: what a sound may differ from its record, against itself
SOFTEST = -100  # dBFS: a setting that plays less has nothing to compare
# Settings between the ends of the controls, for what neither the default nor a preset uses.
BETWEEN = {"low": 0.3, "high": 0.7}
STEADY = ("tempo", "Level")  # a control of the song, and one that has a rule for all of its range
SECONDS = 5


# TRLC-LINKS: REQ-SND-853
@functools.cache
def phrase():
    """A chord, a low and a high note, noise and a pause, not alike on both sides."""
    x = [*plucked((82.41, 123.47, 164.81, 246.94), 1.2), *plucked((110,), 0.6), *plucked((659.26,), 0.6), *burst(0.3, 0, 0.1)]
    left = [*x, *silence(SECONDS)][:SECONDS * FS]
    return left, [0.9 * v for v in [*silence(0.011), *left][:len(left)]]


# TRLC-LINKS: REQ-SND-853
@functools.cache
def signs(count):
    """SUMS rows of random signs, the same on every run."""
    return np.random.Generator(np.random.PCG64(1)).integers(0, 2, (SUMS, count), dtype=np.int8) * 2 - 1


# TRLC-LINKS: REQ-SND-853
def between(control, share):
    """A value at a share of the range of a control; one of a menu or a switch is a whole step of it."""
    if control.label in STEADY:
        return control.init
    value = control.lo + share * (control.hi - control.lo)
    return round(value) if control.switch or control.choices else value


# TRLC-LINKS: REQ-SND-853
def settings(sound):
    """[(name, {control: value})]: the default, every preset, and two settings between the ends."""
    labels = [c.label for c in sound.controls]
    table = [(name, dict(zip(labels, row, strict=True))) for name, row in character.rows(sound)]
    return table + [(name, {c.label: between(c, share) for c in sound.controls}) for name, share in BETWEEN.items()]


# TRLC-LINKS: REQ-SND-853
def sums(rig, values):
    """The energy of what a setting plays, over the mean of a sample, and its sums over the root of the count."""
    left, right = phrase()
    y = np.array(rig.play([left, right] if rig.sound.inputs == 2 else left, **values)).ravel()
    return float(y @ y) / y.size, signs(y.size) @ y / math.sqrt(y.size)


# TRLC-LINKS: REQ-SND-853
def moved(kept, now):
    """dB of the difference between two rows of sums, against the energy that the first belongs to."""
    energy, was = kept[0], np.array(kept[1:])
    return 10 * math.log10(float(((now - was) ** 2).mean()) / max(energy, 1e-30) + 1e-30)


# TRLC-LINKS: REQ-SND-853
def load(kind):
    """The records of one class of sounds, {"class/sound": {setting: [energy, sums]}}."""
    file = character.RECORDS / f"{kind}.json"
    return json.loads(file.read_text()) if file.exists() else {}


# TRLC-LINKS: REQ-SND-853
def store(kind, table):
    """One line per setting, so that a difference reads as one."""
    sound_lines = (f'"{name}": {{\n' + ",\n".join(f"{json.dumps(k)}: {json.dumps(v)}" for k, v in table[name].items()) + "\n}"
                   for name in sorted(table))
    (character.RECORDS / f"{kind}.json").write_text("{\n" + ",\n".join(sound_lines) + "\n}\n")


# TRLC-LINKS: REQ-SND-853
def measured(rig):
    """{setting: [energy, sums]} with six figures each."""
    rows = {}
    for name, values in settings(rig.sound):
        energy, found = sums(rig, values)
        rows[name] = [float(f"{v:.6g}") for v in (energy, *found)]
    return rows


# TRLC-LINKS: REQ-SND-853
def same(rig):
    """Every setting sounds as its record."""
    path = rig.sound.path
    kept, now = load(path.parent.name).get(f"{path.parent.name}/{path.stem}", {}), measured(rig)
    yield list(kept) == list(now), f"the record has the settings {', '.join(kept) or 'of no sound'}"
    for name in (name for name in now if name in kept):
        off = moved(kept[name], np.array(now[name][1:]))
        yield off < MOVED or max(kept[name][0], now[name][0]) < 10 ** (SOFTEST / 10), \
            f"{name} is {off:.0f} dB from its record, {MOVED} at most"


# TRLC-LINKS: REQ-SND-853
def record(argv):
    """Writes the records of the sounds that argv names, or of all, and forgets sounds that are gone."""
    every = names()
    for kind in sorted({name.split("/")[0] for name in every}):
        table = {name: rows for name, rows in load(kind).items() if name in every}
        for name in (n for n in every if n.startswith(f"{kind}/") and (not argv or n.split("/")[1] in argv)):
            with tempfile.TemporaryDirectory(prefix="fx-") as work:
                table[name] = measured(fx_rig.Rig(fx_rig.source(name), work))
        store(kind, table)


TABLE = {name: [same] for name in names()}

if __name__ == "__main__":
    if sys.argv[1:2] == ["--record"]:
        sys.exit(record(sys.argv[2:]))
    sys.exit(fx_rig.main(TABLE, sys.argv[1:]))
