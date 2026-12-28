#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
"""The responses of the reverbs against their designs (fx_model.py). A room of lines that feed each other is a set of
linear equations for each frequency; without Mod nothing moves, and the design says the whole tail.

  python3 library/test/fx_model_room_test.py [SOUND ...]"""
import math
import sys
from typing import NamedTuple

import numpy as np
from fx_model import (
    FS,
    F,
    How,
    answers,
    between,
    blurred,
    colour,
    follow,
    gain,
    hp1,
    hp2,
    late,
    looped,
    lp1,
    lp2,
    ms,
    second,
    sine,
    slope,
)
from fx_rig import main

SWAYS = -18  # dB for the rooms whose lines always sway: they move on while the tail lasts
FIRST, SECOND = (113, 229, 349, 467), (127, 211, 367, 487)  # the diffusers of the two sides


# TRLC-LINKS: REQ-SND-854
def kept(samples, seconds):
    """The gain of a pass of so many samples when 60 dB are lost in this time."""
    return 10 ** (-3 * samples / FS / seconds)


# TRLC-LINKS: REQ-SND-854
def crossed(n):
    """The matrix of J. Hadamard: every line feeds every other one alike, with signs that keep the energy."""
    signs = np.array([[1.0]])
    while len(signs) < n:
        signs = np.block([[signs, signs], [signs, -signs]])
    return signs / math.sqrt(n)


# TRLC-LINKS: REQ-SND-854
def tail(lines, into):
    """What comes out of lines that feed each other: `lines` is a pass through each, `into` what goes in, for each
    frequency."""
    n = len(lines)
    lines, into = np.array(lines).T, np.array([np.broadcast_to(v, len(F)) for v in into]).T
    back = late(1)[:, None, None] * lines[:, :, None] * crossed(n)[None]
    return np.linalg.solve(np.eye(n)[None] - back, (lines * into)[:, :, None])[:, :, 0].T


# TRLC-LINKS: REQ-SND-854
def fading(length, times, corner):
    """What a pass takes: times are the seconds of the lows and of the highs, corner lies between them."""
    low, high = (kept(length, t) for t in times)
    return high + (low - high) * follow(1 - math.exp(-2 * math.pi * corner / FS))


# TRLC-LINKS: REQ-SND-854
def diffused(places, g):
    """Four allpasses, the last two weaker."""
    return blurred(places[0], g) * blurred(places[1], g) * blurred(places[2], 0.9 * g) * blurred(places[3], 0.8 * g)


# TRLC-LINKS: REQ-SND-854
class Tank(NamedTuple):
    """Eight lines, with a diffuser for each side."""
    lengths: tuple
    size: float
    times: tuple  # s: of the lows and of the highs
    corner: float  # Hz: between the two
    g: float  # of the diffusers
    sway: tuple = (0, 0)  # samples, and the place in its cycle; None where no line can
    before: tuple = (1, 1)  # what stands before the diffusers


# TRLC-LINKS: REQ-SND-854
def sound_of(tank):
    size, (move, at) = tank.size, tank.sway or (0, 0)
    ways = {0: sine(at), 2: sine(at + 0.25), 5: -sine(at), 7: -sine(at + 0.25)} if tank.sway else {}
    lines = []
    for i, length in enumerate(tank.lengths):
        n = length * size + move * (1 + ways[i]) if i in ways else int(length * size + 0.005)
        lines.append(between(n - 1) * fading(length * size, tank.times, tank.corner))
    into = tank.before[0] * diffused(FIRST, tank.g), tank.before[1] * diffused(SECOND, tank.g)
    y = tail(lines, [into[i % 2] for i in range(8)])
    return 0.5 * np.array([y[0] - y[2] + y[4] - y[6], y[1] - y[3] + y[5] - y[7]])


# TRLC-LINKS: REQ-SND-854
def early(places, strengths, size):
    """The first reflections, alternately upright and inverted."""
    return sum(g * (-1) ** i * late(int(at * size + 0.005)) for i, (at, g) in enumerate(zip(places, strengths, strict=True)))


# TRLC-LINKS: REQ-SND-854
def bounded(low, high):
    return hp1(low) * lp2(high)


# TRLC-LINKS: REQ-SND-854
def damped(damp):
    """Damp 0..1: the part of the decay that is left to the highs."""
    return 1 - 0.88 * damp


