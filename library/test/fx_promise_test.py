#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
"""What every delay, every reverb and every effect with Mix promises, whatever else it does: a repeat stays on the
beat at any tempo, a small turn counts, a turned time neither clicks nor falls silent, at any moment, and the last
Feedback still ends.

  python3 library/test/fx_promise_test.py [SOUND ...]"""
import array
import itertools
import os
import random
import sys
import tempfile
from pathlib import Path
from unittest import mock

import sounds
from fx_checks import apart_by, dbs
from fx_move_test import ROUGH, names, ramp
from fx_rig import FS, main
from fx_signal import burst, envelope, plucked, rms, silence, then, tone
from fx_time_test import EVEN, STILL

BEATS = {5: 0.375, 6: 0.5, 8: 0.75, 9: 1.0, 11: 1.5, 12: 2.0, 14: 3.0, 15: 4.0}  # places in the menu of Sync: quarters
TEMPOS = (40.0, 60.0, 90.0, 150.0)
CHORD = [110, 164.81, 220, 277.18, 329.63]
MOMENTS = [k * 0.0173 for k in range(8)]  # no whole part of anything that repeats
QUICK = ("delay", "reverb", "modulation", "pitch")
PIECES = ("reverse_delay", "rhythm_taps", "glass_grains")  # no single repeat to time: fx_time_test.py
SWITCHED = ("Stutter", "Hold", "Freeze")
SILENT = -9  # dB that a sound may lose for 50 ms while its time is turned
SNAP = -40  # dB of a click above 4 kHz against the sound
SAME = -60  # dB of a difference that is only rounding
# How a delay is made to give plain repeats, where fx_time_test.py does not say it.
PLAIN = {**STILL, "swell_delay": {"Swell": 30, "Sens": 12}, "glass_grains": {"Plain": 100}, "rhythm_taps": {},
         "reverse_delay": {}, "grain_cloud": {}}

# What a delay adds to its repeats and has to allow for in their time.
IN_USE = {"pitch_delay": [{"Interval": 7}, {"Interval": -12}], "chorus_delay": [{"Depth": 100}], "tape_echo": [{"Wow Flutter": 100}],
          "three_head_echo": [{"Wow Flutter": 100}], "bucket_delay": [{"Mod": 100}], "lofi_delay": [{"Jitter": 100, "Rate": 6}],
          "filter_delay": [{"Sweep": 100, "Resonance": 80}], "pulse_delay": [{"Pulse": 40}]}


# TRLC-LINKS: REQ-SND-832
def plain(rig):
    return {**PLAIN[rig.sound.path.stem], **EVEN.get(rig.sound.path.stem, {})}


# TRLC-LINKS: REQ-SND-832
def fits(wanted, most):
    """A note of `wanted` ms, halved until the line holds it."""
    while wanted > 1.0001 * most:
        wanted /= 2
    return wanted


# TRLC-LINKS: REQ-SND-832
def repeat_after(rig, seconds, **values):
    """Time in ms from the end of a short tone to the end of its first repeat: a swell lets no shorter sound in."""
    note = 0.25
    y = rig.play(silence(0.3) + tone([600], note, 0.2) + silence(seconds), values.pop("moves", ()), **{**plain(rig), "Mix": 100, "Feedback": 0, **values})
    both = envelope(y[0], 0.001)  # the left side alone: a delay from side to side goes on to the right
    loud = max(both) - 9
    return max(i for i, v in enumerate(both) if v > loud) + 1 - round(1000 * (0.3 + note))


# TRLC-LINKS: REQ-SND-832
def on_the_beat(rig):
    """Every note at a slow and a fast tempo: the repeat falls on it, or on its half or quarter."""
    knob = rig.controls["Time"]
    for tempo, (menu, quarters) in itertools.product(TEMPOS, BEATS.items()):
        want = fits(60000 / tempo * quarters, knob.hi)
        got = repeat_after(rig, 0.001 * want + 0.3, Sync=menu, tempo=tempo)
        yield abs(got - want) < 0.01 * want + 6, f"{quarters} quarters at {tempo:.0f} bpm: {got:.0f} ms, wanted {want:.0f}"


