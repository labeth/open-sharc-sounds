# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
# SPDX-License-Identifier: GPL-3.0-or-later
"""What the label and the unit of a control promise, as checks for the table in knobs.py.

A promise is a function (knob) that measures the sound at a few settings of one control and compares it with
what follows from the label: 7 semitones are a factor of 1.498, half a level is -6 dB, 800 ms are 800 ms."""
from dataclasses import dataclass, replace
from pathlib import Path
from typing import NamedTuple

import numpy as np
from bench import Bench
from measures import (
    brightness,
    centre,
    changed,
    db,
    envelope,
    fall_time,
    line,
    lines,
    loudness,
    pitch_curve,
    rate,
    ripple,
    rms_db,
    tone_of,
)
from sound import FOLLOWED, FS, hz

C4 = hz(60)
HALF = (-6.8, -5.2)                                     # half of an amplitude, in dB
ABSENT = -45                                            # a line that is not there, against one that is


# TRLC-LINKS: REQ-SND-888
def ratio(semitones):
    return 2 ** (semitones / 12)


# TRLC-LINKS: REQ-SND-877, REQ-SND-888
def guitar_string(f, seconds, peak):
    """Eight harmonics that fade, those at the top first."""
    t = np.arange(round(seconds * FS)) / FS
    x = sum(np.sin(2 * np.pi * n * f * t) * np.exp(-t * (0.5 + 0.3 * n)) / n for n in range(1, 9))
    return (peak * x / np.abs(x).max()).astype(np.float32)


class Play(NamedTuple):
    """How a sound is played for a measurement: a key held for `seconds`, less the first `skip`, or what comes in
    the `off` seconds after it; with the effects of the sound or without; and the side that is measured."""
    seconds: float = 1.0
    note: int = 60
    velocity: float = 0.8
    skip: float = 0.0
    off: float = 0.0
    effect: bool = False
    side: int = 0


@dataclass(frozen=True)
class Knob:
    """One control of one sound at the settings where its work can be measured.

    steps: the settings between which a measure moves. touch: a soft and a hard stroke. corners: the settings of
    a filter in Hz. slack: dB by which a harmonic may miss its wave."""
    bench: Bench
    path: Path
    label: str
    still: dict
    steps: tuple = (0, 5, 10)
    touch: tuple = (0.55, 1.0)
    corners: tuple = (700, 2000)
    slack: float = 2.0

    # TRLC-LINKS: REQ-SND-888
    @property
    def top(self):
        return self.end_of(self.label)

    # TRLC-LINKS: REQ-SND-888
    def end_of(self, label):
        """The highest setting of a control of the same sound."""
        return self.bench.voice(self.path).ranges[label][1]

    # TRLC-LINKS: REQ-SND-888
    def at(self, value, **how):
        """The sound with the control at `value`. What is no part of Play is another control; `_` in its name
        stands for a space."""
        play = Play(**{k: v for k, v in how.items() if k in Play._fields})
        others = {k.replace('_', ' '): v for k, v in how.items() if k not in Play._fields}
        values = {**self.still, **others, self.label: value}
        x = self.played(values, play)
        if play.effect:
            x = self.bench.heard(self.path, values, x)
        return x[play.side][round((play.seconds if play.off else play.skip) * FS):]

    # TRLC-LINKS: REQ-SND-877, REQ-SND-888
    def played(self, values, play):
        s = self.bench.voice(self.path, values)
        s.run(FOLLOWED)
        if s.inputs:
            return s.run(play.seconds, self.heard_by(play.note, play.seconds, play.velocity)[None])
        x = s.note(play.note, play.seconds, play.velocity)
        return np.concatenate([x, s.release(play.off)], axis=1) if play.off else x

    # TRLC-LINKS: REQ-SND-877, REQ-SND-888
    def heard_by(self, note=60, seconds=1.0, velocity=0.8):
        """The string that is plucked for a sound that listens to a guitar."""
        return guitar_string(hz(note), seconds, 0.4 * velocity)

    # TRLC-LINKS: REQ-SND-888
    def within(self, bounds, value, what):
        self.bench.within(bounds, value, '%s: %s' % (self.label, what))


# TRLC-LINKS: REQ-SND-888
def tried(check, **conditions):
    """The check with other steps, touch, corners or slack."""
    return lambda knob: check(replace(knob, **conditions))


# ---- levels ----
# TRLC-LINKS: REQ-SND-888
def decibels(**how):
    """The level changes by what the control shows."""
    # TRLC-LINKS: REQ-SND-888
    def check(knob):
        reference = rms_db(knob.at(0, **how))
        for value in (-24, -9, 12):
            knob.within((value - 0.3, value + 0.3), rms_db(knob.at(value, **how)) - reference, value)
    return check