# TRLC-LINKS: REQ-SND-854
def loudness(decay, size=1):
    """A long tail is made softer, so that it stays behind the playing."""
    return (decay / size) ** -0.4


# TRLC-LINKS: REQ-SND-854
def hall():
    room = 1.3 * loudness(1, 0.8) * sound_of(Tank((1607, 1901, 2203, 2551, 2963, 3389, 3823, 4397), 0.8, (1, damped(0.5)), 2500, 0.65))
    first = 0.4 * np.array([early((151, 1091, 1653, 1931), (0.776, 0.504, 0.417, 0.384), 0.8),
                            early((144, 1181, 1612, 1737), (0.783, 0.498, 0.433, 0.354), 0.8)])
    return 1 + ms(22) * bounded(90, 8000) * (room + first)


# TRLC-LINKS: REQ-SND-854
def room():
    decay = 0.3
    body = 0.8 * loudness(decay - 0.04, 0.8) * sound_of(
        Tank((521, 593, 677, 769, 881, 1009, 1153, 1301), 0.8, (decay - 0.04, (decay - 0.04) * damped(0.45)), 3500, 0.6, (5, 0.8 * 0.55)))
    first = 0.6 * np.array([early((167, 234, 371, 423, 504, 570), (0.517, 0.452, 0.361, 0.335, 0.241, 0.279), 0.8),
                            early((123, 249, 290, 366, 454, 537), (0.594, 0.471, 0.441, 0.316, 0.282, 0.319), 0.8)])
    return 1 + ms(5) * bounded(90, 9000) * (body + first)


# TRLC-LINKS: REQ-SND-854
def cathedral():
    """Two long allpasses for each side before the tank let the tail build up slowly."""
    g = 0.3 + 0.42 * 0.6
    slow = blurred(2111, g) * blurred(3329, g), blurred(1999, g) * blurred(3539, g)
    body = sound_of(Tank((3203, 3701, 4337, 5003, 5801, 6709, 7703, 8887), 1.1, (2, 2 * damped(0.65)), 2000, 0.6, before=slow))
    return 1 + 1.7 * loudness(2, 1.1) * ms(45) * bounded(110, 5500) * body


# TRLC-LINKS: REQ-SND-854
def tiles():
    """A bare room, two walls between which an echo rattles, and no side below 500 Hz."""
    decay, size = 0.5, 0.6
    body = 0.65 * loudness(decay, size) * sound_of(
        Tank((211, 257, 311, 379, 461, 557, 673, 811), size, (decay, decay * damped(0.12)), 6000, 0.5, None))
    rattle = []
    for length in (887, 941):
        one = between(length * size) * colour(9000, 300)
        rattle.append(2 * 0.35 * looped(one, kept(length * size, 0.8 * decay) * one))
    left, right = body + np.array(rattle)
    side = hp1(500) * (left - right)
    return 1 + bounded(180, 14000) * 0.5 * np.array([left + right + side, left + right - side])


# TRLC-LINKS: REQ-SND-854
def plate():
    """Six allpasses, then two halves of a figure of eight, each heard at seven places of both."""
    decay = 0.6
    held, ring = kept(9550, decay - 0.2), 0.2 * decay
    into = blurred(611, 0.625) * blurred(447, 0.625)
    for place in (71, 131, 229, 173):
        into = into * blurred(place, 0.75)
    dark = follow(1 - math.exp(-2 * math.pi * 16000 * 0.06 ** 0.25 / FS)) * held
    a1, b1 = blurred(1084, -0.7), blurred(1464, -0.7)
    a3, b3 = late(7182) * dark * blurred(2903, ring), late(6801) * dark * blurred(4283, ring)
    a_on, b_on = a1 * a3 * late(5999) * held * late(1), b1 * b3 * late(5101) * held * late(1)
    a = a1 * (1 + b_on) / (1 - a_on * b_on)
    b = b1 * (1 + a_on) / (1 - a_on * b_on)
    left = b * (late(429) + late(4797) + b3 * (late(3219) - late(3085))) - a * (late(3210) + a3 * (late(301) + late(1719)))
    right = a * (late(569) + late(5850) + a3 * (late(4311) - late(1981))) - b * (late(3405) + b3 * (late(540) + late(195)))
    return 1 + 1.2 * loudness(decay) * ms(10) * into * bounded(120, 12000) * 0.6 * np.array([left, right])


