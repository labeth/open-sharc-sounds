#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
"""The sound of effects that bend, step or run backwards against the wave that their design gives, sample by sample.

A response (fx_model.py) says nothing about these: they turn one frequency into others. So each design is written here a
second time, as a plain loop over the samples (fx_wave.py), and both play the same noise.

  python3 library/test/fx_wave_test.py [SOUND ...]"""
import math
import sys

import numpy as np
from fx_rig import main
from fx_signal import FS
from fx_wave import (
    Blur,
    Low1,
    Low2,
    Tuned,
    bent,
    bounded,
    cubic,
    curved_read,
    cycle,
    echoes,
    envelope_of,
    high,
    low,
    noise,
    pole,
    round_sine,
    rounded,
    run,
    spun_up,
    straight,
    swelling,
)

ALIKE = -36  # dB: what a sound may differ from its design, against the design
SECONDS = 1.5


# TRLC-LINKS: REQ-SND-856
def played(count):
    """Three struck notes of noise without its highest treble, on two sides that differ."""
    t = np.arange(count) / FS
    fall = sum((t >= at) * np.exp(-4 * np.maximum(0, t - at)) for at in (0.02, 0.5, 1.0))
    dice = np.random.default_rng(1)
    return np.array([Low2(6000).over(dice.uniform(-0.3, 0.3, count) * fall) for _ in range(2)])


# TRLC-LINKS: REQ-SND-856
def gain(decibels):
    return 10 ** (decibels / 20)


# TRLC-LINKS: REQ-SND-856
def plays(design, seconds=SECONDS, **values):
    """A check that the effect plays the wave of its design, which gets the input of both sides."""
    # TRLC-LINKS: REQ-SND-856
    def check(rig):
        x = played(round(seconds * FS))
        got, want = np.array(rig.play(x.tolist(), **values)), np.array(design(x))
        want = np.broadcast_to(want, got.shape)
        beside = 20 * math.log10(np.linalg.norm(got - want) / np.linalg.norm(want) + 1e-9)
        yield beside < ALIKE, f"{design.__name__}: with {values} the wave is {beside:.0f} dB beside the design"
    return check


# ---- modulation ----

# TRLC-LINKS: REQ-SND-856
def ringing(x):
    """The input times an oscillator bent towards a square, whose pitch a slow sine and the picking move. It begins
    downwards. The phase of the effect is rounded at each sample, by 0.01 of a turn in 5 s, so this one is short."""
    x = x.mean(0)
    touch = np.minimum(1, 3 * envelope_of(x, 2, 180))
    moves = 5 * round_sine(cycle(np.full(len(x), 2.0))) + 7 * touch
    carrier = -np.sin(2 * np.pi * cycle(200 * 2 ** (moves / 12)))
    square = bent(carrier * (1 + 2 * 0.4)) * (1 - 0.35 * 0.4)
    return gain(4.0) * Low2(5000).over(high(x, 60) * square)


# TRLC-LINKS: REQ-SND-856
def wavering(x):
    """A delay that sways as far as bends the pitch by Depth cents, half way from sine to triangle."""
    depth, speed = 40, 4.0
    place = cycle(np.full(x.shape[1], speed))
    wave = 0.5 * round_sine(place) + 0.5 * (1 - 4 * np.abs(place - 0.5))
    far = depth * math.log(2) / 1200 * FS / (2 * math.pi * speed)
    sway = low(far * swelling(x.sum(0), 200, 0) * (1 + wave) / (1 - 0.36338 * 0.5), 40)
    return [Low2(9000).over(curved_read(side, 2 + sway)) for side in x]


# TRLC-LINKS: REQ-SND-856
def crushed(x):
    """Filtered, held by a clock that sways by half an octave, rounded, and filtered twice."""
    rate, corner, drive = 7300, 7300 * (2 - 1.58 * 0.5), gain(6)
    clock = rate * 2 ** (0.5 * round_sine(np.arange(x.shape[1]) / FS % 1))
    place = cycle(clock)
    ticks = np.concatenate([[False], np.diff(place) <= 0])
    return [high(Low2(corner).over(Low2(corner).over(held(Low2(corner).over(side * drive), ticks, 6))), 20) / drive for side in x]


# TRLC-LINKS: REQ-SND-856
def held(x, ticks, bits):
    """The last value that a tick took, within -1..1, on a scale of so many bits."""
    # TRLC-LINKS: REQ-SND-856
    def step(last, v, tick):
        last = min(1.0, max(-1.0, v)) if tick else last
        return last, rounded(last, bits)
    return run(step, 0.0, x, ticks)


