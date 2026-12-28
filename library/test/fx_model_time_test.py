#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
"""The responses of the delays and of the reflections of a room against their designs (fx_model.py).

  python3 library/test/fx_model_time_test.py [SOUND ...]"""
import math
import sys

import numpy as np
from fx_model import (
    How,
    answers,
    blurred,
    colour,
    gain,
    hp1,
    late,
    looped,
    lp1,
    lp2,
    s_of,
    second,
    sine,
    slope,
)
from fx_rig import main

SHORT = {"Time": 100, "Feedback": 30, "Mix": 50}  # Mix 50: the direct sound and the repeats, both in full
LINE = 4800


# TRLC-LINKS: REQ-SND-854
def repeats(one, share=0.3, trim=0):
    """The direct sound and its repeats: `one` is a pass through the line, `share` of which goes round again."""
    return 1 + gain(trim) * looped(one, share * one)


# TRLC-LINKS: REQ-SND-854
def chips():
    """The clock of the chips limits the treble: 0.33 of it, 2048 steps in the time of a repeat."""
    cut = 0.33 * 2048000 / 100 * (0.45 + 0.8 * 0.5)
    return repeats(slope(0.08) * lp2(cut, 0.75) * late(LINE) * lp2(cut, 0.6) * hp1(60))


# TRLC-LINKS: REQ-SND-854
def waiting_chorus():
    return repeats(late(LINE + 8) * colour(6000, 90))


# TRLC-LINKS: REQ-SND-854
def narrowed():
    """What is on the left alone comes back with half of its width: 0.75 there and 0.25 on the right."""
    one = late(LINE) * colour(9000, 60)
    back = looped(one, 0.3 * one)
    return [1 + 0.75 * back, 0.25 * back]


# TRLC-LINKS: REQ-SND-854
def two_lines():
    """The right line is 3/4 as long; Cross gives each a fifth of the other's repeats for its own, Balance 70 leaves
    0.6 of the left one."""
    left, right = late(LINE) * colour(7000, 80), late(0.75 * LINE) * colour(7000, 80)
    own, other = 0.3 * 0.8 * late(1), 0.3 * 0.2 * late(1)
    whole = (1 - own * left) * (1 - own * right) - other * other * left * right
    a = left * (1 - own * right + other * right) / whole
    b = right * (1 - own * left + other * left) / whole
    return [1 + 0.6 * a, 1 + b]


# TRLC-LINKS: REQ-SND-854
def filtered(kind):
    """A filter in the loop, sharper with Resonance; low-pass and high-pass are taken down so that the loop does not
    whistle, the band has 0 dB at its top."""
    k = 1.41 - 1.05 * 0.45
    part = second(900, k)[kind] * (k if kind == 1 else min(1, 0.95 * k))
    return repeats(late(LINE) * part * hp1(40), trim=1.0)


# TRLC-LINKS: REQ-SND-854
def below():
    return filtered(0)


# TRLC-LINKS: REQ-SND-854
def around():
    return filtered(1)


# TRLC-LINKS: REQ-SND-854
def above():
    return filtered(2)


# TRLC-LINKS: REQ-SND-854
def plain_grains():
    """Plain 100 leaves the repeats without grains; the right side hears them 700 samples later."""
    one = late(LINE) * lp1(6000)
    back = looped(one, 0.3 * one)
    return [1 + back, 1 + back * late(700)]


# TRLC-LINKS: REQ-SND-854
def open_loop():
    return repeats(late(LINE) * colour(8000, 40), trim=-1.0)


# TRLC-LINKS: REQ-SND-854
def to_and_fro():
    """Swing 30 makes the way to the left 0.2 longer and the one to the right as much shorter; Width 50."""
    longer = 0.66 * 0.3
    a = late(round(LINE * (1 + longer))) * colour(6000, 90)
    b = a * late(round(LINE * (1 - longer)))
    a, b = looped(a, 0.3 * b), looped(b, 0.3 * b)
    middle = 0.6 * (a + b)
    return [1 + 0.5 * (middle + a), 1 + 0.5 * (middle + b)]


# TRLC-LINKS: REQ-SND-854
def unshifted():
    return repeats(late(LINE) * colour(6000, 120))


# TRLC-LINKS: REQ-SND-854
def pulsed_repeat():
    """One pulse in 300 ms, which the bend of a round pulse and a low-pass at 90 Hz round off; Pan 100 turns it round
    on the right."""
    swing = sine((0.5 + 0.3 - 1 / (2 * math.pi * 90)) / 0.3)
    swing = swing * (27 + swing ** 2) / (27 + 9 * swing ** 2)
    one = gain(1.0) * late(3 * LINE) * colour(6000, 80)
    return [1 + one * (1 - 0.8 * (0.5 - 0.5 * way * swing)) for way in (1, -1)]