# TRLC-LINKS: REQ-SND-854
def nested(places, g, inner):
    """An allpass of the first length, in its line one of the second length, if there is one."""
    place, inside = places
    line = late(place) * inner * (blurred(inside, g) if inside else 1)
    return (g + line) / (1 + g * line)


# TRLC-LINKS: REQ-SND-854
def shimmer_without():
    """Shimmer 0: four lines, each with an allpass in an allpass."""
    keep, high = 1.5 - 0.2, damped(0.45) * (1 - 0.3 * 0.45)
    sizes = zip((4027, 4621, 5237, 5953), (1103, 1289, 1429, 1613), (283, 331, 379, 431), strict=True)
    lines = [late(d - 1) * nested((a, b), 0.55, 1) * fading(d + a + b, (keep, keep * high), 3500) for d, a, b in sizes]
    left, right = blurred(349, 0.62) * blurred(467, 0.55), blurred(367, 0.62) * blurred(487, 0.55)
    y = tail(lines, (left, right, 0.7 * left, -0.7 * right))
    return 1 + 1.4 * loudness(1.5) * ms(25) * bounded(160, 6000) * np.array([y[0] - y[2], y[1] - y[3]])


# TRLC-LINKS: REQ-SND-854
def cloud():
    """Four allpasses with an allpass and a line behind each in a ring; both sides come in at different places, twice."""
    decay, g, damp = 2, 0.52, 0.4
    air = lp1(3500) + (1 - 0.94 * damp) * (1 - lp1(3500))
    held = decay / (1 - 0.022 * damp * decay)
    loss = kept(12150, held - 0.7) * hp1(8)
    a, b, c, d = (nested((first, 0), g, air) * blurred(then, g) * late(rest) for first, then, rest in (
        (1931, 2699, 1013), (2287, 3301, 809), (2083, 2897, 1151), (1777, 3469, 907)))
    x, y = (diffused(places, 0.6) * (1 - 0.65 + 0.65 * (0.5 * late(way) + 0.85 * late(2 * way)))
            for places, way in ((FIRST, 4801), (SECOND, 5501)))
    whole = 1 - late(1) * a * loss * b * c * loss * d
    a1 = a * (x + late(1) * y * c * loss * d) / whole
    a2 = a1 * loss * b
    b1 = (a2 + y) * c
    b2 = b1 * loss * d
    return 1 + 1.8 * loudness(decay) * bounded(130, 7000) * np.array([0.8 * a1 + 0.55 * b1, 0.8 * b2 - 0.55 * a2])


