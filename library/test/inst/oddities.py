# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
# SPDX-License-Identifier: GPL-3.0-or-later
"""Promises that only one or two instruments make; see promises.py."""
from itertools import combinations, pairwise

import numpy as np
from measures import brightness, changed, db, envelope, line, pitch_curve, rate, rms_db, tone_of
from promises import ABSENT, C4, HALF, lasting, level_at, loud, over, ratio
from sound import FS, hz


# TRLC-LINKS: REQ-SND-888
def answers(measure, least, **how):
    """The more of the control, the more a hard touch differs from a soft one."""
    # TRLC-LINKS: REQ-SND-888
    def check(knob):
        apart = [np.subtract(*(measure(knob.at(v, velocity=t, **how)) for t in knob.touch[::-1])) for v in knob.steps]
        gained = np.sign(least) * np.diff(apart)
        knob.within((abs(least), np.inf), gained.sum(), 'all')
        knob.within((0, np.inf), gained.min(), 'each half')
    return check


# TRLC-LINKS: REQ-SND-888
def half_dark(x):
    """Milliseconds until the tone has fallen half of its way."""
    tone = np.array([brightness(x[a:a + 1920]) for a in range(0, len(x) - 1920, 480)])
    return 10 * int(np.argmax(tone < 0.5 * (tone.max() + tone[-1])))


# TRLC-LINKS: REQ-SND-888
def opens_in(value, **others):
    """The tone is brightest at the time that the control shows."""
    # TRLC-LINKS: REQ-SND-888
    def check(knob):
        x = knob.at(value, seconds=2.5 * value / 1000, **others)
        tone = [brightness(x[a:a + 1920]) for a in range(0, len(x) - 1920, 480)]
        knob.within((0.6 * value, 1.2 * value), 10 * int(np.argmax(tone)) + 20, value)
    return check


# TRLC-LINKS: REQ-SND-888
def opens_from(base, value, loss):
    """Without a control for the filter at rest: it opens from `base` Hz by the semitones that the control shows."""
    # TRLC-LINKS: REQ-SND-888
    def check(knob):
        at = np.arange(1, 24) * C4
        x, full = (knob.at(v, seconds=0.06, skip=0.02) for v in (value, knob.top))
        lost = np.array([line(full, f) - line(x, f) for f in at])
        found = 12 * np.log2(at[int(np.argmax(lost > loss))] / base)
        knob.within((value - 6, value + 3), found, value)
    return check


# TRLC-LINKS: REQ-SND-888
def modulates(places, strength):
    """A modulator at r times the note puts lines at r + 1; the control is r."""
    # TRLC-LINKS: REQ-SND-888
    def check(knob):
        for value in places:
            levels = {r: line(knob.at(r, seconds=0.4, **strength), (value + 1) * C4) for r in places}
            knob.bench.assertEqual(max(levels, key=levels.get), value)
            knob.within((6, 300), levels[value] - sorted(levels.values())[-2], value)
    return check


# TRLC-LINKS: REQ-SND-888
def multiples(values=(0.5, 3, 8), **others):
    """A sine at as many times the note as the control shows."""
    # TRLC-LINKS: REQ-SND-888
    def check(knob):
        for value in values:
            levels = {v: line(knob.at(v, **others), value * C4) for v in values}
            knob.within((-60, 0), levels[value], value)
            knob.within((-300, ABSENT), max(x for v, x in levels.items() if v != value) - levels[value], value)
    return check


# TRLC-LINKS: REQ-SND-888
def strongest(values, **others):
    """The strongest overtone lies as many semitones over the note as the control shows."""
    # TRLC-LINKS: REQ-SND-888
    def check(knob):
        for value in values:
            x = knob.at(value, **others)
            found = max(range(1, 17), key=lambda n: line(x, n * C4))
            knob.bench.assertEqual(found, round(ratio(value)), value)
    return check


# TRLC-LINKS: REQ-SND-888
def reach(name, on):
    """The operators that are heard in an algorithm such as `4>3>1 2>1` when only those in `on` work."""
    edges, heard = {}, set()
    for chain in name.split():
        groups = [set(map(int, g.split('+'))) for g in chain.split('>')]
        heard |= groups[-1]
        for a, b in pairwise(groups):
            edges.update({k: edges.get(k, set()) | b for k in a})
    found = heard & on
    while (more := {a for a in on if edges.get(a, set()) & found} - found):
        found |= more
    return heard, found


