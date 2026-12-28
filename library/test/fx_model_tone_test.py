#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
"""The responses of the filters, of the tools and of a shifter at rest against their designs (fx_model.py).

  python3 library/test/fx_model_tone_test.py [SOUND ...]"""
import math
import sys

import numpy as np
from fx_model import (
    EVEN,
    FS,
    MOVING,
    How,
    answers,
    blurred,
    follow,
    gain,
    hp1,
    hp2,
    late,
    looped,
    lp1,
    lp2,
    mixed,
    ms,
    second,
    sine,
)
from fx_rig import main

LOW_E = 82.4069
KINDS = (gain(-10.5), 1, gain(-10.0))  # what makes low-pass, band and high-pass about as loud on a guitar


# TRLC-LINKS: REQ-SND-854
def damping(resonance):
    """Resonance 0..1 takes the damping from 1.42 to a twentieth of it."""
    return 1.42 * 0.05 ** resonance


# TRLC-LINKS: REQ-SND-854
def swept_wah():
    """A band with a little of the bass below it, 1.5 octaves to each side of Center at Depth 100."""
    k = damping(0.8 * 0.6)
    def side(turns):
        low, band, _ = second(850 * 2 ** (1.5 * 0.7 * sine(turns - 0.5 / (2 * math.pi * 30))), k)
        return 0.3 * low + (1.5 * k + 0.25) * band
    return [side(0.15), side(0.4)]


# TRLC-LINKS: REQ-SND-854
def pedal_wah():
    """Three quarters of the way from Heel to Toe; a peak that gets wider and louder upwards."""
    pedal, sharp = 0.75, 0.3
    k = (0.13 + 0.12 * pedal) * 3 ** (1 - 2 * sharp)
    low, band, _ = second(370 * (2100 / 370) ** pedal, k)
    return 0.45 * 0.25 * low + 2.6 * k * 2 ** sharp * band


# TRLC-LINKS: REQ-SND-854
def string(hertz, seconds, corner):
    """A line as long as a wave, with the delay of its low-pass taken off, that loses 60 dB in this time."""
    share = 1 - math.exp(-2 * math.pi * corner / FS)
    one = late(FS / hertz - 1 - (1 - share) / share) * follow(share)
    return looped(one, 10 ** (-3 / (hertz * seconds)) * one)


# TRLC-LINKS: REQ-SND-854
def strings():
    """Four strings of a major chord, the upper three a few cents beside, in pairs on the sides."""
    decay = 0.2
    a, b, c, d = (string(LOW_E * 2 ** ((5 + st) / 12), decay, 16000 * 0.06 ** 0.29) for st in (0, 4.03, 6.98, 12.04))
    into = hp1(90) * 0.12 * decay ** -0.35
    left, right = a + c, b + d
    return mixed(into * np.array([1.7 * left + 0.3 * right, 0.3 * left + 1.7 * right]), -5.0, -3.9)


# TRLC-LINKS: REQ-SND-854
def comb():
    """The same line with a feedback that is set, an octave over the low E; a negative one keeps the odd overtones."""
    share = 1 - math.exp(-2 * math.pi * 16000 * 0.06 ** 0.35 / FS)
    one = late(FS / (2 * LOW_E) - 1 - (1 - share) / share) * follow(share)
    return mixed(looped(one, -0.75 * one) * hp1(20) * (1 - 0.6 * 0.75), 2.5, -4.4)


# TRLC-LINKS: REQ-SND-854
def bank():
    """The third of eight bands, 0.83 octaves apart, is open and the others are at a half; bands alternate at the
    sides."""
    sides = [0, 0]
    for i in range(8):
        q = 1.7
        sides[i % 2] = sides[i % 2] + (1 if i == 2 else 0.5) / q * second(110 * 2 ** (0.83 * i), 1 / q)[1]
    left, right = sides
    return gain(2.8) * np.array([1.7 * left + 0.3 * right, 0.3 * left + 1.7 * right])