# TRLC-LINKS: REQ-SND-856
def turning(x):
    """A valve, then a horn above 800 Hz and a drum below it, whose mouths come near and go away: nearer is earlier, louder
    and, for the horn, brighter. The rotors speed up from rest, the horn sooner; the second microphone hears them 0.35
    of a turn earlier in their cycle."""
    x, push, near = x.mean(0), 1 + 5 * 0.5 ** 2, 1 - 0.7 * 0.4
    hot = high(bent(push * x + 0.1) - bent(0.1), 20) * push ** -0.8
    split = Tuned(math.sqrt(2))
    lows, highs = np.array([split(v, 800)[::2] for v in hot.tolist()]).T
    highs = Low2(7500).over(highs)
    horn, drum = (np.fromiter(spun_up(hz, ms), float, len(x)) for hz, ms in ((6.7, 900), (0.86 * 6.7, 3800)))

    # TRLC-LINKS: REQ-SND-856
    def heard(before):
        c, d = (round_sine((place + before) % 1) for place in (horn, drum))
        mouth = curved_read(highs, 24 - 19 * c)
        dull = low(mouth, 1800)
        far = 30 - 10 * d
        box = np.array([straight(lows, n - far[n]) for n in range(len(x))]) * (1 + 0.4 * near * d)
        return 1.3 * box + 1.4 * (dull + (0.6 + 0.55 * near * c) * (mouth - dull)) * (1 + 0.55 * near * c)
    return [gain(-2.5) * heard(before) for before in (0, 0.35)]


# ---- delay ----

# TRLC-LINKS: REQ-SND-856
def coarse_echo(x):
    """The memory of an early digital delay: a slow clock and steps that are finer for soft sounds, at every repeat."""
    time, back, rate, bits = 9600, 0.6, 9000, 8
    x, corner = x.mean(0), rate * (1.5 - 1.08 * 0.5)
    before, after, dull, bass = Low2(corner), Low2(corner, 0.541), Low2(corner, 1.307), Low1(50)
    place, last, store, out = 0.0, 0.0, np.zeros(len(x) + time), np.zeros(len(x) + 1)
    for n, v in enumerate(x):
        inside = before(bounded(v + back * out[n - 1]))
        new = (place + rate / FS) % 1
        last = inside if new <= place and n else last
        place, c = new, max(-1.0, min(1.0, last))
        step = rounded(math.copysign(math.sqrt(abs(c)), c), bits)
        y = dull(after(step * abs(step)))
        store[n + time] = y - bass(y)
        out[n] = store[n]
    return out[:-1]


# TRLC-LINKS: REQ-SND-856
def backwards(x):
    """Pieces that run backwards; the next one is faded in around the middle of the last."""
    piece, back, edge = 14400, 0.5, 1 + 7 * 0.6
    x, half = x.mean(0), piece // 2
    treble, bass = Low1(6000), Low1(80)
    line, out = np.zeros(len(x)), np.zeros(len(x) + 1)
    for n, v in enumerate(x):
        line[n] = bounded(v + back * out[n - 1])
        since = n % half
        older, younger = (line[n - 2 * age] if n >= 2 * age else 0.0 for age in (since + half, since))
        share = min(1.0, max(0.0, 0.5 + edge * (since / half - 0.5)))
        y = treble(older + (younger - older) * share)
        out[n] = y - bass(y)
    return gain(-2.0) * out[:-1]


# TRLC-LINKS: REQ-SND-856
def held_places(gates, size):
    """For each sample whether the caught slice plays, 10 ms longer than its gate, and the place in it."""
    rest = at = 0
    for go in gates:
        rest = 480 if go else max(0, rest - 1)
        at = at + 1 if rest and at < size - 1 else 0
        yield rest > 0, at


# TRLC-LINKS: REQ-SND-856
def stuttering(x):
    """In every second bar of three slices the last slice is caught and played again and again, softer by 3 dB each time."""
    size, bar = 4800, 14400
    gates = np.arange(1, x.shape[1] + 1) % (2 * bar) >= bar
    share, quick = 0.0, 1 - pole(2)
    line, out = np.zeros((2, x.shape[1] + size)), np.zeros_like(x)  # the line begins with a slice of silence
    for n, (on, at) in enumerate(held_places(gates, size)):
        share += (gates[n] - share) * quick
        now = n + size
        line[:, now] = gain(-3) * line[:, n] if on else x[:, n]
        seam = min(1.0, at / 144, (size - at) / 144)
        out[:, n] = x[:, n] + share * (line[:, now] * seam + 0.3 * x[:, n] - x[:, n])
    return out


