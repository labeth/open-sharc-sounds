#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
"""How loud the library gets with every control at its loudest, against the levels at which the unit acts.

  python3 library/test/loudest.py        the chain, then each sound alone

The input is an open chord that just reaches full scale. Each place of the chain gets the sound that is the
loudest behind the ones before it, with every control where it makes the sound loudest: each is tried at both
ends and at every choice of a menu, one after the other, twice. That is a search, not a proof. A capture is left
out, for its level depends on the model that the player loads; a sound that loads a response has its own voice.
An instrument is measured with its loudest note or drum and counted with all its voices, or all drums, in step,
which is more than it can do.

The unit bypasses a sound at sound_far_db over full scale and silences a mix at mix_far_db (limits.toml). The
chain stays ROOM below the first; the second is far enough above it for the level of a part and a second part.
A longer chain can be louder still. ALONE is a bound for one sound, so that a new one far louder than the
rest is seen here."""

import concurrent.futures as cf
import json
import math
import sys
import tempfile
import tomllib
from pathlib import Path

import rig as measuring
import sounds

ROOM = 20  # dB
PART = 12  # dB, the most of the level of a part (dsp/proto/blocks.toml of open-helixlt-firmware)
SECOND = 3  # dB, a second part as loud
ALONE = 60  # dB
LIMITS = tomllib.loads((sounds.ABI / "limits.toml").read_text())["guard"]
BOOST = ("drive", "dynamics", "eq")
CHAIN = (BOOST, BOOST, BOOST, ("amp",), ("cab",))
CLASSES = ("dynamics", "eq", "amp", "cab", "drive", "filter", "modulation", "pitch", "delay", "reverb", "utility",
           "drums", "keys", "synth")
PLAYERS = ("capture",)  # as loud as the model that the player loads
BLOCK = 32
MEAN = BLOCK / 960  # the engine's mean over 20 ms, a step for each block


# TRLC-LINKS: REQ-SND-097
def level(y, outputs):
    """The highest mean square over 20 ms, summed over the outputs, in dB over full scale."""
    mean = most = 0.0
    step = BLOCK * outputs
    for k in range(0, len(y) - step + 1, step):
        mean += (sum(v * v for v in y[k:k + step]) / BLOCK - mean) * MEAN
        most = max(most, mean)
    return 10 * math.log10(most + 1e-20)


# TRLC-LINKS: REQ-SND-097
def places(control):
    """The values at which a control is tried."""
    choices = control.choices
    return [v for _, v in choices] if choices else [control.lo, control.hi]


# TRLC-LINKS: REQ-SND-097
def climb(controls, heard):
    """(level, values) with the controls where they make it loudest."""
    best, values = heard({}), {}
    for label, v in [(c.label, v) for c in controls * 2 for v in places(c)]:
        got = heard({**values, label: v})
        if got > best:
            best, values = got, {**values, label: v}
    return best, values


# TRLC-LINKS: REQ-SND-097
def struck(rig):
    """The level of an instrument at given values: its loudest note or drum, times its voices or drums."""
    # TRLC-LINKS: REQ-SND-097
    def heard(values):
        out = json.loads(rig.sound.run([("one", rig.setting(values))], "check", "inst"))
        notes = [note["on"]["rms"] for note in out[0]["notes"]]
        return max(notes) + 20 * math.log10(float(rig.sound.meta.get("nvoices", len(notes))))

    return heard


# TRLC-LINKS: REQ-SND-097
def turned_up(path, x):
    """(level in dB, name, first output) of a sound with its controls where they make it loudest."""
    with tempfile.TemporaryDirectory(prefix="snd-") as work:
        rig = measuring.Rig(path, Path(work))
        sound = rig.sound
        if sound.cls in sounds.INSTRUMENTS:
            return climb([c for c in sound.controls if not c.trigger], struck(rig))[0], rig.name, None
        best, values = climb(sound.controls,
                             lambda values: level(rig.run("render", [x], values), sound.outputs))
        return best, rig.name, rig.play(x, **values)


# TRLC-LINKS: REQ-SND-097
def full_chord():
    """The chord with its highest peak at full scale."""
    chord = measuring.strum()
    gain = 10 ** (-measuring.peak(chord) / 20)
    return [gain * v for v in chord]


# TRLC-LINKS: REQ-SND-097
def behind(classes, x):
    """(level in dB, name, first output) of every sound of these classes for the input x."""
    paths = [p for c in classes for p in sorted((sounds.LIB / c).iterdir())
             if p.suffix in (".dsp", ".c") and p.stem not in PLAYERS]
    with cf.ThreadPoolExecutor(2) as pool:
        yield from pool.map(turned_up, paths, [x] * len(paths))


# TRLC-LINKS: REQ-SND-097
def chain(places_of_it):
    """(level in dB, name) of the loudest sound at each place."""
    x = full_chord()
    for classes in places_of_it:
        most, name, x = max(behind(classes, x), key=lambda row: row[0])
        yield most, name


# TRLC-LINKS: REQ-SND-097
def holds(title, rows, limit):
    """Prints the rows and whether they stay below the limit; whether all do."""
    print(f"{title}, at most {limit} dB", flush=True)
    good = True
    for db, name in rows:
        good = good and db <= limit
        print(f"  {db:+6.1f} dB  {name}{'' if db <= limit else ': TOO LOUD'}", flush=True)
    return good


# TRLC-LINKS: REQ-SND-097
def main():
    sound, mix = LIMITS["sound_far_db"], LIMITS["mix_far_db"]
    alone = (row[:2] for c in CLASSES for row in behind((c,), full_chord()))
    good = [mix >= sound + PART + SECOND,
            holds("three boosts or drives, an amplifier, a cabinet", chain(CHAIN), sound - ROOM),
            holds("each sound alone", alone, ALONE)]
    return 0 if all(good) else 1


if __name__ == "__main__":
    sys.exit(main())