# TRLC-LINKS: REQ-SND-888
def level_of(harmonic, **others):
    """The control is the level of the part at a multiple of the note."""
    # TRLC-LINKS: REQ-SND-888
    def check(knob):
        full, middle, none = (line(knob.at(v, seconds=2, **others), harmonic * C4) for v in (10, 5, 0))
        knob.within((-50, 0), full, 'full')
        knob.within(HALF, middle - full, 'half')
        knob.within((-300, ABSENT), none - full, 'off')
    return check


# TRLC-LINKS: REQ-SND-888
def fades(first, second, **others):
    """From one part to another, both at half in the middle."""
    # TRLC-LINKS: REQ-SND-888
    def check(knob):
        ends = [knob.at(v, seconds=2, **others) for v in (0, 5, 10)]
        for f, order in ((first, ends), (second, ends[::-1])):
            full, middle, none = (line(x, f * C4) for x in order)
            knob.within(HALF, middle - full, 'half of %s' % f)
            knob.within((-300, ABSENT), none - full, 'without %s' % f)
    return check


# TRLC-LINKS: REQ-SND-888
def drawbar(feet):
    """A pipe of 8 feet sounds the key. A step of the bar is 3 dB, and 0 is silence."""
    # TRLC-LINKS: REQ-SND-888
    def check(knob):
        levels = {v: line(knob.at(v), C4 * 8 / feet) for v in (8, 7, 4, 1, 0)}
        for v in (7, 4, 1):
            knob.within((3 * (v - 8) - 0.5, 3 * (v - 8) + 0.5), levels[v] - levels[8], v)
        knob.within((-300, ABSENT), levels[0] - levels[8], 0)
    return check


# TRLC-LINKS: REQ-SND-888
def grows(measure, least, **how):
    """A measure of the sound rises by at least `least` over the control, and in both halves. A negative
    `least` stands for a fall."""
    # TRLC-LINKS: REQ-SND-888
    def check(knob):
        low, middle, high = (np.sign(least) * measure(knob.at(v, **how)) for v in knob.steps)
        knob.within((abs(least), np.inf), high - low, 'all')
        knob.within((abs(least) / 10, np.inf), middle - low, 'first half')
        knob.within((abs(least) / 10, np.inf), high - middle, 'second half')
    return check


# TRLC-LINKS: REQ-SND-888
def departs(little=-20, much=-20, **how):
    """What is no copy of the sound at 0 grows: under `little` dB of the whole at 1, over `much` at 10. This is
    how an overload shows, and an ensemble."""
    # TRLC-LINKS: REQ-SND-888
    def check(knob):
        plain, first, middle, last = (knob.at(v, **how) for v in (0, 1, 5, 10))
        knob.within((-300, little), changed(plain, first), 1)
        knob.within((changed(plain, first), changed(plain, last)), changed(plain, middle), 5)
        knob.within((much, 0), changed(plain, last), 10)
    return check


# TRLC-LINKS: REQ-SND-888
def adds(least, band, **how):
    """The control is the level of something of its own beside the sound at 0: `least` dB against that sound at
    10, half of it at 5, and with the centre of its spectrum between two frequencies."""
    # TRLC-LINKS: REQ-SND-888
    def check(knob):
        plain, half, full = (knob.at(v, **how) for v in (0, 5, 10))
        knob.within((least, 20), loud(full - plain) - loud(plain), 'full')
        knob.within(HALF, loud(half - plain) - loud(full - plain), 'half')
        knob.within(band, centre(full - plain), 'centre')
    return check


# ---- pitches ----
# TRLC-LINKS: REQ-SND-888
def cents_apart(harmonic=8, values=(0, 20, 40), **others):
    """The outermost lines of a harmonic lie as far apart as the control shows."""
    # TRLC-LINKS: REQ-SND-888
    def check(knob):
        for value in values:
            found = lines(knob.at(value, seconds=4, **others), harmonic * C4)
            apart = 1200 * np.log2(max(found) / min(found))
            knob.within((value - 1.5, value + 1.5), apart, value)
    return check


# TRLC-LINKS: REQ-SND-888
def interval(values=(-12, 7, 19), base=0, **others):
    """A second pitch as many semitones over the first as the control shows, and not elsewhere."""
    # TRLC-LINKS: REQ-SND-888
    def check(knob):
        for value in values:
            place = ratio(value) * C4
            there, not_there = (line(knob.at(v, **others), place) for v in (value, base))
            knob.within((-60, 0), there, value)
            knob.within((-300, -20), not_there - there, '%s at %s' % (value, base))
    return check