SOME_WORK = [set(c) for size in (1, 2, 3) for c in combinations((2, 3, 4), size)]
RATIOS = {'Ratio 1': 4, 'Ratio 2': 1, 'Ratio 3': 2.5, 'Ratio 4': 7}


# TRLC-LINKS: REQ-SND-888
def working(on):
    """The levels at which only the first operator and those in `on` work."""
    return {'Level %d' % k: 10 * (k in on) for k in (2, 3, 4)}


# TRLC-LINKS: REQ-SND-888
def way(knob, value, on):
    """Those of the operators in `on` without which the sound is another one."""
    x, *without = (knob.at(value, seconds=0.3, Brightness=3, **RATIOS, **working(w)) for w in (on, *(on - {k} for k in sorted(on))))
    return {k for k, y in zip(sorted(on), without, strict=True) if changed(y, x) > -40}


# TRLC-LINKS: REQ-SND-888
def algorithms(names):
    """Each operator changes the sound exactly when the name of the algorithm gives it a way to the output."""
    # TRLC-LINKS: REQ-SND-888
    def check(knob):
        for value, name in enumerate(names):
            for on in SOME_WORK:
                knob.bench.assertEqual(way(knob, value, on), reach(name, on | {1})[1] - {1}, (name, on))
            silent = knob.at(value, seconds=0.3, Brightness=0, **RATIOS, **working({2, 3, 4}))
            found = {k for k in (1, 2, 3, 4) if line(silent, RATIOS['Ratio %d' % k] * C4) > -40}
            knob.bench.assertEqual(found, reach(name, {1, 2, 3, 4})[0], name)
    return check


# TRLC-LINKS: REQ-SND-888
def vowels(knob):
    """oo, oh, ah, eh and ee: the second formant stands out of the gap under it."""
    for vowel, (first, second) in enumerate(((300, 700), (450, 850), (750, 1200), (550, 1800), (290, 2300))):
        x = knob.at(2.5 * vowel, note=36, velocity=0.7, skip=0.5)
        gap = 0.5 * (first + second) if vowel < 3 else 0.6 * second
        knob.bench.assertGreater(peak_near(x, second) - peak_near(x, gap), 3, vowel)


# TRLC-LINKS: REQ-SND-888
def peak_near(x, f):
    return max(line(x, n * hz(36)) for n in {int(f / hz(36)), int(f / hz(36)) + 1})


# TRLC-LINKS: REQ-SND-888
def formant_moves(value, place, **others):
    """The first formant moves by as many semitones as the control shows."""
    # TRLC-LINKS: REQ-SND-888
    def check(knob):
        for v in (-value, 0, value):
            x = knob.at(v, note=36, skip=0.5, **others)
            harmonics = np.arange(int(0.6 * place / hz(36)), int(1.55 * place / hz(36)) + 1) * hz(36)
            power = np.array([10 ** (line(x, f) / 10) for f in harmonics])
            centre = float(np.sum(harmonics[power > power.max() / 8] * power[power > power.max() / 8]) / np.sum(
                power[power > power.max() / 8]))
            knob.within((v - 1.5, v + 1.5), 12 * np.log2(centre / place), v)
    return check


# TRLC-LINKS: REQ-SND-888
def bent(knob):
    """Saw has all harmonics, square has the odd ones, and the resonance stands over the note."""
    saw, square, resonant = (knob.at(v, seconds=0.5, Bend=10) for v in (0, 1, 2))
    knob.within((-12, 0), over(2)(saw), 'second harmonic of the saw')
    knob.within((-16, 0), over(3)(square), 'third harmonic of the square')
    knob.within((-300, -40), over(2)(square), 'second harmonic of the square')
    knob.bench.assertGreater(max(range(1, 40), key=lambda n: line(resonant, n * C4)), 4)


# TRLC-LINKS: REQ-SND-888
def excited_at(places, **others):
    """A string plucked at 1 / n of its length has no nth harmonic: places is {value: n}."""
    # TRLC-LINKS: REQ-SND-888
    def check(knob):
        for value, n in places.items():
            x = knob.at(value, seconds=0.5, **others)
            beside = min(line(x, k * C4) for k in (n - 1, n + 1))
            knob.within((-300, -12), line(x, n * C4) - beside, '%s: harmonic %d' % (value, n))
    return check


# TRLC-LINKS: REQ-SND-888
def pickups(knob):
    """The bridge is thinner than the neck, both together lie between, and against each other they lose the note."""
    neck, bridge, both, thin = (knob.at(v, seconds=0.5) for v in range(4))
    knob.bench.assertGreater(over(6, 1)(bridge), over(6, 1)(neck) + 6)
    knob.within((over(6, 1)(neck), over(6, 1)(bridge)), over(6, 1)(both), 'both')
    knob.bench.assertLess(line(thin, C4), line(both, C4) - 6)