# TRLC-LINKS: REQ-SND-854
def figure(shape):
    """Four taps: with Shape 0 even, below it falling and above it rising in steps of the same size; taps on
    alternating sides at Spread 50."""
    fall, grow = 0.28 * min(0, shape), 0.28 * max(0, shape)
    flat, rise = 0.62 * (1 - 3 * grow), 0.62 * (fall + grow)
    d = [late(2 * LINE * p) for p in (0.1875, 0.375, 0.5, 1)]
    middle = sum((flat + i * rise) * tap for i, tap in enumerate(d))
    side = 0.5 * sum((flat + i * rise) * out * tap for i, (out, tap) in enumerate(zip((1, -1, 0.5, -0.5), d, strict=True)))
    return 1 + lp1(7000) * hp1(60) * np.array([middle + side, middle - side])


# TRLC-LINKS: REQ-SND-854
def falling():
    return figure(-1)


# TRLC-LINKS: REQ-SND-854
def growing():
    return figure(1)


# TRLC-LINKS: REQ-SND-854
def smeared():
    """Three allpasses in each line, which together hold a sound for 1625 samples; the line is that much shorter."""
    def side(places):
        one = late(LINE - 1625) * colour(5000, 100)
        for place in places:
            one = one * blurred(place, 0.7 * 0.65)
        return repeats(one)
    return [side((241, 557, 811)), side((263, 523, 857))]


# TRLC-LINKS: REQ-SND-854
def tape():
    """Age 40 % of the way from 9.5 kHz to 0.22 of it; the bump of the heads is taken off the feedback again."""
    a, s = gain(3), s_of(95)
    bump = 1 + (a - 1) * s / (0.9 * math.sqrt(a) * (1 + s * s) + s)
    one = slope(0.08) * late(LINE) * lp2(9500 * 0.22 ** 0.4) * bump * hp1(45)
    return repeats(one, 0.3 * gain(-0.95 * 3))


# TRLC-LINKS: REQ-SND-854
def three_heads():
    """All heads: the feedback is shared among them, the first and the last lean to the sides."""
    into = slope(0.08) * lp2(4500) * hp1(70)
    first, second_, third = (into * late(k * LINE / 2) for k in (1, 2, 3))
    whole = 1 - 0.1 * late(1) * (first + second_ + third)
    middle, side = first + second_ + third, 0.5 * (first - third)
    return 1 + 0.7 * gain(-2.0) * np.array([middle + side, middle - side]) / whole


# TRLC-LINKS: REQ-SND-854
def reflections():
    """Eight reflections for each side, alternately upright and inverted, two short allpasses that blur them, and half of
    the width."""
    strengths = (0.55, 0.44, 0.35, 0.28, 0.23, 0.18, 0.144, 0.115)
    def side(places, blurs):
        heard = sum(g * (-1) ** i * late(int(0.7 * at + 0.005)) for i, (g, at) in enumerate(zip(strengths, places, strict=True)))
        for place in blurs:
            heard = heard * blurred(place, 0.68 * 0.6)
        return heard * hp1(120) * lp2(2500 * 5.5 ** 0.55)
    left = side((149, 317, 563, 743, 1069, 1409, 1867, 2389), (83, 197))
    right = side((191, 283, 499, 829, 997, 1523, 1759, 2503), (97, 181))
    return [1 + 0.75 * left + 0.25 * right, 1 + 0.25 * left + 0.75 * right]


STILL = {"Wow Flutter": 0, "Drive": 0}
TABLE = {
    "delay/bucket_delay": [answers(chips, Mod=0, Grit=0, **SHORT)],
    "delay/chorus_delay": [answers(waiting_chorus, Depth=0, **SHORT)],
    "delay/digital_delay": [answers(narrowed, How(sides=(1, 0)), Width=50, **SHORT)],
    "delay/dual_delay": [answers(two_lines, Cross=20, Balance=70, **SHORT)],
    "delay/filter_delay": [answers(below, Type=0, Sweep=0, **SHORT), answers(around, Type=1, Sweep=0, **SHORT),
                           answers(above, Type=2, Sweep=0, **SHORT)],
    "delay/glass_grains": [answers(plain_grains, Plain=100, **SHORT)],
    "delay/hold_delay": [answers(open_loop, **SHORT)],
    "delay/ping_pong_delay": [answers(to_and_fro, Swing=30, Width=50, **SHORT)],
    "delay/pitch_delay": [answers(unshifted, Interval=0, **SHORT)],
    "delay/pulse_delay": [answers(pulsed_repeat, Time=300, Feedback=0, Mix=50, Pulse=80, Pulses=1, Pan=100, Soft=100)],
    "delay/rhythm_taps": [answers(falling, Time=200, Feedback=0, Mix=50, Shape=-100, Spread=50),
                          answers(growing, Time=200, Feedback=0, Mix=50, Shape=100, Spread=50)],
    "delay/smear_delay": [answers(smeared, Mod=0, **SHORT)],
    "delay/tape_echo": [answers(tape, Bump=3, **STILL, **SHORT)],
    "delay/three_head_echo": [answers(three_heads, Time=50, Feedback=30, Mix=50, Heads=7, **STILL)],
    "reverb/ambience": [answers(reflections, Width=50, Mix=50)],
}

if __name__ == "__main__":
    sys.exit(main(TABLE, sys.argv[1:]))