# TRLC-LINKS: REQ-SND-888
def steps(offered):
    """An arpeggio of three steps with the intervals that the menu names."""
    # TRLC-LINKS: REQ-SND-888
    def check(knob):
        for value, chord in enumerate(offered):
            x = knob.at(value, seconds=0.75, Speed=4)
            for i, semitones in enumerate(chord):
                part = x[round((0.25 * i + 0.08) * FS):round((0.25 * i + 0.23) * FS)]
                levels = {s: line(part, ratio(s) * C4) for s in {s for c in offered for s in c}}
                knob.bench.assertEqual(max(levels, key=levels.get), semitones, (value, i))
    return check


# TRLC-LINKS: REQ-SND-888
def vibrato(harmonic=4, speed=(4, 7), **others):
    """The pitch swings as many cents to each side as the control shows, at the speed of a singer."""
    # TRLC-LINKS: REQ-SND-888
    def check(knob):
        still, moved = (pitch_curve(knob.at(v, seconds=5, skip=2.5, **others), harmonic * C4)[9600:-9600] for v in (0, 40))
        knob.within((0, 1), np.ptp(still) / 2, 0)
        knob.within((0.88 * 40, 1.08 * 40), np.ptp(moved) / 2, 40)
        knob.within(speed, rate(moved), 'speed')
    return check


# TRLC-LINKS: REQ-SND-888
def speeds(values, curve, **others):
    """What `curve` takes from the sound goes up and down as often in a second as the control shows."""
    # TRLC-LINKS: REQ-SND-888
    def check(knob):
        for value in values:
            found = rate(curve(knob.at(value, seconds=5, skip=2, **others))[9600:-9600])
            knob.within((0.95 * value, 1.05 * value), found, value)
    return check


# TRLC-LINKS: REQ-SND-888
def in_time(curve, cycles=1, **others):
    """A quarter and a half note of the song, at two tempos; `cycles` of them go into one round of the curve."""
    # TRLC-LINKS: REQ-SND-888
    def check(knob):
        for note, tempo, speed in ((9, 120, 2), (9, 210, 3.5), (12, 210, 1.75)):
            found = cycles * rate(curve(knob.at(note, seconds=6, skip=1, tempo=tempo, **others))[9600:-9600])
            knob.within((0.93 * speed, 1.07 * speed), found, (note, tempo))
    return check


# TRLC-LINKS: REQ-SND-888
def level_at(harmonic):
    return lambda x: db(tone_of(x, harmonic * C4))


# TRLC-LINKS: REQ-SND-888
def pitch_at(harmonic):
    return lambda x: pitch_curve(x, harmonic * C4)