# TRLC-LINKS: REQ-SND-888
def turns(knob):
    """A rotating speaker makes about 40 turns a minute, or 400."""
    for value, speed in ((1, (0.6, 0.8)), (2, (6, 7.4))):
        x = knob.at(value, seconds=9, skip=4, effect=True, Bar_2=8)
        knob.within(speed, rate(db(tone_of(x, 4 * C4))[9600:-9600]), value)
    still = db(tone_of(knob.at(0, seconds=3, skip=1, effect=True, Bar_2=8), 4 * C4))[9600:-9600]
    knob.within((0, 0.1), np.ptp(still), 'off')


# TRLC-LINKS: REQ-SND-888
def stands_wide(knob):
    """At 0 both sides are the same; the more of the control, the more they differ."""
    how = {'Spread': 5, 'Mix': 10}
    left, right = ([knob.at(v, side=side, **how) for v in (0, 5, 10)] for side in (0, 1))
    none, half, full = (rms_db(a - b) for a, b in zip(left, right, strict=True))
    knob.within((-300, -90), none, 0)
    knob.within(HALF, half - full, 5)
    knob.within((-9, 6), full - rms_db(left[2]), 10)


# TRLC-LINKS: REQ-SND-888
def arpeggio_speed(knob):
    """The control shows steps per second, and a chord has three of them."""
    for value in (9, 18):
        curve = level_at(1)(knob.at(value, seconds=5, skip=2, Chord=1))[9600:-9600]
        knob.within((0.95 * value, 1.05 * value), 3 * rate(curve), value)


# TRLC-LINKS: REQ-SND-888
def percussion_dies(knob):
    """The second harmonic is 30 dB down after half of the time that the control shows."""
    knob.within((240, 360), lasting(knob.at(600, seconds=0.8, Percussion=1), 2), 600)


# ---- the synthesiser that listens to a guitar ----
# TRLC-LINKS: REQ-SND-877, REQ-SND-888
def octaves(knob):
    for value in (-1, 0, 1):
        x = knob.at(value, skip=0.4)
        found = min(r for r in (0.5, 1, 2) if line(x, r * C4) > loud(x) - 25)
        knob.bench.assertEqual(found, 2 ** value)


# TRLC-LINKS: REQ-SND-877, REQ-SND-888
def adds_the_guitar(knob):
    """What the control adds is the input, in proportion."""
    none, half, full = (knob.at(v) for v in (0, 5, 10))
    knob.within((-6.1, -5.9), rms_db(half - none) - rms_db(full - none), 'half')
    knob.within((-0.2, 0.2), rms_db(full - none) - rms_db(knob.heard_by()), 'full')


# TRLC-LINKS: REQ-SND-877, REQ-SND-888
def shuts(knob):
    """Under the level that the control shows nothing is heard, over it the synthesiser plays."""
    level = float(db(np.max(np.abs(knob.heard_by()))))
    knob.within((-300, -90), loud(knob.at(level + 2)), 'shut')
    knob.within((-60, 0), loud(knob.at(level - 6)), 'open')


# TRLC-LINKS: REQ-SND-877, REQ-SND-888
def follows_in(value):
    """From string to string the pitch is there after the time that the control shows."""
    # TRLC-LINKS: REQ-SND-877, REQ-SND-888
    def check(knob):
        s = knob.bench.voice(knob.path, {**knob.still, knob.label: value})
        x = np.concatenate([knob.heard_by(60, 0.5), knob.heard_by(67, 1.2)])
        cents = pitch_curve(s.run(len(x) / FS, x[None])[0], hz(67), 1.7)[24000:]
        end = int(value * FS / 1000)
        knob.within((-650, -60), np.median(cents[end // 5 - 480:end // 5 + 480]), 'on the way')
        knob.within((-20, 20), np.median(cents[end + 2400:end + 7200]), 'there')
    return check


# TRLC-LINKS: REQ-SND-888
def silent_after(milliseconds):
    """Dampers without a control: 30 dB down after half of the time that they need."""
    # TRLC-LINKS: REQ-SND-888
    def check(knob):
        level = envelope(np.atleast_2d(knob.at(0, seconds=0.5, off=0.5)))
        knob.within((0, milliseconds), int(np.argmax(level < level[0] / 31.6)), 'dampers')
    return check