# TRLC-LINKS: REQ-SND-854
def ladder(corner, feedback):
    """Four poles, and what comes out of them taken off the input again."""
    four = lp1(corner) ** 4
    return four / (1 + feedback * four)


# TRLC-LINKS: REQ-SND-854
def driven_ladder():
    """Drive 10 dB makes it 2.5 dB louder; Resonance gives back what it takes from the bass."""
    return gain(1.5 + 10 - 7.5) * (1 + 1.6 * 0.45) * ladder(900, 3.85 * 0.45)


# TRLC-LINKS: REQ-SND-854
def stepped_ladder():
    return gain(1.5) * (1 + 1.6 * 0.6) * ladder(500, 3.6 * 0.6)


# TRLC-LINKS: REQ-SND-854
def of_kind(kind, corner, k):
    """One output of a filter of second order, the band with 0 dB at its top."""
    return KINDS[kind] * second(corner, k)[kind] * (k if kind == 1 else 1)


# TRLC-LINKS: REQ-SND-854
def kinds(kind, tuned):
    """A design for one choice of the menu Type; `tuned` is the corner, the damping and the gain in dB."""
    corner, k, decibels = tuned
    # TRLC-LINKS: REQ-SND-854
    def design():
        return gain(decibels) * of_kind(kind, corner, k)
    design.__name__ = ("low_pass", "band_pass", "high_pass")[kind]
    return design


# TRLC-LINKS: REQ-SND-854
def nearly_closed():
    """At -60 % the low-pass stands 0.6 of 7.2 octaves under 11 kHz, and the high-pass at its lowest."""
    k = damping(0.7 * 0.35)
    return gain(-0.6) * second(11000 * 2 ** (-7.2 * 0.6), k)[0] * second(20, 1.42)[2]


# TRLC-LINKS: REQ-SND-854
def half_open():
    """At +5 % 0.6 of the filters is heard beside the direct sound, so that the middle is flat, and 0.6 of Resonance."""
    k = damping(0.7 * 0.35)
    return gain(-0.6) * (0.4 + 0.6 * second(11000, 1.42)[0] * second(20 * 2 ** (8 * 0.05), 1.42 + 0.6 * (k - 1.42))[2])


# TRLC-LINKS: REQ-SND-854
def window():
    """A high-pass and a low-pass, half of Width to each side of Center."""
    k = damping(0.7 * 0.45)
    return second(800 / 2 ** 1.25, k)[2] * second(800 * 2 ** 1.25, k)[0]


# TRLC-LINKS: REQ-SND-854
def between_ah_and_ee():
    """Halfway from "ah" to "ee": three formants, the upper ones narrower and weaker, over a little of the sound itself."""
    k = 0.25 * 0.3 ** 0.6
    def formant(high, width, *ends):
        return high * width * k * second(sum(ends) / 2, width * k)[1]
    return 1.5 * (0.08 + formant(2.6, 1.1, 730, 280) + formant(2.1, 0.8, 1150, 2250) + formant(1.25, 0.65, 2450, 2900))


# TRLC-LINKS: REQ-SND-854
def parted():
    """Fourth order each way; Swap puts the lows, 3 dB down, to the right."""
    return [gain(-6) * hp2(300) ** 2, gain(-3) * lp2(300) ** 2]


# TRLC-LINKS: REQ-SND-854
def panned():
    return [-gain(-6) * 0.6 * EVEN, 0 * EVEN]


# TRLC-LINKS: REQ-SND-854
def panned_mono():
    """A sound on the left alone, summed, is half as loud on both sides, then Pan 40 takes 0.4 off the left."""
    return [0.6 * 0.5 * EVEN, 0.5 * EVEN]


# TRLC-LINKS: REQ-SND-854
def blended():
    """A third of the way from A to B by cosine and sine, B inverted, and half of the way to stereo."""
    a, b = gain(-6) * math.cos(math.pi / 6), -gain(3) * math.sin(math.pi / 6)
    return [0.75 * (a + 0.5 * b) * EVEN, 0.75 * (b + 0.5 * a) * EVEN]


