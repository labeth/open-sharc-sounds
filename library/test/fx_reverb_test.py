#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
"""What makes each reverb itself: how it begins, how long it lasts in bass and treble, what it adds.

  python3 library/test/fx_reverb_test.py [SOUND ...]"""
import array
import itertools
import math
import os
import random
import statistics
import sys
import tempfile
from pathlib import Path
from unittest import mock

import numpy as np
import sounds
from fx_checks import dbs, ducks, ends, held, near, off_the_sum, swing, taps
from fx_loud_test import change, phrase
from fx_move_test import FLOOR
from fx_rig import main
from fx_signal import (
    FS,
    Spectrum,
    burst,
    envelope,
    impulse,
    ping,
    pitch_track,
    plucked,
    rms,
    silence,
    then,
    tone,
)

WET = {"Mix": 100}
FED = (82.41, 123.47, 164.81, 246.94), (110, 164.81, 220, 277.18), (146.83, 220, 293.66), (98, 146.83, 196)  # chords
DECAY_OFF = 20  # % that the tail may be shorter or longer than Decay shows
SAME_LOUD = (0, 4)  # dB that a room of any colour alone, without the direct sound, may add
MIDS = (250, 1000)
HIGHS = (5000, 8000)
# What must rest for the tail alone to be heard: things that hold it back, open it late or shift it.
PLAIN = {"echo_room": {"Space": 100, "Feedback": 0, "Time": 60}, "cathedral": {"Onset": 0}, "bloom": {"Rise": 50}, "spring": {"Splash": 0}}