# TRLC-LINKS: REQ-SND-856
def swells(x):
    """Each note fades in, 15 ms late, and the repeats follow the direct sound by Time in all."""
    time, back, early = 9600, 0.5, 720
    rising = 1.6 * swelling(x.sum(0), 100, 0)
    sides = []
    for side in x:
        late = np.concatenate([np.zeros(early), side[:-early]]) * rising
        treble, bass, out = Low1(5000), Low1(120), np.zeros(len(late) + 1)
        line = np.zeros(len(late) + time)
        for n, v in enumerate(late):
            line[n + time - early] = bounded(v + back * out[n - 1])
            y = treble(line[n])
            out[n] = y - bass(y)
        sides.append(late + out[:-1])
    return sides


# TRLC-LINKS: REQ-SND-856
class Grain:
    """One of three grains in turn: it picks its place, its pitch and its side from the dice when it begins."""

    # TRLC-LINKS: REQ-SND-856
    def __init__(self, dice, size, reach):
        self.dice, self.size, self.reach = dice, size, reach
        self.ratio = self.behind = self.age = self.side = 0
        self.place = None

    # TRLC-LINKS: REQ-SND-856
    def begin(self, n):
        shine, scatter, spread = 0.4, 50, 0.6
        lot = [self.dice[n - k] if n >= k else 0.0 for k in range(6)]
        octave = (2.0 if lot[2] > 0 else 0.5) if abs(lot[1]) < shine else 1.0
        self.ratio = octave * (1 + 0.00058 * scatter * lot[3])
        self.behind = 8 + max(0.0, self.ratio - 1) * self.size + (0.5 + 0.5 * lot[4]) * self.reach
        self.age, self.side = 0, spread * lot[5]
        self.place = self.side if self.place is None else self.place

    # TRLC-LINKS: REQ-SND-856
    def heard(self, line, n):
        """(left, right) of the grain from a line that ends at sample n, without its fades."""
        at = n - max(8.0, self.behind + self.age * (1 - self.ratio))
        whole = math.floor(at)
        a, b = (line[k] if k >= 0 else 0.0 for k in (whole, whole + 1))
        self.age += 1
        self.place += (self.side - self.place) * (1 - pole(2))
        tap = 0.58 * (a + (at - whole) * (b - a))
        return tap * (1 - self.place), tap * (1 + self.place)