# TRLC-LINKS: REQ-SND-854
def two_delays():
    return [ms(5), -ms(20)]


# TRLC-LINKS: REQ-SND-854
def difference():
    """Three allpasses make a sound that has nothing to do with the first; it is added on the left and taken off the
    right, without its bass."""
    apart = 0.9 * 0.6 * hp2(160)
    for place in (131, 293, 577):
        apart = apart * blurred(place, 0.35 + 0.3 * 0.4)
    return gain(-1.0) * np.array([1 + apart, 1 - apart])


# TRLC-LINKS: REQ-SND-854
def widened():
    """A sound on the left alone: half of it is middle and half side, which gets wider and loses its bass; Balance -30
    turns the right down."""
    side = 0.5 * 1.5 * hp2(120)
    return [0.5 + side, 0.7 * (0.5 - side)]


# TRLC-LINKS: REQ-SND-854
def brightened():
    """No shift: only Bright, 6 dB above 2.2 kHz."""
    return lp1(2200) + gain(6) * (1 - lp1(2200))


WET = {"Mix": 100}
TABLE = {
    "filter/auto_wah": [answers(swept_wah, How(0.3, level=True), Speed=0.5, Spread=50, Resonance=60, **WET)],
    "filter/chord_resonator": [answers(strings, Chord=1, Decay=0.2, Mix=50)],
    "filter/comb_filter": [answers(comb, Feedback=-75, Note=12, Mix=50)],
    "filter/filter_bank": [answers(bank, How(5.05), Pattern=0, Speed=0.5, Depth=50, Soft=2, Spread=70, **WET)],
    "filter/ladder_filter": [answers(driven_ladder, Touch=0, Drive=10, **WET)],
    "filter/pedal_wah": [answers(pedal_wah, How(level=True), Pedal=75, Sharpness=30, **WET)],
    "filter/random_filter": [answers(kinds(k, (900, damping(0.85 * 0.65), 0)), How(level=True), Type=k, Range=0, **WET)
                             for k in range(3)],
    "filter/step_filter": [answers(stepped_ladder, Range=0, Low=500, **WET)],
    "filter/sweep_knob": [answers(nearly_closed, Sweep=-60), answers(half_open, Sweep=5)],
    "filter/touch_wah": [answers(kinds(k, (600, damping(0.85 * 0.6), 0)), How(level=True), Type=k, Range=0, Frequency=600, **WET)
                         for k in range(3)],
    # without a note the filter follows one of 200 Hz
    "filter/tracking_filter": [answers(kinds(k, (600, damping(0.95 * 0.65), 2.9 + 20 * math.log10(2.0))), Type=k, Touch=0, Harmonic=3, **WET)
                               for k in range(3)],
    "filter/twin_filter": [answers(window, How(level=True), Move=0, Width=2.5, **WET)],
    "filter/vowel_filter": [answers(between_ah_and_ee, How(near=MOVING, level=True), Vowel=75, Touch=0, **WET)],
    "pitch/capo": [answers(brightened, Shift=0, Bright=6)],
    "utility/band_splitter": [answers(parted, Low=-3, High=-6, Swap=1)],
    "utility/gain_pan": [answers(panned, How(sides=(1, 0)), Gain=-6, Pan=40, Invert=1),
                         answers(panned_mono, How(sides=(1, 0)), Pan=40, Mono=1)],
    "utility/input_blend": [answers(blended, Blend=100 / 3, Stereo=50, **{"Level A": -6, "Level B": 3, "Invert B": 1})],
    "utility/side_delay": [answers(two_delays, Left=5, Right=20, **{"Invert Rght": 1})],
    "utility/stereo_maker": [answers(difference)],
    "utility/stereo_tool": [answers(widened, How(sides=(1, 0)), Width=150, Balance=-30)],
}

if __name__ == "__main__":
    sys.exit(main(TABLE, sys.argv[1:]))