# TRLC-LINKS: REQ-SND-833
def tail(rig, seconds, **values):
    """Both sides of the reverb after half a second of noise, from the end of the noise on."""
    y = rig.play(burst(0.5, seconds), **{**WET, **PLAIN.get(rig.sound.path.stem, {}), **values})
    return [c[FS // 2:] for c in y]


# TRLC-LINKS: REQ-SND-833
def click(rig, seconds, **values):
    """Both sides of the reverb of a click, from the click on. Gains have settled before it."""
    y = rig.play(silence(0.2) + impulse(seconds), **{**WET, **values})
    return [c[FS // 5:] for c in y]


# TRLC-LINKS: REQ-SND-833
def lasts(y, band, seconds):
    """Seconds to fall by 60 dB in a band of Hz, from the levels of ten slices (least squares)."""
    start, step = 0.1 * seconds, 0.06 * seconds
    t = [start + step * i for i in range(10)]
    v = [Spectrum(y, a, a + step).band(*band) - 10 * math.log10(step) for a in t]
    mt, mv = sum(t) / 10, sum(v) / 10
    slope = sum((a - mt) * (b - mv) for a, b in zip(t, v, strict=True)) / sum((a - mt) ** 2 for a in t)
    return -60 / min(slope, -1e-6)


# TRLC-LINKS: REQ-SND-833
def decays(rig):
    """The mid frequencies fall by 60 dB in the time that Decay shows, within a fifth, at its lowest,
    default and highest value with everything else as it comes."""
    c = rig.controls["Decay"]
    for want in (c.lo, c.init, c.hi):
        part = min(want, 18)  # of the longest tails the first two thirds of 18 s: the rig plays 14
        got = sum(lasts(y, MIDS, part) for y in tail(rig, 0.72 * part + 0.1, Decay=want)) / 2
        yield 100 * abs(got / want - 1) < DECAY_OFF, f"Decay {want:g} s falls by 60 dB in {got:.2f} s"


# TRLC-LINKS: REQ-SND-833
def damps(rig):
    """Damp 0 lets the highs last at least 0.6 of the mids, 100 less than a third."""
    share, decay = [], min(4, rig.controls["Decay"].hi)
    for damp in (0, 100):
        y = tail(rig, 0.75 * decay, Decay=decay, Damp=damp)[0]
        share.append(lasts(y, HIGHS, decay if damp == 0 else 0.3 * decay) / lasts(y, MIDS, decay))
    yield share[0] > 0.6 and share[1] < 0.35, f"highs last {share[0]:.2f} and {share[1]:.2f} of the mids"


# TRLC-LINKS: REQ-SND-833
def onset(rig, **values):
    """Milliseconds until the reverb of a click reaches a tenth of its peak."""
    y = click(rig, 0.6, **{**PLAIN.get(rig.sound.path.stem, {}), **values})[0]
    limit = 0.1 * max(map(abs, y))
    return next((i for i, v in enumerate(y) if abs(v) >= limit), len(y)) * 1000 / FS


# TRLC-LINKS: REQ-SND-833
def waits(rig):
    """Pre Delay is the gap it shows."""
    gap = onset(rig, **{"Pre Delay": 150}) - onset(rig, **{"Pre Delay": 0})
    yield abs(gap - 150) < 3, f"Pre Delay 150 ms waits {gap:.1f} ms"


# TRLC-LINKS: REQ-SND-833
def grows(rig):
    """Size is a scale: three times as much of it, and a click takes three times as long to come back first."""
    alone = {label: 0 for label in ("Pre Delay", "Early") if label in rig.controls}
    first = []
    for size in (50, 150):
        y = click(rig, 0.5, Size=size, **alone)[0]
        floor = 0.01 * max(map(abs, y))
        first.append(next((i for i, v in enumerate(y) if abs(v) > floor), len(y)) * 1000 / FS)
    yield abs(first[1] / first[0] - 3) < 0.15, f"Size 50 and 150: the first echo after {first[0]:.1f} and {first[1]:.1f} ms"


# TRLC-LINKS: REQ-SND-833
def echo_density(y, at, width=0.03):
    """1 where the samples are spread as in noise, near 0 for a few single echoes (J. Abel, P. Huang,
    "A simple, robust measure of reverberation echo density", AES 121, 2006)."""
    part = y[round(at * FS):round((at + width) * FS)]
    sigma = math.sqrt(sum(v * v for v in part) / len(part))
    return sum(1 for v in part if abs(v) > sigma) / len(part) / 0.3173


# TRLC-LINKS: REQ-SND-833
def dense(at, span=(0.75, 9.9), **values):
    """A check that the density of a click's echoes `at` s after it lies in the span, on both sides."""
    least, most = span

    def check(rig):
        for side, y in zip(("left", "right"), click(rig, 0.6, **values), strict=True):
            got = echo_density(y, at)
            yield least <= got <= most, \
                f"{side} echo density {got:.2f} after {at * 1000:.0f} ms with {values}, wanted {least} to {most}"
    return check


# TRLC-LINKS: REQ-SND-833
def wide(rig):
    """The tails of the two sides are unlike, as in a real space."""
    a, b = tail(rig, 0.5)
    like = sum(x * y for x, y in zip(a, b, strict=True)) / math.sqrt(sum(v * v for v in a) * sum(v * v for v in b))
    yield abs(like) < 0.45, f"sides alike by {like:.2f}"


# TRLC-LINKS: REQ-SND-833
def cuts(rig):
    """Low Cut and High Cut take away what they say."""
    for label, f in (("Low Cut", 100), ("High Cut", 7000)):
        if label in rig.controls:
            c = rig.controls[label]
            level = [Spectrum(tail(rig, 0.4, **{label: v})[0]).band(0.9 * f, 1.1 * f) for v in (c.lo, c.hi)]
            fall = level[0] - level[1] if label == "Low Cut" else level[1] - level[0]
            yield fall > 15, f"{label} takes {fall:.0f} dB off {f} Hz"


# TRLC-LINKS: REQ-SND-833
def two_springs(rig):
    """The springs differ in length, so the first echo is not the same on both sides."""
    a, b = (side[:FS // 10] for side in click(rig, 1))
    like = sum(x * y for x, y in zip(a, b, strict=True)) / math.sqrt(sum(v * v for v in a) * sum(v * v for v in b))
    yield like < 0.7, f"sides alike by {like:.2f}"


# TRLC-LINKS: REQ-SND-833
def drifts(knob):
    """A check that a tone in the tail wavers with `knob`, and stands still without."""
    def check(rig):
        still, moved = (swing(pitch_track(rig.play(tone([1000], 7), **WET, **{knob: v})[0], 1000)[800:]) for v in (0, 100))
        yield still < 0.7 and 2 * still + 0.7 < moved < 25, f"{knob} 100 bends the tail by {moved:.1f} cents, 0 by {still:.1f}"
    return check


# TRLC-LINKS: REQ-SND-833
def walls(places):
    """A check that the first reflections stand at the image sources of the room, `places` in ms at Size 100,
    and that Early sets their level."""
    def check(rig):
        base = {"Size": 100, "Pre Delay": 0, "High Cut": 16, "Low Cut": 20}
        for y, wanted in zip(click(rig, 0.3, Early=100, **base), places, strict=True):
            first = wanted[0]
            loud = [max(map(abs, y[round((ms - 0.15) * 48):round((ms + 0.35) * 48)])) for ms in wanted]
            quiet = max(map(abs, y[:round((first - 0.3) * 48)]), default=0)
            yield min(loud) > 0.05 and quiet < 0.1 * loud[0], f"reflections at {wanted} ms of {[round(v, 2) for v in loud]}"
        full, none = (rms(click(rig, 0.3, Early=e, **base)[0], 0, 0.02) for e in (100, 0))
        yield full > none + 6, f"Early raises the first 20 ms by {full - none:.0f} dB"
    return check


# TRLC-LINKS: REQ-SND-833
def tapped(late, taps_, **values):
    """A check that a click leaves the network at the taps of each side: `taps_` are the ways in samples, counted
    from `late`, below 0 for a tap that turns the click over."""
    def check(rig):
        for name, y, ways in zip(("left", "right"), click(rig, 0.5, **values), taps_, strict=True):
            floor = 3 * 10 ** (rms(y, 0.05, 0.25) / 20)
            for way in ways:
                near_by = y[late + abs(way) - 1:late + abs(way) + 3]
                got = max(v if way > 0 else -v for v in near_by)
                yield got > floor, f"the {name} tap at {way} samples plays at {got:.3f}, wanted over {floor:.3f}"
    return check


# TRLC-LINKS: REQ-SND-833
def brief(rig):
    """Reflections only: 60 dB down a quarter of a second after the sound, at the largest size."""
    y = tail(rig, 0.5, Size=150)[0]
    yield rms(y, 0.25, 0.4) < rms(y, 0, 0.05) - 50, f"{rms(y, 0.25, 0.4) - rms(y, 0, 0.05):.0f} dB after 250 ms"
    thin, thick = (echo_density(click(rig, 0.3, Size=100, Density=d)[0], 0.01) for d in (0, 100))
    yield thick > 1.5 * thin, f"Density packs the reflections from {thin:.2f} to {thick:.2f}"
    dull, bright = (Spectrum(tail(rig, 0.2, Bright=b)[0]).band(*HIGHS) for b in (0, 100))
    yield bright > dull + 9, f"Bright adds {bright - dull:.0f} dB of treble"


# TRLC-LINKS: REQ-SND-833
def opens(rig):
    """The tail stays low when the note starts and is up after Rise."""
    x = silence(0.5) + tone([220, 440, 660], 3)
    slow, quick = (envelope(rig.play(x, Rise=r, **WET)[0], 0.05) for r in (2000, 50))
    lead = [sum(e[k] for k in range(14, 20)) / 6 for e in (slow, quick)]
    end = [max(e[45:70]) for e in (slow, quick)]
    yield lead[1] - lead[0] > 10, f"at first {lead[1] - lead[0]:.0f} dB lower with a Rise of 2 s"
    yield abs(end[1] - end[0]) < 4, f"later {end[1] - end[0]:.1f} dB"


# TRLC-LINKS: REQ-SND-833
def slow_onset(rig):
    """A click swells to its loudest over a tenth of a second; Onset sets how slowly."""
    late = []
    for value in (0, 100):
        e = envelope(click(rig, 1.2, Onset=value, Size=100, **{"Pre Delay": 0})[0], 0.02)
        late.append(20 * max(range(len(e)), key=lambda i, e=e: e[i]))
    yield late[1] >= 100 and late[1] > late[0], f"loudest {late[0]} ms after a click at Onset 0, {late[1]} at 100"


# TRLC-LINKS: REQ-SND-833
def forms(rig):
    """Bloom 100 takes longer to reach its full level than Bloom 0."""
    late = []
    for bloom in (0, 100):
        e = envelope(click(rig, 2, Bloom=bloom)[0], 0.05)
        late.append(50 * next(i for i, v in enumerate(e) if v > max(e) - 3))
    yield late[1] >= late[0] + 100, f"a click is up after {late[0]} ms at Bloom 0, {late[1]} at 100"


# TRLC-LINKS: REQ-SND-833
def gates(rig):
    """The tail stands while the gate is open and is gone soon after Open Time; soft notes stay out."""
    base = {**WET, "Pre Delay": 0, "Threshold": -36, "Release": 10}
    for ms in (200, 600):
        e = envelope(rig.play(burst(0.03, 1.5), **{**base, "Open Time": ms})[0], 0.02)
        end = (ms + 30 + 60) / 1000  # the noise, and the envelope of the detector
        standing = e[3:round((end - 0.09) / 0.02)]
        after = max(e[round((end + 0.12) / 0.02):])
        yield max(standing) - min(standing) < 9, f"open {ms} ms: level falls by {max(standing) - min(standing):.0f} dB"
        yield after < max(standing) - 60, f"after {end + 0.12:.2f} s {after - max(standing):.0f} dB"
    soft = rig.play(burst(0.5, 0.5, 0.005), **base)[0]
    yield max(map(abs, soft)) < 1e-4, "noise below the threshold stays out"


# TRLC-LINKS: REQ-SND-833
def opens_at(rig):
    """The gate opens at the peak level that Threshold shows, for a note in the middle and for one on a side."""
    for shown, over in itertools.product((-40, -20), (-2, 2)):
        x = tone([500], 1, 10 ** ((shown + over) / 20))
        for place, sides in (("in the middle", [x, x]), ("on the left", [x, silence(1)]), ("on the right", [silence(1), x])):
            got = max(rms(y, 0.3) for y in rig.play(sides, Threshold=shown, **WET)) - shown
            yield (got > -40) == (over > 0), f"Threshold {shown}, a note at {shown + over} dB {place}: the room is at {got:.0f} dB against it"


# TRLC-LINKS: REQ-SND-833
def reversed_(rig):
    """The wash of a click grows until Time and then stops; Repeat brings it again."""
    y = click(rig, 1.6, Time=700, Shape=60)[0]
    thirds = [rms(y, a, a + 0.2) for a in (0.05, 0.25, 0.5)]
    yield thirds[0] + 4 < thirds[1] and thirds[1] + 3 < thirds[2], f"it grows: {[round(v) for v in thirds]} dBFS"
    yield rms(y, 0.95, 1.1) < thirds[2] - 25, f"after its end {rms(y, 0.95, 1.1) - thirds[2]:.0f} dB"
    flat, steep = ([rms(click(rig, 1, Time=700, Shape=s)[0], a, a + 0.3) for a in (0.05, 0.4)] for s in (0, 100))
    yield (steep[1] - steep[0]) > (flat[1] - flat[0]) + 12, "Shape makes it steeper"
    again = click(rig, 1.6, Time=700, Repeat=80)[0]
    yield rms(again, 1.1, 1.4) > rms(y, 1.1, 1.4) + 30, "Repeat starts it again"


# TRLC-LINKS: REQ-SND-833
def arrival(rig, f, **values):
    """Milliseconds until the first echo of a ping at f Hz is at its loudest."""
    y = rig.play(then(ping(f, 0.012, 0.05), 0.4), **{**WET, "Wobble": 0, "Splash": 0, "Dwell": 0, **values})[0]
    e = envelope(y, 0.001)
    first = next(i for i, v in enumerate(e) if v > max(e) - 6)
    return max(range(first, min(first + 15, len(e))), key=lambda i: e[i])


# TRLC-LINKS: REQ-SND-833
def chirps(rig):
    """An echo is a chirp: 3 kHz comes at least 15 ms later than 500 Hz (a spring's own figure is 20 to 50),
    Drip lengthens it, and nothing passes far above Tone."""
    late = {d: arrival(rig, 3000, Drip=d, Tone=4) - arrival(rig, 500, Drip=d, Tone=4) for d in (0, 60, 100)}
    yield late[60] >= 15, f"3 kHz comes {late[60]} ms after 500 Hz"
    yield late[100] > late[0] + 5, f"Drip sets the chirp from {late[0]} to {late[100]} ms"
    middle = arrival(rig, 1500, Tone=4) - arrival(rig, 500, Tone=4)
    yield 0 <= middle < late[60], f"1.5 kHz comes {middle} ms after 500 Hz"
    level = [Spectrum(tail(rig, 0.3, Tone=2, Splash=0)[0]).band(a, 1.2 * a) for a in (1000, 4500)]
    yield level[1] < level[0] - 25, f"above Tone {level[1] - level[0]:.0f} dB"
    loose, tight = (arrival(rig, 500, Tension=t) for t in (0, 100))
    yield loose > tight + 15, f"Tension brings the echo from {loose} to {tight} ms"
    dry, wet = (Spectrum(rig.play(then(burst(0.02, 0, 0.6), 0.5), **WET, Splash=s)[0], 0.02, 0.2).band(4500, 7000) for s in (0, 100))
    yield wet > dry + 6, f"Splash adds {wet - dry:.0f} dB above 4.5 kHz"
    clean, driven = (Spectrum(rig.play(tone([400], 2, 0.2), **WET, Dwell=d)[0], 1) for d in (0, 100))
    more = driven.line(800) - driven.line(400) - clean.line(800) + clean.line(400)
    yield more > 10, f"Dwell raises the second harmonic by {more:.0f} dB"


# TRLC-LINKS: REQ-SND-833, REQ-SND-836
def shimmers(rig):
    """The left lines add Interval A, the right ones Interval B, by exact ratios; Shimmer 0 adds none."""
    x = tone([400], 4)
    for a, b in ((12, 7), (-12, 5), (19, 24)):
        y = rig.play(x, Shimmer=60, Mod=0, **WET, **{"Interval A": a, "Interval B": b, "High Cut": 16})
        for side, st in zip(y, (a, b), strict=True):
            f = 400 * 2 ** (st / 12)
            s = Spectrum(side, 2)
            got = s.top(0.93 * f, 1.07 * f)
            yield near(got, f, 18) and s.band(0.97 * f, 1.03 * f) > s.line(400) - 30, f"{st:+d} st gives {got:.0f} Hz, wanted {f:.0f}"
    none = Spectrum(rig.play(x, Shimmer=0, Mod=0, **WET)[0], 2)
    yield none.line(800) < none.line(400) - 50, "Shimmer 0 adds no octave"


# TRLC-LINKS: REQ-SND-833
def sings(rig):
    """Vowel goes from oo (870 Hz) over ah (1150 Hz) to ee (2250 Hz); Sing 0 leaves the tail plain."""
    def shape(**values):
        left, right = tail(rig, 1.0, Move=0, **{"Pre Delay": 0}, **values)
        s = Spectrum([a + b for a, b in zip(left, right, strict=True)])
        return [s.band(f / 1.12, f * 1.12) - 10 * math.log10(f) for f in (310, 730, 1150, 2250)]
    oo, ah, ee, plain = shape(Vowel=0, Sing=100), shape(Vowel=50, Sing=100), shape(Vowel=100, Sing=100), shape(Vowel=50, Sing=0)
    yield oo[0] > oo[2] + 6 and oo[0] > oo[3] + 10, f"oo: {[round(v) for v in oo]}"
    yield min(ah[1], ah[2]) > ah[0] + 6 and min(ah[1], ah[2]) > ah[3] + 4, f"ah: {[round(v) for v in ah]}"
    yield min(ee[0], ee[3]) > max(ee[1], ee[2]) + 6, f"ee: {[round(v) for v in ee]}"
    yield max(plain) - min(plain) < 6, f"plain: {[round(v) for v in plain]}"
    for rate in (0.25, 0.5):
        y = rig.play(burst(3 + 1 / rate, 0), Vowel=50, Move=100, Rate=rate, Sing=100, **WET)[0]
        first, half, whole = (Spectrum(y, 2.4 + k / rate, 2.6 + k / rate).band(1900, 2600) for k in (0, 0.5, 1))
        yield abs(first - half) > 6 and abs(first - whole) < 3, \
            f"Rate {rate}: the vowel is {half - first:+.0f} dB away after half a cycle, {whole - first:+.0f} after a whole one"


# TRLC-LINKS: REQ-SND-833
def forgets(rig):
    """A gate that opens again plays the new note only: nothing is left inside of the chord before the pause."""
    chord, click_ = [v * 4 for v in burst(0.3, 0)], burst(0.004, 0.7, 0.05)
    base = {**WET, "Pre Delay": 0, "Threshold": -40, "Open Time": 200}
    after, alone_ = (rig.play(before + silence(0.9) + click_, **base)[0][round(1.2 * FS):] for before in (chord, silence(0.3)))
    left = rms([p - q for p, q in zip(after, alone_, strict=True)], 0, 0.2) - rms(alone_, 0, 0.2)
    yield left < -30, f"the chord before comes back at {left:.0f} dB under a soft click"


# TRLC-LINKS: REQ-SND-834
def freezes(rig):
    """The tail stays while frozen; Pad Level and Pad Tone shape it, Feed lets new notes in."""
    yield from held(rig, "Freeze")
    move = [(FS, {"Freeze": 1})]
    x = burst(1.2, 1.8)
    loud, soft, dark = (Spectrum(rig.play(x, move, **WET, **v)[0], 2.2) for v in ({}, {"Pad Level": -12}, {"Pad Tone": 0.5}))
    yield abs(loud.band(300, 3000) - soft.band(300, 3000) - 12) < 1, "Pad Level sets its level"
    yield dark.band(3000, 5000) < loud.band(3000, 5000) - 9, "Pad Tone takes its treble"
    x = then(tone([300], 1.2), 2) + then(tone([1000], 0.5), 1.5)
    out, in_ = (Spectrum(rig.play(x, move, Feed=v, **WET)[0], 2.8).line(1000) for v in (0, 100))
    yield in_ > out + 20, f"Feed 100 lets a new note in by {in_ - out:.0f} dB"


# TRLC-LINKS: REQ-SND-945
def fills_up(rig):
    """A frozen sound that is fed gets louder up to a level and stays there, however loud one plays on; a pause in the
    playing leaves it, a new note is still taken in, and nothing jumps."""
    loud = [v for k in range(40) for v in plucked(FED[k % len(FED)], 1.0)[:FS]]
    x = loud + silence(4) + tone([1000], 2, 0.1) + silence(2)
    for gain in (1, 6):
        y = rig.play([gain * v for v in x], [(2 * FS, {"Freeze": 1})], Feed=100, **WET)[0]
        halves = [rms(y, *span) for span in ((2, 6), (20, 30), (30, 40), (40.5, 42), (42.5, 44))]
        yield halves[1] - halves[0] < 7, f"played at {gain}, it gets {halves[1] - halves[0]:.1f} dB louder"
        yield abs(halves[2] - halves[1]) < 0.25, f"and then moves by {halves[2] - halves[1]:+.1f} dB in ten seconds"
        yield abs(halves[4] - halves[3]) < 1, f"in a pause by {halves[4] - halves[3]:+.1f} dB"
        before, after = (Spectrum(y, *span).line(1000) for span in ((42, 44), (46.2, 48)))
        yield after > before + 10, f"a new note still comes in, by {after - before:.0f} dB"
        steps = envelope(y[2 * FS:44 * FS], 0.1)
        yield max(abs(b - a) for a, b in zip(steps, steps[1:], strict=False)) < 6, "and it never jumps"


# TRLC-LINKS: REQ-SND-833
def coarse(rig):
    """The tail of a note fades to 60 dB down without a sudden end at any resolution, images stay at the
    low rate, and few bits hiss."""
    for bits in (5, 9, 14):
        y = rig.play(tone([196, 247, 294], 0.5) + silence(1.9), **WET, Bits=bits, Decay=1.8)[0]
        e = envelope(y, 0.1)
        yield min(e[8:20]) > e[5] - 75 and e[14] < e[5] - 18, f"Bits {bits}: {e[14] - e[5]:.0f} dB after 0.9 s, {min(e[8:20]) - e[5]:.0f} after 1.5"
    low, high = (Spectrum(rig.play(tone([1000], 2), **WET, Warp=0, Rate=r, **{"High Cut": 16})[0], 1) for r in (6, 32))
    image = low.line(5000) - low.line(1000)
    yield image > -35 and high.line(5000) < high.line(1000) - 45, f"at 6 kHz the image of 1 kHz stands at {image:.0f} dB"
    bend = swing(pitch_track(rig.play(tone([1000], 5), Warp=100, **WET)[0], 1000)[300:])
    yield bend > 2, f"Warp bends by {bend:.0f} cents"


# TRLC-LINKS: REQ-SND-833
def rattles(rig):
    """Flutter repeats a click every 18.5 ms on the left at Size 100, the way between two walls 3.2 m apart and
    back, and every 19.6 ms on the right, where they stand a little further apart."""
    off, on = (click(rig, 0.5, Flutter=value, Size=100, **{"Pre Delay": 0}) for value in (0, 100))
    part = range(round(0.06 * FS), round(0.2 * FS))
    for side, own, other in ((0, 887, 941), (1, 941, 887)):
        def again(y, lag, side=side):
            z = y[side]
            return max(sum(z[i] * z[i + n] for i in part) for n in range(lag - 7, lag + 9)) / sum(z[i] ** 2 for i in part)
        without, with_, wrong = again(off, own), again(on, own), again(on, other)
        yield with_ > 0.25 and with_ > max(without, wrong) + 0.1, \
            f"side {side}: a click repeats itself by {without:.2f} without, {with_:.2f} with Flutter, and {wrong:.2f} at the other side's time"


# TRLC-LINKS: REQ-SND-833
def evenly(most):
    """A check that no note of three octaves hangs on `most` dB louder than those beside it: a tail with too few
    resonances rings on some."""
    # TRLC-LINKS: REQ-SND-833
    def check(rig):
        left = []
        for k in range(37):
            x = then(ping(82.41 * 2 ** (k / 12), 0.25, 0.1), 1.2)
            y = rig.play(x, **WET)[0]
            left.append(rms(y, 0.75, 1.15) - rms(y, 0.1, 0.35))
        over = [v - statistics.median(left[max(0, k - 4):k + 5]) for k, v in enumerate(left)]
        worst = max(range(37), key=over.__getitem__)
        yield over[worst] < most, f"note {worst} from low E hangs on {over[worst]:.1f} dB louder than its neighbours, {most} at most"
    return check


# TRLC-LINKS: REQ-SND-833
def no_buzz(rig):
    """The joints of the partitions stay silent: a bright room adds nothing above 7 kHz to a low chord."""
    with tempfile.NamedTemporaryFile() as room, mock.patch.dict(os.environ, RESPONSE=room.name):
        Path(room.name).write_bytes(coloured(1000, 16000))
        y = rig.play(tone([82.41, 123.47, 164.81], 4), Response=5, Mix=100, **{"High Cut": 18})[0]
    s = Spectrum(y, 2)
    got = s.band(7000, 12000) - s.band(60, 500)
    yield got < -70, f"above 7 kHz a low chord leaves {got:.0f} dB"


# TRLC-LINKS: REQ-SND-832, REQ-SND-833
def both(rig):
    """Space goes from repeats alone to a room alone; the room follows the repeats; Feedback repeats."""
    x = then(ping(600, 0.02), 1.4)
    base = {**WET, "Time": 300, "Decay": 1}
    y = {s: rig.play(x, Space=s, Feedback=50, **base)[0] for s in (0, 50, 100)}
    echo, gap = zip(*((taps(y[s], (0.3,), 0.03)[0], taps(y[s], (0.45,), 0.1)[0]) for s in (0, 50, 100)), strict=True)
    yield echo[0] > gap[0] + 40, f"Space 0: between repeats {gap[0] - echo[0]:.0f} dB"
    yield gap[1] > gap[0] + 20 and echo[1] > gap[1] + 6, "Space 50: repeats and a room between them"
    yield echo[2] < gap[2] + 12, "Space 100: no repeat stands out"
    a, b = taps(y[0], (0.3, 0.6), 0.03)
    yield abs(a - b - 6) < 2, f"Feedback 50: repeats fall by {a - b:.1f} dB"
    beat = click(rig, 1, Space=0, Feedback=0, Sync=9, tempo=150)[0]
    late = max(range(FS), key=lambda i: abs(beat[i])) / 48
    yield abs(late - 400) < 8, f"a quarter note at 150 bpm repeats after {late:.0f} ms"


USUAL = [decays, wide, cuts, ends]
READ, SMOOTH = 2.4, 1  # s: when a room of 3 s is read as a whole, and how long a new end may take then to become smooth
TAPERED = -40  # dB: what a shortened room may differ from one that is faded tap by tap
RESPONSES = ((10, 1920), (11, 48000), (12, 144000), (13, 192000))  # of cmodule.h: 40 ms, 1 s, 3 s, 4 s


# TRLC-LINKS: REQ-SND-833
def dulls(rig):
    """Damp makes the highs die sooner under an open gate, where the tail stands and has no decay to measure."""
    bright, dark = (Spectrum(tail(rig, 0.8, Damp=d, **{"Open Time": 800})[0], 0.3, 0.6) for d in (0, 100))
    # The rule of `damps`, highs that last a third of the mids, over 0.45 s of a tail that falls by 60 dB in 9 s:
    # 60 * 0.45 * (3 / 9 - 1 / 9) = 6 dB.
    lost = (bright.band(*HIGHS) - bright.band(*MIDS)) - (dark.band(*HIGHS) - dark.band(*MIDS))
    yield lost > 6, f"Damp 100 takes {lost:.0f} dB off the highs"


# TRLC-LINKS: REQ-SND-833
def recording(number, length):
    """The room is the chosen response, tap for tap: a low tone burst comes back at every pulse of the known
    response (cmodule.h) of `length` taps with its height, in the directly computed part and in both transformed
    ones, up to its end. What is longer than 3 s fades out from 2.25 s on, where no pulse lies."""
    known = ((0, 1.0), (700, 0.8), (3000, -0.7), (7000, 0.6), (10001, 0.45), (15001, -0.5), (40000, 0.5), (90000, 0.4))
    pulses = [p for p in (*known, (length - 600, 0.4)) if p[0] < min(length, 3 * FS)]
    return lambda rig: played(rig, pulses, Response=number)


# TRLC-LINKS: REQ-SND-833
def shortened(rig):
    """Length cuts the response and fades its last quarter: at 0.9 s, 43200 taps, tap 40000 has 0.3 of its height."""
    yield from played(rig, ((0, 1.0), (700, 0.8), (3000, -0.7), (7000, 0.6), (10001, 0.45), (15001, -0.5), (40000, 0.148)), Response=12, Length=0.9)


# TRLC-LINKS: REQ-SND-833, REQ-SND-852
def fading(turn, length, start):
    """A shortened room is the one whose taps were faded one by one before it was chosen, but for its loudness: Length goes
    from `start` to `length` after `turn` seconds, and the room is judged SMOOTH later."""
    dice = np.random.default_rng(3)
    room = dice.uniform(-1, 1, 3 * FS) * np.exp(-2.0 * np.arange(3 * FS) / FS)
    left = np.clip(4 - 4 * np.arange(3 * FS) / (length * FS), 0, 1)
    x = silence(turn + SMOOTH) + ping(700, 0.01) + silence(3.2)

    # TRLC-LINKS: REQ-SND-833, REQ-SND-852
    def check(rig):
        with tempfile.NamedTemporaryFile() as chosen, mock.patch.dict(os.environ, RESPONSE=chosen.name):
            # TRLC-LINKS: REQ-SND-833, REQ-SND-852
            def heard(taps, begin, end):
                Path(chosen.name).write_bytes(np.asarray(taps, np.float32).tobytes())
                moves = [(round(turn * FS), {"Length": end})]
                return np.array(rig.play(x, moves, Mix=100, Spread=0, Response=5, Length=begin)[0][round((turn + SMOOTH + 0.01) * FS):])
            goal, got = heard(room * left, 3, 3), heard(room, start, length)
        beside = got - goal * (got @ goal / (goal @ goal))
        off = 10 * math.log10(beside @ beside / (got @ got))
        yield off < TAPERED, f"Length from {start} to {length} after {turn} s is {off:.0f} dB beside a room faded tap by tap"
    return check


# what is set before the room is chosen, turned down, turned up, and turned while the room is still being read
TAPERS = [fading(READ, length, start) for length in (2.9, 0.9, 0.5, 0.3) for start in (length, 3, 0.2)] + [fading(0.6, 0.5, 3), fading(0.6, 0.5, 0.2)]


# TRLC-LINKS: REQ-SND-833
def played(rig, pulses, **values):
    """Whether the chosen response sounds as [(tap, height)] and as nothing else."""
    n = 480
    note = [v * (0.5 - 0.5 * math.cos(2 * math.pi * i / n)) for i, v in enumerate(tone([1000], n / FS, 0.2))]
    start = 2 * FS  # all of the response is read by then, and its loudness known
    y = rig.play(silence(2) + note + silence(4.2), Mix=100, Spread=0, **{"Low Cut": 20, "High Cut": 18}, **values)[0]
    fit = [sum(a * b for a, b in zip(note, y[start + at:start + at + n], strict=True)) for at, _ in pulses]
    whole = fit[0]
    for (at, height), got in zip(pulses, fit, strict=True):
        yield abs(got / whole - height) < 0.03, f"{values}: tap {at} plays at {got / whole:+.2f}, wanted {height:+.1f}"
    left = list(y)
    for (at, _), got in zip(pulses, fit, strict=True):
        g = got / sum(v * v for v in note)
        for i, v in enumerate(note):
            left[start + at + i] -= g * v
    rest = rms(left, 2) - rms(y, 2)
    yield rest < -30, f"{values}: nothing else plays ({rest:.0f} dB)"


# TRLC-LINKS: REQ-SND-833, REQ-SND-852
def settles(rig):
    """After many turns of Length, one upon the other and while the room is still being read, it is the one of the last."""
    x = silence(READ + SMOOTH) + ping(700, 0.01) + silence(2)
    turns = [(480 * k, {"Length": 0.3 + 0.1 * (k * 7 % 23)}) for k in range(50, 100)] + [(FS, {"Length": 0.7})]
    many, one = (np.array(rig.play(x, moves, Mix=100, Length=0.7)[0][round((READ + SMOOTH) * FS):]) for moves in (turns, ()))
    off = 10 * math.log10(((many - one) ** 2).sum() / (one ** 2).sum())
    yield off < TAPERED, f"after 51 turns of Length the room is {off:.0f} dB beside that of the last one"


# TRLC-LINKS: REQ-SND-833
def seamless(rig):
    """A dense response is the sum of its taps also where one part of the convolution hands over to the next: a
    low note, as the later taps are played without the highest octave. 60 dB beside it are heard by nobody."""
    k, heights = 1, []
    for _ in range(1046):  # response 14 of cmodule.h
        k = (k * 69069 + 1) % 2 ** 32
        heights.append((k >> 16) / 32768 - 1)
    x = silence(0.1) + ping(2000, 0.004) + silence(0.1)
    got, one = (rig.play(x, Mix=100, Spread=0, Response=number)[0] for number in (14, 4))
    rest = off_the_sum(got, one, list(enumerate(heights)))
    yield rest < -60, f"a dense response is played with an error of {rest:.0f} dB"


# TRLC-LINKS: REQ-SND-833
def keeps_highs(rig):
    """Of the early room nothing is lost at 9 kHz; what comes after half and one second is dull, and says so."""
    y = rig.play(silence(2) + tone([9000], 0.01, 0.2) + silence(2.5), Response=12, Mix=100, Spread=0, **{"High Cut": 18})[0]
    early, late = (max(envelope(y[2 * FS + at - 480:2 * FS + at + 1440], 0.005)) for at in (7000, 90000))
    yield early > max(envelope(y[2 * FS:2 * FS + 960], 0.005)) - 7, f"after 0.15 s 9 kHz comes back at {early:.0f} dBFS"
    yield late < early - 30, f"after 1.9 s it does not ({late:.0f})"


# TRLC-LINKS: REQ-SND-833
def built_in(rig):
    """Without a response a hall of two seconds plays: dense, darker as it dies, and shorter with Length."""
    long, short = (tail(rig, 3.5, Length=v)[0] for v in (3, 0.6))
    for band, least, most in ((MIDS, 1.5, 2.3), (HIGHS, 0.5, 1.1)):
        got = lasts(long, band, 1.0)
        yield least < got < most, f"{band[0]} to {band[1]} Hz fall by 60 dB in {got:.2f} s"
    levels = [rms(y, 0.7, 0.9) for y in (long, short)]
    yield levels[0] > -60 and levels[1] < -100, f"0.8 s after the sound {levels[0]:.0f} dBFS, with Length 0.6 {levels[1]:.0f}"
    yield rms(long, 3.0) < -100, "the hall ends"


# TRLC-LINKS: REQ-SND-833
def ready(rig):
    """The room sounds with the first note after a preset is chosen: its response is read before the sound goes
    live, however long it is. A tone comes back within 60 ms, after the first wall and the fade-in."""
    for number in (0, 10, 12):
        e = envelope(rig.play(tone([1000], 1, 0.1), Mix=100, Response=number)[0], 0.01)
        begins = 10 * next((i for i, v in enumerate(e) if v > -60), 100)
        yield begins <= 60, f"Response {number}: the room is heard after {begins} ms"


# TRLC-LINKS: REQ-SND-833
def in_time(rig):
    """Nothing is missing from the first notes of a long room, although it is read while it plays: every echo is
    there for a note at once and for one in each of the next hops, as for a note much later. Until all is read the
    loudness is a guess, so all echoes of a note may be off by the same."""
    for number, places in ((12, (700, 3000, 7000, 10001, 15001, 40000, 90000, 143400)), (13, (3000, 10001))):
        for t in (0, 0.043, 0.085, 0.128, 0.171, 0.3):
            first, later = (rig.play(silence(at) + ping(1000, 0.005) + silence(3.2), Mix=100, Spread=0, Response=number)[0][round(at * FS):]
                            for at in (t, 3.0 + t))
            off = [max(envelope(first[p:p + 960], 0.005)) - max(envelope(later[p:p + 960], 0.005)) for p in places]
            yield max(off) - min(off) < 3 and max(map(abs, off)) < 4, f"Response {number}, a note after {t} s: echoes off by {dbs(off)} dB"


# TRLC-LINKS: REQ-SND-833
def alone(rig):
    """A DSP that others fill calls idle() in one block of 16: that must not change a sample, from the start on and
    after another choice."""
    x = silence(0.05) + ping(1000, 0.005) + burst(0.5, 3.5, 0.1)
    for number in (0, 12):
        soon = rig.play(x, [(FS, {"Length": 1})], Mix=100, Response=number)
        with mock.patch.dict(os.environ, {"IDLE_EVERY": "16"}):
            rare = rig.play(x, [(FS, {"Length": 1})], Mix=100, Response=number)
        yield all(a == b for a, b in zip(soon, rare, strict=True)), f"Response {number} is the same with rare calls of idle()"


# TRLC-LINKS: REQ-SND-833
def coloured(low, high):
    """The floats of a room of 120 ms whose noise lies between two corners in Hz."""
    noise, a, b, out = random.Random(3), 0.0, 0.0, array.array("f")
    down, up = (1 - math.exp(-2 * math.pi * f / FS) for f in (high, low))
    for i in range(5760):
        a += down * (noise.uniform(-1, 1) - a)
        b += up * (a - b)
        out.append((a - b) * math.exp(-4 * i / 5760))
    return out.tobytes()


# TRLC-LINKS: REQ-SND-833
def as_loud(rig):
    """Any response, dark or bright, single or dense, and any length of it, makes a guitar as loud, as heard."""
    x, got = phrase(), {}
    for r, length in ((0, 3), (10, 3), (11, 3), (12, 3), (14, 3), (15, 3), (0, 0.3), (12, 0.3)):
        got[f"{r}, {length} s"] = change(rig, x, {"Mix": 100, "Response": r, "Length": length})[0]
    with tempfile.NamedTemporaryFile() as room, mock.patch.dict(os.environ, RESPONSE=room.name):
        for low, high in ((20, 300), (20, 1500), (20, 16000), (200, 4000), (1000, 16000)):
            Path(room.name).write_bytes(coloured(low, high))
            got[f"{low} to {high} Hz"] = change(rig, x, {"Mix": 100, "Response": 5})[0]
    yield SAME_LOUD[0] < min(got.values()) and max(got.values()) < SAME_LOUD[1], "a room adds " + ", ".join(f"{v:+.1f} dB ({k})" for k, v in got.items())
    x = burst(2, 0, 0.1)
    first = rig.play(x, Mix=100, Response=15, **{"High Cut": 18})[0]
    late = rms(first, 0.42, 0.52) - rms(first, 1)
    yield abs(late) < 1.5, f"a single late echo begins {late:+.1f} dB from its later level"
    x, alone_ = burst(5, 0, 0.1), {"Mix": 100, "Response": 15}
    turned, always = rig.play(x, [(3 * FS, {"Length": 2.9})], **alone_)[0], rig.play(x, Length=2.9, **alone_)[0]
    louder = rms(turned, 4) - rms(always, 4)
    yield abs(louder) < 0.5, f"with Length turned to 2.9 s a room with a late echo is {louder:+.1f} dB from its level at 2.9 s"


# TRLC-LINKS: REQ-SND-833
def swaps(rig):
    """Another response fades the room out and in; the dry sound plays on."""
    x = tone([500], 6, 0.1)
    y = rig.play(x, [(3 * FS, {"Response": 12})], Mix=50)[0]
    e = envelope(y, 0.01)
    yield min(e[250:]) > -30, f"never silent ({min(e[250:]):.0f} dBFS)"
    steps = max(abs(a - b) for a, b in zip(y[2 * FS:], y[2 * FS + 1:], strict=False))
    yield steps < 0.03, f"largest step {steps:.3f}"


# TRLC-LINKS: REQ-SND-833
def swaps_wholly(rig):
    """A response chosen in mid-play is heard as if it had been there from the start: after 2 s as loud within
    0.5 dB, for its loudness glides, and after 5 s the same; what still differs is 40 dB below it, a hundredth."""
    x = silence(3) + impulse(3) + impulse(1.5)
    late, early = rig.play(x, [(FS, {"Response": 12})], Mix=100)[0], rig.play(x, Mix=100, Response=12)[0]
    louder = rms(late, 3, 5) - rms(early, 3, 5)
    yield abs(louder) < 0.5, f"a response chosen while it plays is {louder:+.1f} dB louder after 2 s"
    off = rms([a - b for a, b in zip(late, early, strict=True)], 6) - rms(early, 6)
    yield off < -40, f"it differs by {off:.0f} dB after 5 s"


# TRLC-LINKS: REQ-SND-814, REQ-SND-833
def missing(rig):
    """A response that the unit does not have is replaced by the hall, before the first note and in mid-play."""
    x = silence(0.05) + burst(0.5, 3.5, 0.1) + burst(0.5, 1.5, 0.1)
    try:
        with mock.patch.dict(os.environ, RESPONSE=os.devnull):
            never, later = rig.play(x, Mix=100, Response=5)[0], rig.play(x, [(FS, {"Response": 5})], Mix=100, Response=12)[0]
    except sounds.BuildError as e:
        if "never ends" not in str(e):
            raise
        yield False, "a response that is missing is waited for without an end"
        return
    hall = rig.play(x, Mix=100)[0]
    yield never == hall, "without its response the hall plays from the start"
    off = rms([a - b for a, b in zip(later, hall, strict=True)], 4.1) - rms(hall, 4.1)
    yield off < -30, f"3 s after such a choice the hall plays, but for {off:.0f} dB"


# TRLC-LINKS: REQ-SND-831, REQ-SND-833
def swaps_softly(rig):
    """Another response starts without a click at whatever point of the long partitions (4096 samples) the change
    comes: a steady tone bends less than anybody hears."""
    x = tone([220], 2.4)
    for eighth in range(8):
        change = FS + 512 * eighth
        y = rig.play(x, [(change, {"Response": 11})], Mix=100)[0]
        bends = [abs(c - 2 * b + a) for a, b, c in zip(y, y[1:], y[2:], strict=False)]
        most = max(bends[change:2 * FS])
        yield most < FLOOR, f"a change {eighth} eighths into a partition bends the wave by {most:.4f}"


TABLE = {
    "reverb/ambience": [brief, wide, cuts, grows, ends],
    "reverb/bloom": [*USUAL, damps, opens, drifts("Mod")],
    "reverb/cathedral": [*USUAL, damps, waits, grows, slow_onset, drifts("Mod"), dense(0.2, **{"Pre Delay": 0})],
    "reverb/chamber": [*USUAL, damps, waits, grows, evenly(9), dense(0.05, **{"Pre Delay": 0}), dense(0.02, (0, 0.7), Density=0, **{"Pre Delay": 0})],
    "reverb/choir_reverb": [*USUAL, waits, sings],
    "reverb/cloud": [*USUAL, damps, forms, drifts("Drift"), dense(0.3)],
    "reverb/echo_room": [decays, both, ends],
    "reverb/freeze_reverb": [*USUAL, damps, freezes, fills_up],
    "reverb/gated_reverb": [wide, cuts, waits, grows, gates, opens_at, forgets, dulls, ends, dense(0.02, (0.8, 9.9), **{"Pre Delay": 0})],
    "reverb/irverb": [*(recording(*r) for r in RESPONSES), shortened, *TAPERS, settles, seamless, ready, in_time, alone, as_loud, keeps_highs, built_in, waits, cuts, swaps, swaps_wholly, swaps_softly, no_buzz, missing, wide],
    "reverb/hall": [*USUAL, damps, waits, grows, walls(((3.15, 22.73, 34.44, 40.23), (3.0, 24.6, 33.58, 36.19))),
                    ducks, drifts("Mod"), evenly(9), dense(0.15)],
    "reverb/lofi_reverb": [decays, cuts, grows, coarse, ends],
    "reverb/plate": [tapped(1662, ((-429, 3210, -4797, 7483, 8901), (-569, 3405, -5850, 6996, 7341)),
                            Diffusion=0, Mod=0, Damp=0, **{"Pre Delay": 0, "High Cut": 16, "Low Cut": 20}), *USUAL, damps, waits, drifts("Mod"), evenly(12), dense(0.05, **{"Pre Delay": 0}), dense(0.03, (0, 0.5), Diffusion=0, **{"Pre Delay": 0})],
    "reverb/reverse_reverb": [wide, cuts, reversed_, ends],
    "reverb/room": [*USUAL, damps, waits, grows, evenly(9), dense(0.08),
                    walls(((3.48, 4.88, 7.73, 8.81), (2.56, 5.19, 6.04, 7.63)))],
    "reverb/shimmer": [*USUAL, damps, waits, shimmers, drifts("Mod"), evenly(9)],
    "reverb/spring": [decays, chirps, two_springs, ends],
    "reverb/tiled_room": [*USUAL, damps, waits, grows, rattles],
}

if __name__ == "__main__":
    sys.exit(main(TABLE, sys.argv[1:]))