# TRLC-LINKS: REQ-SND-854
def swell_back():
    """Ten reflections that grow towards Time, five on each side, blurred before and after."""
    g, shape, time = 0.74 * 0.8, 0.6, 14400
    places = (0.071, 0.163, 0.247, 0.352, 0.441, 0.548, 0.639, 0.751, 0.846, 0.953)
    sides = [0, 0]
    for i, place in enumerate(places):
        high = 10 ** (-1.9 * shape * (1 - place)) * (0.34 + 0.22 * shape) * (-1) ** (i // 2)
        sides[i % 2] = sides[i % 2] + high * late(time * place)
    into = blurred(281, g) * blurred(653, g) * blurred(977, g)
    into = into / (1 - 0.3 * late(time + 1)) * bounded(130, 7000)
    ends = [blurred(a, g) * blurred(b, g) * blurred(c, g) for a, b, c in ((97, 397, 1249), (89, 431, 1151))]
    return [1 + into * side * end for side, end in zip(sides, ends, strict=True)]


# TRLC-LINKS: REQ-SND-854
def chamber():
    """Two allpasses for each side pack the reflections, less so in a short decay."""
    decay, density = 0.4, 0.8
    g = 1.5 * decay * (0.13 + 0.65 * density)
    keep = decay - 0.08
    pack = blurred(677, g) * blurred(311, g), blurred(709, g) * blurred(283, g)
    body = sound_of(Tank((887, 1049, 1223, 1409, 1609, 1823, 2039, 2267), 0.9, (keep, keep * damped(0.5)), 2800, 0.35 + 0.35 * density,
                         (6, 0.6 * 0.55), pack))
    return 1 + 0.9 * loudness(keep, 0.9) * ms(18) * bounded(140, 7000) * body


# TRLC-LINKS: REQ-SND-854
def opened():
    """The gate that notes open stays open for a click as soft as this one."""
    body = sound_of(Tank((1693, 1997, 2309, 2657, 3049, 3491, 3989, 4513), 1.15, (1, damped(0.45)), 3000, 0.7))
    return 1 + 1.7 * loudness(1, 1.15) * bounded(150, 6000) * body


# TRLC-LINKS: REQ-SND-854
def between_vowels(place):
    """Three formants between "ah" and "ee", or as `place` 0..1 says; the third is weak in "oo" and strong in "ee"."""
    # TRLC-LINKS: REQ-SND-854
    def at(marks):
        low, middle, high = marks
        return low + (middle - low) * 2 * place if place <= 0.5 else middle + (high - middle) * (2 * place - 1)
    bands = (((310, 730, 280), 2.6, 1.1), ((870, 1150, 2250), 2.1, 0.8), ((2250, 2450, 2900), at((0.3, 0.9, 1.6)), 0.65))
    return sum(level * wide * 0.14 * second(at(marks), wide * 0.14)[1] for marks, level, wide in bands)


# TRLC-LINKS: REQ-SND-854
def choir_tail():
    body = sound_of(Tank((1741, 2017, 2333, 2689, 3083, 3539, 4049, 4639), 1.1, (1, 0.6), 3500, 0.68, (16, 0.4 * 0.62)))
    return gain(-4) * 1.7 * loudness(1, 1.1) * ms(20) * bounded(110, 7000) * body


# TRLC-LINKS: REQ-SND-854
def plain_choir():
    return 1 + choir_tail()


# TRLC-LINKS: REQ-SND-854
def singing_choir():
    return 1 + choir_tail() * between_vowels(0.75)


# TRLC-LINKS: REQ-SND-854
def beside_an_echo():
    """With Space at its end only the room is heard; the first repeat comes after the response has been judged."""
    body = sound_of(Tank((907, 1063, 1237, 1433, 1657, 1901, 2179, 2503), 1, (0.5, 0.5 * 0.45), 2500, 0.62, (6, 0.7 * 0.55)))
    return 1 + 0.8 * loudness(0.5) * 0.5 * bounded(110, 6000) * body


# TRLC-LINKS: REQ-SND-854
def held_open():
    """A tail of 9 s, cut off by the gate long after it has been judged; a click twice as strong as usual opens it."""
    body = sound_of(Tank((599, 701, 821, 967, 1129, 1319, 1543, 1801), 0.7, (9, 9 * damped(0.2)), 4500, 0.7, (3, 0.9 * 0.7)))
    return 2 * (1 + gain(-6) * 0.28 * bounded(120, 11000) * body)


# TRLC-LINKS: REQ-SND-854
def pad(frozen):
    """The network of the reverb that can be frozen; both sides sway against each other, slowest at a quarter of 3.2 s."""
    # TRLC-LINKS: REQ-SND-854
    def design():
        decay = 1
        times = [1000 if frozen else t for t in (decay, decay * damped(0.4))]
        body = (0.25 if frozen else 1) * 1.25 * loudness(decay) * sound_of(
            Tank((1723, 1999, 2311, 2663, 3067, 3527, 4021, 4603), 1, times, 3000, 0.68, None))
        dull = gain(-3) * lp1(2000) if frozen else 1
        sides = np.array([late(40 + 30 * way * sine(0.31 * 0.8)) for way in (1, -1)])
        return 1 + gain(-1) * dull * sides * bounded(90, 8000) * body
    design.__name__ = "frozen" if frozen else "not_frozen"
    return design


# TRLC-LINKS: REQ-SND-854
def coarse():
    """Three plain echoes for each side, read by a clock of 32 kHz: of three samples two are new, the third repeats one."""
    decay, size = 0.5, 0.8
    clock = (2 + late(1)) / 3
    sides = []
    for lengths, place in (((1553, 1777, 2143), 347), ((1621, 1867, 2027), 379)):
        passes = [between(n * size) * lp1(4500) for n in lengths]
        echoes = sum(looped(one, kept(n * size, decay) * one) for one, n in zip(passes, lengths, strict=True))
        sides.append(echoes * blurred(place, 0.6) * blurred(131, 0.6))
    return 1 + 0.68 * loudness(decay, size) * lp2(32000 * 0.42) * clock ** 2 * bounded(120, 6000) * np.array(sides)


# TRLC-LINKS: REQ-SND-854
def wound(length, decay, drip):
    """A spring at half the rate, so that each of its samples lasts two: 128 allpasses of three samples hold the treble
    back, the wire delays, and each pass loses what lies below 40 Hz and a little treble."""
    a = 0.12 + 0.005 * drip
    chirp = ((a + late(6)) / (1 + a * late(6))) ** 128
    whole = int(length)
    wire = (1 - length + whole) * late(2 * whole) + (length - whole) * late(2 * whole + 2)
    low, high = (share / (1 - (1 - share) * late(2)) for share in (0.0104, 0.88))
    once = chirp * wire * (1 - low) * high
    keeps = -math.exp(-math.log(1000) * (length + 384 * (1 - a) / (1 + a)) / (FS / 2 * 1.05 * decay))
    return once / (1 - keeps * once)


# TRLC-LINKS: REQ-SND-854
def two_springs():
    """A valve at rest beside its middle drives two springs, each nearer to one side, and the splash, on opposite sides."""
    decay, dwell, drip, tension, share = 1, 0.3, 60, 40, 0.5
    drive = 1 + 9 * dwell ** 2
    into = hp2(160) * slope(0.2) * math.sqrt(drive)
    springs = [into * lp2(5000, 0.54) * lp2(5000, 1.31) * lp2(3600, 0.54) * lp2(3600, 1.31)
               * wound((945 + 200 * k) * (1.45 - 0.0075 * tension), decay, drip) for k in range(2)]
    pass_once = late(1291) * hp2(2600) * follow(0.6) * ((late(3) - 0.6) / (1 - 0.6 * late(3))) ** 6
    splash = share * into * pass_once / (1 + 0.55 * pass_once)
    return 1 + 0.75 * np.array([0.75 * springs[0] + 0.42 * springs[1] + splash, 0.42 * springs[0] + 0.75 * springs[1] - splash])


QUIET = {"Mod": 0, "Mix": 50}
TABLE = {
    "reverb/lofi_reverb": [answers(coarse, How(near=SWAYS), Decay=0.5, Rate=32, Bits=14, Warp=0, Mix=50)],
    "reverb/gated_reverb": [answers(held_open, How(sides=(2, 2), near=SWAYS), Threshold=-60, Mix=50, **{"Open Time": 1000})],
    "reverb/freeze_reverb": [answers(pad(False), How(0.7, near=SWAYS), Decay=1, Mix=50),
                             answers(pad(True), How(0.7, near=SWAYS), Decay=1, Freeze=1, Feed=100, Mix=50, **{"Pad Level": -3, "Pad Tone": 2})],
    "reverb/echo_room": [answers(beside_an_echo, How(near=SWAYS), Time=1000, Space=100, Decay=0.5, Tone=6, Mix=50)],
    "reverb/choir_reverb": [answers(plain_choir, How(near=SWAYS), Decay=1, Move=0, Sing=0, Mix=50),
                            answers(singing_choir, How(near=SWAYS), Decay=1, Move=0, Sing=100, Vowel=75, Mix=50)],
    "reverb/bloom": [answers(opened, Decay=1, Rise=50, Sens=-24, **QUIET)],
    "reverb/spring": [answers(two_springs, Decay=1, Dwell=30, Drip=60, Tone=3.6, Mix=50, Splash=50, Tension=40, Wobble=0)],
    "reverb/cathedral": [answers(cathedral, Decay=2, **QUIET)],
    "reverb/chamber": [answers(chamber, How(near=SWAYS), Decay=0.4, Mix=50)],
    "reverb/cloud": [answers(cloud, Decay=2, Drift=0, Mix=50)],
    "reverb/hall": [answers(hall, Decay=1, Size=80, **QUIET)],
    "reverb/plate": [answers(plate, Decay=0.6, **QUIET)],
    "reverb/reverse_reverb": [answers(swell_back, Time=300, Repeat=30, Mix=50)],
    "reverb/room": [answers(room, How(near=SWAYS), Decay=0.3, Mix=50)],
    "reverb/shimmer": [answers(shimmer_without, Decay=1.5, Shimmer=0, **QUIET)],
    "reverb/tiled_room": [answers(tiles, Decay=0.5, Mix=50)],
}

if __name__ == "__main__":
    sys.exit(main(TABLE, sys.argv[1:]))