# TRLC-LINKS: REQ-SND-856
def clouded(cloud, line, n):
    """(left, right) of three grains that take turns: every third of a grain the oldest one ends and begins anew."""
    third = cloud[0].size // 3
    since, youngest = n % third, (n // third + 1) % 3
    if since == 0:
        for grain in cloud if n == 0 else [cloud[youngest]]:
            grain.begin(n)
    both = np.zeros(2)
    for i, grain in enumerate(cloud):
        rest = 1 - abs(2 * ((youngest - i) % 3 + since / third) / 3 - 1)
        both += np.array(grain.heard(line, n)) * rest * rest * (3 - 2 * rest)
    return both


# TRLC-LINKS: REQ-SND-856
def grains(x):
    """Three grains of 60 ms, 40 % of them an octave away, and grains of grains."""
    back = 0.5 * 0.4
    x, dice = x.mean(0), noise(x.shape[1], 1)
    cloud = [Grain(dice, 2880, 4800) for _ in range(3)]
    filters = Low2(7000), Low2(7000)
    line, out, last = np.zeros(len(x)), np.zeros((2, len(x))), 0.0
    for n, v in enumerate(x):
        line[n] = bounded(v + back * last)
        out[:, n] = [f(v) for f, v in zip(filters, clouded(cloud, line, n), strict=True)]
        last = out[:, n].sum()
    return gain(2.9) * out


# TRLC-LINKS: REQ-SND-856
def swaying(x):
    """The echo wavers in pitch, on one side up while it goes down on the other, and so once more at each repeat."""
    far, wave = 0.5 * 90 / 2, round_sine(cycle(np.full(x.shape[1], 2.0)))

    # TRLC-LINKS: REQ-SND-856
    def side(way):
        treble, bass = Low1(6000), Low1(90)

        # TRLC-LINKS: REQ-SND-856
        def read(line, n):
            y = treble(cubic(line, n - 9600 - 8 - far * (1 + way * wave[n])))
            return y - bass(y)
        return read
    return [echoes(x[0], 0.6, side(1)), echoes(x[1], 0.6, side(-1))]


# TRLC-LINKS: REQ-SND-856
def opening(x):
    """A band that a slow sine moves and that loud playing on either side opens for both."""
    loud = np.minimum(1, 4 * envelope_of(x.sum(0), 4, 250))
    corner = 900 * 2 ** (1.8 * 0.5 * round_sine(cycle(np.full(x.shape[1], 2.0))) + 2.5 * 0.4 * loud)

    # TRLC-LINKS: REQ-SND-856
    def side():
        band, bass = Tuned(1.41 - 1.05 * 0.45), Low1(40)

        # TRLC-LINKS: REQ-SND-856
        def read(line, n):
            y = band(line[n - 9600] if n >= 9600 else 0.0, corner[n])[1]
            return y - bass(y)
        return read
    return [gain(1.0) * echoes(one, 0.6, side()) for one in x]


# TRLC-LINKS: REQ-SND-856
def drifting_blur(x):
    """The lines before the allpasses waver by 27 samples, against each other."""
    wave, g = 0.75 * 36 * round_sine(cycle(np.full(x.shape[1], 0.7))), 0.7 * 0.65

    # TRLC-LINKS: REQ-SND-856
    def side(way, places):
        blurs, treble, bass = [Blur(n, g) for n in places], Low1(5000), Low1(100)

        # TRLC-LINKS: REQ-SND-856
        def read(line, n):
            y = straight(line, n - (9600 - 1625) - way * wave[n])
            for blur in blurs:
                y = blur(y)
            y = treble(y)
            return y - bass(y)
        return read
    return [echoes(x[0], 0.6, side(1, (241, 557, 811))), echoes(x[1], 0.6, side(-1, (263, 523, 857)))]


# TRLC-LINKS: REQ-SND-856
def swept_clock(x):
    """Chips whose clock runs up and down in straight lines: the echo wavers by 0.5 * 0.4 % of its time."""
    time, cut = 9600, min(7500, 0.33 * 2048000 / 200) * (0.45 + 0.8 * 0.5)
    wave = time * 0.5 * 0.004 * (1 - 4 * np.abs(cycle(np.full(x.shape[1], 2.0)) - 0.5))
    before, after, bass = Low2(cut, 0.75), Low2(cut, 0.6), Low1(60)
    chips = []

    # TRLC-LINKS: REQ-SND-856
    def read(line, n):
        chips.append(float(bent(0.8 * before(line[n]) + 0.08) - bent(0.08)) / 0.8)
        y = after(straight(chips, n - time - wave[n]))
        return y - bass(y)
    return echoes(x.mean(0), 0.6, read)


TABLE = {
    "delay/bucket_delay": [plays(swept_clock, 0.9, Time=200, Feedback=60, Mod=50, Rate=2, Grit=0, Tone=50, Mix=100)],
    "delay/chorus_delay": [plays(swaying, 0.9, Time=200, Feedback=60, Depth=50, Rate=2, Mix=100)],
    "delay/filter_delay": [plays(opening, 0.9, Time=200, Feedback=60, Filter=900, Sweep=50, Rate=2, Resonance=45, Type=1, Touch=40, Mix=100)],
    "delay/smear_delay": [plays(drifting_blur, 0.9, Time=200, Feedback=60, Smear=65, Mod=75, Mix=100)],
    "delay/grain_cloud": [plays(grains, 1.0, Reach=100, Grain=60, Octaves=40, Scatter=50, Feedback=40, Spread=60, Tone=7, Mix=100)],
    "delay/lofi_delay": [plays(coarse_echo, Time=200, Feedback=60, Rate=9, Bits=8, Jitter=0, Mix=100)],
    "delay/reverse_delay": [plays(backwards, Time=300, Feedback=50, Mix=100)],
    "delay/stutter": [plays(stuttering, Slice=100, Auto=1, Repeats=3, Fade=3, Under=30)],
    "delay/swell_delay": [plays(swells, Time=200, Feedback=50, Swell=100, Mix=50, **{"Swell Dry": 1})],
    "modulation/bit_crusher": [plays(crushed, Bits=6, Rate=7.3, Smooth=50, Sweep=0.5, Speed=1, Drive=6)],
    "modulation/pitch_vibrato": [plays(wavering, Speed=4, Depth=40, Rise=200, Shape=50, Tone=9)],
    "modulation/ring_modulator": [plays(ringing, 0.7, Freq=200, Shape=40, Sweep=5, Rate=2, Touch=7, Tone=5, Mix=100)],
    "modulation/rotary_speaker": [plays(turning, Rotor=1, Drive=50, Distance=40, **{"Fast Rate": 6.7, "Horn Drum": 50, "Mic Spread": 70})],
}

if __name__ == "__main__":
    sys.exit(main(TABLE, sys.argv[1:]))