# TRLC-LINKS: REQ-SND-888
def slides(milliseconds=400, harmonic=1):
    """A tied note is on its way at a third of the time and within 20 cents of its pitch at the end of it."""
    # TRLC-LINKS: REQ-SND-888
    def check(knob):
        s = knob.bench.voice(knob.path, {**knob.still, knob.label: milliseconds, 'legato': 1})
        s.note(60, 0.5)
        y = s.note(67, 1.0)[0]
        place = harmonic * hz(67)
        cents = pitch_curve(np.concatenate([y, y[-4800:]]), place, 1.7)
        end = int(milliseconds * FS / 1000)
        knob.within((-650, -30), np.median(cents[end // 5 - 480:end // 5 + 480]), 'on the way')
        knob.within((-20, 20), np.median(cents[end:end + 960]), 'there')
    return check


# TRLC-LINKS: REQ-SND-888
def starts_off(value, seconds=0.09, harmonic=1):
    """A note starts as many semitones away as the control shows, and is at its pitch soon after."""
    # TRLC-LINKS: REQ-SND-888
    def check(knob):
        x = knob.at(value, seconds=1, note=72)
        start = harmonic * hz(72) * ratio(value)
        s = np.abs(np.fft.rfft(x[24:384] * np.hanning(360), 48000))
        first = int(start / ratio(8))
        found = first + int(np.argmax(s[first:int(start * ratio(8))]))
        knob.within((start / ratio(4), start * ratio(4)), found, 'start')
        tail = pitch_curve(x, harmonic * hz(72))[round(1.5 * seconds * FS):-9600]
        knob.within((-25, 25), np.median(tail), 'end')
    return check


# ---- filters ----
# TRLC-LINKS: REQ-SND-888
def corner(pair, loss, note=60):
    """The frequency at which a filter takes `loss` dB off; pair is the sound through it, and with it open."""
    at = np.arange(1, int(16000 / hz(note))) * hz(note)
    lost = np.array([line(pair[1], f) - line(pair[0], f) for f in at])
    k = int(np.argmax(lost > loss))
    if k == 0:
        return float(at[0] if lost[0] > loss else at[-1])
    part = (loss - lost[k - 1]) / (lost[k] - lost[k - 1])
    return float(at[k - 1] * (at[k] / at[k - 1]) ** part)


# TRLC-LINKS: REQ-SND-888
def cutoff(loss, over=1.0, **others):
    """The filter takes `loss` dB off at `over` times the frequency that the control shows; both follow from the
    kind of the filter: 3 dB for each pole at its corner, less where it resonates."""
    # TRLC-LINKS: REQ-SND-888
    def check(knob):
        top = knob.at(knob.top, **others)
        for value in knob.corners:
            found = corner((knob.at(value, **others), top), loss) / over
            knob.within((value / ratio(2), value * ratio(2)), found, value)
    return check


# TRLC-LINKS: REQ-SND-888
def low_cut(knob):
    """A high-pass of one pole: 3 dB less at the frequency that the control shows."""
    f = 2 * C4
    change = line(knob.at(f), f) - line(knob.at(20), f)
    knob.within((-4, -2.2), change, 'at the corner')


# TRLC-LINKS: REQ-SND-888
def opens(loss, lift=(24, 24), **how):
    """The envelope lifts the filter: lift is a setting and the semitones that follow from it."""
    how = {'seconds': 1.0, 'skip': 0.5, **how}

    # TRLC-LINKS: REQ-SND-888
    def check(knob):
        pair = knob.at(lift[0], **{**how, 'Cutoff': 500}), knob.at(knob.top, **{**how, 'Cutoff': knob.end_of('Cutoff')})
        found = 12 * np.log2(corner(pair, loss) / 500)
        knob.within((lift[1] - 2.5, lift[1] + 2.5), found, lift[0])
    return check


# TRLC-LINKS: REQ-SND-888
def follows_keys(loss):
    """The filter goes up by this part of an octave for each octave of the keys."""
    # TRLC-LINKS: REQ-SND-888
    def check(knob):
        for value in (0, 50, 100):
            low, high = (corner([knob.at(value, note=n, Cutoff=c) for c in (1000, knob.end_of('Cutoff'))], loss, n)
                         for n in (48, 72))
            knob.within((value / 100 - 0.12, value / 100 + 0.12), np.log2(high / low) / 2, value)
    return check


# TRLC-LINKS: REQ-SND-888
def closes(value=1000, **others):
    """The tone has clearly moved at a twentieth of the time, is still on its way there, and is done at the end."""
    # TRLC-LINKS: REQ-SND-888
    def check(knob):
        x = knob.at(value, seconds=2.2 * value / 1000, **others)
        span = round(0.04 * FS)
        tone = [brightness(x[a:a + span]) for a in (round(p * value * FS / 1000) for p in (0.005, 0.12, 0.5, 2))]
        way = [(t - tone[3]) / (tone[0] - tone[3]) for t in tone]
        knob.bench.assertGreater(tone[0], tone[3] + 0.2)
        knob.within((0.25, 0.92), way[1], 'at an eighth')
        knob.within((-0.1, 0.22), way[2], 'at the half')
    return check


# ---- times ----
# TRLC-LINKS: REQ-SND-888
def reaches_full(value=600, **others):
    """1 dB is missing against the sound without a swell between half of the time and all of it."""
    # TRLC-LINKS: REQ-SND-888
    def check(knob):
        slow, fast = (envelope(np.atleast_2d(knob.at(v, seconds=1.5, **others))) for v in (value, 1))
        knob.within((0.5 * value, 1.05 * value), int(np.argmax(slow > 0.89 * fast)), value)
    return check


# TRLC-LINKS: REQ-SND-888
def dies_in(value, scale=1000, **others):
    """Silence is 60 dB less: half of the time takes 30 dB. `scale` is milliseconds per unit of the control."""
    # TRLC-LINKS: REQ-SND-888
    def check(knob):
        ms = value * scale
        knob.within((0.4 * ms, 0.6 * ms), lasting(knob.at(value, seconds=ms / 1000 + 0.2, **others)), value)
    return check


# TRLC-LINKS: REQ-SND-888
def released(knob):
    """The same for what sounds after the key, in milliseconds."""
    knob.within((320, 480), lasting(knob.at(800, seconds=0.5, off=1.0)), 800)


# TRLC-LINKS: REQ-SND-888
def holds(**others):
    """The held level against the peak: 5 is half of 10, and 0 is silence."""
    # TRLC-LINKS: REQ-SND-888
    def check(knob):
        full, middle, none = (rms_db(knob.at(v, seconds=1.5, skip=1, Decay=100, **others)) for v in (10, 5, 0))
        knob.within((-7.5, -4.5), middle - full, 5)
        knob.within((-300, -50), none - full, 0)
    return check


# ---- waves and parts ----
# TRLC-LINKS: REQ-SND-888
def saw(n):
    return 1 / n


# TRLC-LINKS: REQ-SND-888
def pulse(width):
    return lambda n: 2 * abs(np.sin(np.pi * n * width)) / n


# TRLC-LINKS: REQ-SND-888
def triangle(n):
    return 1 / n ** 2 if n % 2 else 0


# TRLC-LINKS: REQ-SND-888
def shapes(waves, harmonics=8, **others):
    """Each setting has the harmonics of its wave: waves is {value: amplitude of the nth harmonic}."""
    # TRLC-LINKS: REQ-SND-888
    def check(knob):
        for value, wave in waves.items():
            x = knob.at(value, seconds=2, **others)
            wanted = np.array([db(wave(n)) for n in range(1, harmonics + 1)])
            found = np.array([line(x, n * C4) for n in range(1, harmonics + 1)])
            strong = wanted > wanted.max() - 25
            off = found - wanted - np.median((found - wanted)[strong])
            knob.within((0, knob.slack), np.abs(off[strong]).max(), 'wave %s' % value)
            knob.within((-300, -24), max([*(found[wanted < -60] - found.max()), -300]), 'gaps of wave %s' % value)
    return check


# TRLC-LINKS: REQ-SND-888
def partials(offered, **how):
    """Each setting has the partials that belong to its name, and none of those of the others."""
    how = {'seconds': 0.35, 'skip': 0.02, **how}

    # TRLC-LINKS: REQ-SND-888
    def check(knob):
        everything = {p for row in offered for p in row}
        for value, row in enumerate(offered):
            x = knob.at(value, **how)
            floor = line(x, C4) - 35
            found = {p for p in everything if line(x, p * C4) > floor}
            near = {p for p in everything if any(abs(p / q - 1) < 0.05 for q in row)}
            knob.bench.assertLessEqual(set(row), found, value)
            knob.bench.assertLessEqual(found, near, value)
    return check


# TRLC-LINKS: REQ-SND-888
def both(*checks):
    # TRLC-LINKS: REQ-SND-888
    def check(knob):
        for c in checks:
            c(knob)
    return check


# ---- measures for `grows` ----
# TRLC-LINKS: REQ-SND-888
def over(harmonic, reference=1):
    """The level of one part against another, in dB."""
    return lambda x: line(x, harmonic * C4) - line(x, reference * C4)


# TRLC-LINKS: REQ-SND-888
def overtones(x):
    """All harmonics over the note against the note itself, in dB."""
    others = sum(10 ** (line(x, n * C4) / 10) for n in range(2, 40))
    return float(10 * np.log10(others)) - line(x, C4)


# TRLC-LINKS: REQ-SND-888
def noise(x):
    """What lies between the harmonics, in dB."""
    s, w = np.abs(np.fft.rfft(x * np.blackman(len(x)))), FS / len(x)
    at = np.arange(len(s)) * w
    off = np.abs(at / C4 - np.round(at / C4)) > 0.2
    return float(10 * np.log10(np.sum(s[off & (at > 100)] ** 2) / len(x) ** 2 + 1e-20))


# TRLC-LINKS: REQ-SND-888
def loud(x):
    return loudness(np.atleast_2d(x), 10)


# TRLC-LINKS: REQ-SND-888
def swing_of(harmonic):
    return lambda x: ripple(x, harmonic * C4)


# TRLC-LINKS: REQ-SND-888
def part(harmonic):
    return lambda x: line(x, harmonic * C4)


# TRLC-LINKS: REQ-SND-888
def lasting(x, harmonic=1):
    """Milliseconds until the note, or a harmonic of it, is 30 dB down."""
    return fall_time(np.abs(tone_of(np.pad(x, 4800), harmonic * C4))[4800:-4800:48])


# TRLC-LINKS: REQ-SND-888
def width_of(harmonic):
    """Cents from the lowest to the highest line of a detuned harmonic."""
    # TRLC-LINKS: REQ-SND-888
    def measure(x):
        found = lines(x, harmonic * C4, 1.1)
        return 1200 * float(np.log2(max(found) / min(found)))
    return measure
