# SPDX-License-Identifier: GPL-3.0-or-later
# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
"""What all effects have in common, asked of each in turn: the ends of every knob, alone and two at a time, silence after
the sound at each of them, and synced speeds and times over all tempos.

By hand, all pairs of knobs of all effects, which takes half an hour: fx_ends_test.py --pairs [SOUND ...]"""
import itertools
import math
import sys

import fx_rig
from fx_move_test import names
from fx_signal import FS, db, plucked, rms, silence

STEP = 0.4  # s for which a pair of ends stays
AT_ONCE = 200  # settings: the harness takes 256
LOUDEST = 12  # dBFS that a peak may reach under a phrase that peaks near -10
AS_BEFORE = 4  # dB: a slow sweep is at another place then
CHORDS = (110, 164.81, 220), (82.41, 123.47, 164.81), (146.83, 220, 293.66)
BEATS = {1: 1 / 6, 2: 1 / 8 * 1.5, 3: 1 / 4, 4: 1 / 3, 6: 1 / 2, 8: 3 / 4, 9: 1, 11: 1.5, 12: 2, 15: 4}  # menu: quarters
TEMPOS = (30, 53, 120, 187, 300)
ALIKE = -40  # dB: a synced speed or time beside the same one set by the knob
STEPS = {"pitch/step_shifter": -20}  # a step that falls just on a sample may begin at the next one
# The first has no knob beside the menu; the other draws a new value at each step, another one if that is a sample later.
APART = {"delay/stutter", "filter/random_filter"}
HOLDS = {"Hold", "Freeze"}  # to go on sounding is what they are for


# TRLC-LINKS: REQ-SND-943
def played(seconds):
    """Chords, one a second."""
    return list(itertools.chain.from_iterable(plucked(CHORDS[k % 3], 1.0)[:FS] for k in range(math.ceil(seconds))))[:round(seconds * FS)]


# TRLC-LINKS: REQ-SND-943
def knobs(rig):
    """{label: its two ends}, without what the host sets."""
    return {n: (c.lo, c.hi) for n, c in rig.controls.items() if n != "tempo"}


# TRLC-LINKS: REQ-SND-943
def highest(y):
    return db(max(abs(v) for side in y for v in side))


# TRLC-LINKS: REQ-SND-943
def together(settings):
    """A check that plays on through the settings, one after the other, and then as before."""
    # TRLC-LINKS: REQ-SND-943
    def check(rig):
        rest = {n: c.init for n, c in rig.controls.items()}
        for part in range(0, len(settings), AT_ONCE):
            chosen = settings[part:part + AT_ONCE]
            length = STEP * len(chosen)
            x = played(length)
            moves = [(round(k * STEP * FS), {**rest, **s}) for k, s in enumerate(chosen)]
            y = rig.play(x + silence(3) + played(3), [*moves, (len(x), rest)])
            loud = highest(y)
            if loud >= LOUDEST:
                worst = max(range(len(chosen)), key=lambda k: highest([side[round(k * STEP * FS):round((k + 1) * STEP * FS)] for side in y]))
                yield False, f"peaks at {loud:.0f} dBFS, with {chosen[worst]}"
            else:
                yield True, f"{len(chosen)} settings peak at {loud:.0f} dBFS"
            fresh, after = (rms(z[0][-2 * FS:]) for z in (rig.play(silence(3) + played(3)), y))
            yield abs(after - fresh) < AS_BEFORE, f"and leave it {after - fresh:+.1f} dB beside a fresh one"
    return check


# TRLC-LINKS: REQ-SND-943
def singles(rig):
    """Every knob at each of its ends."""
    yield from together([{n: end} for n, both in knobs(rig).items() for end in both])(rig)


# TRLC-LINKS: REQ-SND-943
def pairs(rig):
    """Every two knobs at each of their ends."""
    yield from together([{a: p, b: q} for (a, ends), (b, others) in itertools.combinations(knobs(rig).items(), 2)
                         for p in ends for q in others])(rig)


# TRLC-LINKS: REQ-SND-944
def falls_silent(rig):
    """After the playing, each setting falls: 4 s later it is softer, or nothing is left."""
    settings = [(label, end) for label, ends in knobs(rig).items() for end in ends if not (label in HOLDS and end)]
    for label, end in settings:
        y = rig.play(played(1) + silence(5), **{label: end})
        early, late = (max(rms(side, *span) for side in y) for span in ((1, 4), (5, 6)))
        yield late < max(early - 1, -80), f"{label} {end:g}: {early:.0f} dBFS after the playing, {late:.0f} dBFS 4 s later"


# TRLC-LINKS: REQ-SND-942
def in_time(rig):
    """A note of the menu at a tempo is the same as its length set by the knob; a time that is too long is halved."""
    name = f"{rig.sound.path.parent.name}/{rig.sound.path.stem}"
    label = "Time" if "Time" in rig.controls else "Speed"
    notes = [(tempo, menu, 60 / tempo * quarters) for tempo, (menu, quarters) in itertools.product(TEMPOS, BEATS.items())]
    synced = [{"Sync": menu, "tempo": tempo} for tempo, menu, _ in notes]
    turned = [{label: halved(1000 * s, rig.controls[label].hi) if label == "Time" else 1 / s, "tempo": tempo} for tempo, _, s in notes]
    x = played(len(notes))
    ours, theirs = (rig.play(x, [(k * FS, v) for k, v in enumerate(way)][1:], **way[0])[0] for way in (synced, turned))
    for k, (one, other) in enumerate(zip(synced, turned, strict=True)):
        part = slice(k * FS, (k + 1) * FS)
        beside = rms([a - b for a, b in zip(ours[part], theirs[part], strict=True)]) - rms(theirs[part])
        yield beside < STEPS.get(name, ALIKE), f"{one} is {beside:.0f} dB beside {other}"


# TRLC-LINKS: REQ-SND-942
def halved(ms, longest):
    """A time that a line of `longest` can hold."""
    while ms > longest:
        ms /= 2
    return ms


# TRLC-LINKS: REQ-SND-942
def follows(name):
    """Whether the effect `name` has a menu of notes and a knob that it stands for."""
    text = fx_rig.source(name).read_text()
    return "ync" in text and name not in APART


TABLE = {name: [singles] + [falls_silent] * (name != "utility/tone_generator") + [in_time] * follows(name) for name in names()}

if __name__ == "__main__":
    long = "--pairs" in sys.argv
    sys.exit(fx_rig.main({key: [pairs] for key in TABLE} if long else TABLE, [a for a in sys.argv[1:] if a != "--pairs"]))