# TRLC-LINKS: REQ-SND-832
def in_use(rig):
    """The repeat stays in time when what rests in the other checks is at work, at a short and a long Time."""
    for values in IN_USE[rig.sound.path.stem]:
        for ms in (150, 600):
            got = repeat_after(rig, 0.001 * ms + 0.3, Time=ms, **values)
            yield abs(got - ms) < 8, f"Time {ms} with {values}: {got} ms"


# TRLC-LINKS: REQ-SND-832
def small_turns(rig):
    """Time turned by one and by three percent moves the repeat by as much."""
    first = repeat_after(rig, 1, Time=500)
    for ms in (505, 515):
        got = repeat_after(rig, 1, moves=[(FS // 10, {"Time": ms})], Time=500)
        yield abs(got - first - (ms - 500)) <= 2, f"Time from 500 to {ms} moves the repeat by {got - first} ms"


# TRLC-LINKS: REQ-SND-832
def dies(rig):
    """The end of Feedback lets the repeats fade: after 10 s of 100 ms each they are 25 dB down and still falling."""
    knob = rig.controls["Feedback"]
    y = rig.play(then(plucked(CHORD, 1.0), 14), **{**plain(rig), "Mix": 100, "Feedback": knob.hi, ("Time" if "Time" in rig.controls else "Reach"): 100})[0]
    first, late, last = rms(y, 0.5, 1.5), rms(y, 10, 11), rms(y, 13, 14)
    yield (late < first - 25 and last < late - 3) or last < -100, f"Feedback {knob.hi:.0f}: {dbs((first, late, last))} dBFS after 1, 10 and 13 s"


# TRLC-LINKS: REQ-SND-848
def loses(y, still, when):
    """How far the softest 50 ms between two times lie under the softest of the sound at rest, over both sides."""
    softest = [min(max(a, b) for a, b in zip(*(envelope(c[round(when[0] * FS):round(when[1] * FS)], 0.05) for c in z), strict=True))
               for z in (y, still)]
    return softest[0] - softest[1]


# TRLC-LINKS: REQ-SND-848
def turned(knob, span):
    """A check that the wet sound is heard all the while `knob` goes through `span`, steadily and in small steps."""
    # TRLC-LINKS: REQ-SND-831
    def check(rig):
        x, a, b = tone(CHORD, 4.5), *span
        base = {**({"Feedback": 0} if "Feedback" in rig.controls else {}), **PLAIN.get(rig.sound.path.stem, {}), "Mix": 100}
        still = [rig.play(x, **{**base, knob: v}) for v in span]
        rest = max(still, key=lambda y: loses(y, y, (2, 4)) - min(envelope(y[0][2 * FS:4 * FS], 0.05)))
        for name, every in (("steadily", 32), ("in steps", round(0.06 * FS))):
            n = 2 * FS // every
            moves = [(2 * FS + every * k, {knob: a + (b - a) * (k + 1) / n}) for k in range(n)]
            lost = loses(rig.play(x, moves, **{**base, knob: a}), rest, (2, 4.2))
            yield lost > SILENT, f"{knob} turned {name} takes {-lost:.0f} dB"
    return check


# TRLC-LINKS: REQ-SND-848
def trembles(rig):
    """A song tempo that trembles, as an outer clock does, neither chops the repeats nor makes them click."""
    x, noise = tone(CHORD, 4), random.Random(2)
    base = {**plain(rig), "Mix": 100, "Feedback": 0, "Sync": 6}
    moves = [(FS + 960 * k, {"tempo": 120 + round(noise.uniform(-0.2, 0.2), 1)}) for k in range(140)]
    followed = [(FS * (k + 1), {"tempo": 120 * 1.005 ** k}) for k in range(3)]  # as the unit follows an outer clock
    still = rig.play(x, tempo=120, **base)
    for what, tempos in (("trembles by 0.2 bpm", moves), ("goes up by 0.5 % every two beats", followed)):
        lost = loses(rig.play(x, tempos, tempo=120, **base), still, (1.3, 3.8))
        yield lost > -3, f"a tempo that {what} takes {-lost:.0f} dB"


# TRLC-LINKS: REQ-SND-831
def snap(y, start, end):
    """dB of the highest peak above 4 kHz, from the third difference, which leaves little of a low sound: a step
    of 1 gives 3."""
    part = y[round(start * FS):round(end * FS)]
    return max(abs(part[i] - 3 * part[i - 1] + 3 * part[i - 2] - part[i - 3]) / 3 for i in range(3, len(part)))


# TRLC-LINKS: REQ-SND-831
def at_any_moment(knob, ends, **values):
    """A check that `knob`, switched or turned at once from the first to the second value and back, never snaps,
    whatever moment it is."""
    # TRLC-LINKS: REQ-SND-831
    def check(rig):
        x = tone([220], 2.6)
        base = {**({"Feedback": 0} if "Feedback" in rig.controls else {}), **PLAIN.get(rig.sound.path.stem, {}),
                **({"Mix": 100} if "Mix" in rig.controls else {}), **values}
        rest = max(snap(rig.play(x, **{**base, knob: v})[0], 1, 2.5) for v in ends)
        worst = 0
        for late in MOMENTS:
            go, back = (round((t + late) * FS / 32) * 32 for t in (1.0, 1.7))
            y = rig.play(x, [(go, {knob: ends[1]}), (back, {knob: ends[0]})], **{**base, knob: ends[0]})[0]
            worst = max(worst, snap(y, 0.98, 2.5))
        yield worst < max(1.5 * rest, 0.1 * 10 ** (SNAP / 20)), f"{knob} snaps by {worst / 0.1:.4f} of the sound at the worst moment, {rest / 0.1:.4f} at rest"
    return check


# TRLC-LINKS: REQ-SND-831
def joined(**values):
    """A check that the places where the sound joins its own pieces do not click: under a tone whose period fits into
    none of them, nothing snaps in two seconds."""
    # TRLC-LINKS: REQ-SND-831
    def check(rig):
        x = tone([331], 3.4)
        on = {k: v for k, v in values.items() if k in SWITCHED}
        worst = snap(rig.play(x, [(FS, on)] if on else [], **{**values, **dict.fromkeys(on, 0)})[0], 1.2, 3.3)
        yield worst < 0.1 * 10 ** (SNAP / 20), f"its joints snap by {worst / 0.1:.4f} of the sound with {values}"
    return check


# TRLC-LINKS: REQ-SND-831
def quick(rig):
    """No control ticks when a foot or a controller takes it from end to end in 20 ms, at three moments."""
    x = tone([220], 2.2)
    for c in rig.controls.values():
        if c.switch or c.choices or c.label in ("tempo", "Level", "Mix"):
            continue
        rest = max(snap(rig.play(x, **{c.label: v})[0], 1, 2) for v in (c.lo, (c.lo + c.hi) / 2, c.hi))
        worst = max(snap(rig.play(x, ramp(c, at, ends), **{c.label: ends[0]})[0], at, at + 0.2)
                    for at in (1.0, 1.0173, 1.0411) for ends in ((c.lo, c.hi), (c.hi, c.lo)))
        yield worst < max(2 * rest, 0.1 * 10 ** (SNAP / 20)), f"{c.label} ticks by {worst / 0.1:.4f} of the sound, {rest / 0.1:.4f} at rest"


# TRLC-LINKS: REQ-SND-832
def of_delay(stem, synced):
    """What a delay promises."""
    knob, span = ("Reach", (300, 700)) if stem == "grain_cloud" else ("Time", (300, 600))
    checks = [dies, turned(knob, span), at_any_moment(knob, (300, 437))]
    if stem in IN_USE:
        checks.append(in_use)
    if synced and stem not in PIECES:
        checks += [on_the_beat, small_turns, trembles, at_any_moment("Sync", (0, 9))]
    return checks


# TRLC-LINKS: REQ-SND-831, REQ-SND-832
def of_kind(kind, stem, text):
    """What a delay or a reverb promises: the sound `stem`, whose source is `text`."""
    if kind == "delay" and stem in PLAIN:
        return of_delay(stem, "syncMenu" in text)
    if kind == "reverb" and ("predelayK" in text or stem == "irverb"):
        return [turned("Pre Delay", (20, 180)), at_any_moment("Pre Delay", (20, 137))]
    return []


# TRLC-LINKS: REQ-SND-831, REQ-SND-832
def promises(name, text):
    """What the sound `name` promises by its kind and its controls."""
    kind, stem = name.split("/")
    return [quick] * (kind in QUICK and stem not in ROUGH) + of_kind(kind, stem, text)


# TRLC-LINKS: REQ-SND-839
def source(name):
    """The text of "category/sound"."""
    return next(p for p in (sounds.LIB / name).parent.glob(name.split("/")[1] + ".*") if p.suffix in (".dsp", ".c")).read_text()


# TRLC-LINKS: REQ-SND-831, REQ-SND-833
def bare(rig):
    """A new Pre Delay is faded in: through a room of one tap, which hides nothing, the wave does not snap where the
    old and the new time meet in opposite phase, 25.5 waves apart; and at rest only one time is heard."""
    with tempfile.NamedTemporaryFile() as room, mock.patch.dict(os.environ, RESPONSE=room.name):
        Path(room.name).write_bytes(array.array("f", [1.0]).tobytes())
        yield from at_any_moment("Pre Delay", (20, 20 + 25.5 / 0.22), Response=5, Spread=0, **{"High Cut": 18})(rig)
        x = burst(2, 0, 0.1)
        soon, later = (rig.play(x, Response=5, Mix=100, **{"Pre Delay": wait})[0] for wait in (0, 100))
        beside = apart_by([soon[FS:-4800]], [later[FS + 4800:]])
        yield beside < SAME, f"Pre Delay 100 is the same sound 100 ms later, but for {beside:.0f} dB"


TABLE = {name: promises(name, source(name)) for name in names()}
TABLE["delay/stutter"] += [at_any_moment("Stutter", (0, 1), Slice=125, Under=0, Fade=0),
                           at_any_moment("Auto", (0, 1), Slice=97, Repeats=2, Under=0, Fade=0)]
for joint, setting in {
    "delay/stutter": {"Stutter": 1, "Slice": 125, "Under": 0, "Fade": 0},
    "delay/hold_delay": {"Hold": 1, "Time": 300, "Mix": 100},
    "delay/reverse_delay": {"Time": 300, "Mix": 100, "Feedback": 0},
    "delay/glass_grains": {"Time": 300, "Mix": 100, "Feedback": 0, "Plain": 0},
    "delay/grain_cloud": {"Reach": 300, "Mix": 100, "Feedback": 0},
    "delay/pitch_delay": {"Time": 300, "Mix": 100, "Feedback": 0, "Interval": 7},
    "reverb/freeze_reverb": {"Freeze": 1, "Mix": 100},
}.items():
    TABLE[joint].append(joined(**setting))
TABLE["delay/glass_grains"].append(at_any_moment("Forward", (0, 1), Plain=0))
TABLE["reverb/irverb"] += [turned("Length", (3, 0.5)), at_any_moment("Length", (3, 0.5)), at_any_moment("Length", (0.3, 0.9)), bare]
TABLE = {name: checks for name, checks in TABLE.items() if checks}

if __name__ == "__main__":
    sys.exit(main(TABLE, sys.argv[1:]))
