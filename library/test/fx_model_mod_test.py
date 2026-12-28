#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
"""The responses of the modulation effects against their designs (fx_model.py).

  python3 library/test/fx_model_mod_test.py [SOUND ...]"""
import math
import sys

import numpy as np
from fx_model import (
    EVEN,
    MOVING,
    How,
    answers,
    follow,
    gain,
    hp1,
    late,
    looped,
    lp1,
    lp2,
    mixed,
    moving,
    ms,
    second,
    sine,
    slope,
    triangle,
    turned,
)
from fx_rig import main

# ---- modulation: at Speed 0.5 a sweep hardly moves during a click, and after 0.5 s it is a quarter of a cycle on its way ----

HALF = {"Speed": 0.5, "Mix": 50}


# TRLC-LINKS: REQ-SND-854
def chorus():
    """Delay ms and up to 3.4 ms of travel more, a triangle, the right side a quarter of a cycle ahead at Spread 100."""
    return mixed([moving(lambda t, out=out: 7 + 3.4 * (1 + triangle(0.5 * t + out)), 0.5) * lp2(9000) for out in (0, 0.25)], 1.5, 2.2)


# TRLC-LINKS: REQ-SND-854
def bucket_chorus():
    """250 samples, less when the clock runs faster, by up to 0.55 of it; two filters around the chip."""
    chip = lp2(2500 * 4.5 ** 0.6, 0.8) * lp2(2500 * 4.5 ** 0.6, 0.6) * hp1(40)
    lag = 1 / (2 * math.pi * 20)  # the clock follows its sweep through a low-pass at 20 Hz
    return mixed([chip * moving(lambda t, out=out: 250 / 48 / (1 + 0.275 * triangle(0.5 * (t - lag) + out)), 0.7)
                  for out in (0, 0.25)], 2.0, 2.1)


# TRLC-LINKS: REQ-SND-854
def flanger():
    """Manual times up to 3.6 octaves, and the same line in the loop, where Damp takes treble."""
    def side(turns):
        line = late(48 * 2 ** (3.6 * 0.5 * (0.5 + 0.5 * triangle(turns))))
        return line / (1 - 0.5 * line * lp1(16000 * 0.06 ** 0.2))
    return mixed([side(0.05), side(0.25)], 1.0, 2.1)


# TRLC-LINKS: REQ-SND-854
def drift_at_rest():
    return mixed(ms(6) * lp2(7000), 1.0, 2.4)


# TRLC-LINKS: REQ-SND-854
def eight_voices():
    """1.55 ms from voice to voice at Size 100, each with a rate and a place in its cycle of its own, on alternating
    sides, further out from one to the next."""
    left = right = 0
    for i in range(8):
        voice = 0.42 * moving(lambda t, i=i: 3 + 1.55 * i + 1.1 * (1 + sine(0.5 * t * (0.72 + 0.083 * i) + i / 8)), 0.5)
        out = (0.25 + 0.1 * i) * (-1) ** i
        left, right = left + voice * (1 + out), right + voice * (1 - out)
    return mixed([left * lp2(9000), right * lp2(9000)], 1.0, 0)


# TRLC-LINKS: REQ-SND-854
def four_stages(resonance):
    """Four stages from 170 Hz up, 3.6 octaves at Depth 100; Resonant feeds 0.55 back."""
    lag = 0.5 / (2 * math.pi * 20)
    stages = turned(170 * 2 ** (3.6 * 0.8 * (0.5 + 0.5 * triangle(0.25 - lag)))) ** 4
    return mixed(looped(stages, resonance * stages), 2.5, 2.2)


# TRLC-LINKS: REQ-SND-854
def plain_stages():
    return four_stages(0)


# TRLC-LINKS: REQ-SND-854
def resonant_stages():
    return four_stages(0.55)


# TRLC-LINKS: REQ-SND-854
def twelve_stages():
    """Center times 2.5 octaves at Depth 100 to each side; what Feedback adds is taken back before the loop."""
    lag = 0.5 / (2 * math.pi * 15)
    def side(turns):
        run = turned(900 * 2 ** (2.5 * 0.5 * sine(turns - lag))) ** 12
        return (1 - 0.55 * 0.35) * looped(run, 0.35 * run)
    return mixed([side(0.25), side(0.4)], 1.5, 4.1)


# TRLC-LINKS: REQ-SND-854
def touched_stages():
    run = turned(220) ** 4
    return mixed((1 - 0.5 * 0.35) * looped(run, 0.35 * run), 2.0, 4.1)


# TRLC-LINKS: REQ-SND-854
def touched_line():
    """5 ms at rest, 0.65 of it fed back without the treble above 9 kHz."""
    return mixed(ms(5) / (1 - 0.65 * ms(5) * lp1(9000)), 1.0, 2.9)


# TRLC-LINKS: REQ-SND-854
def barber_notches():
    """Three notches a third of five octaves apart, those of the right side half of that further; each fades at the
    ends of its way."""
    k = 2 * 0.45 + 0.05
    def side(out):
        whole = 1
        for i in range(3):
            place = (0.1 * 0.5 / 5 + out + i / 3) % 1
            fade = 4 * place * (1 - place)
            whole = whole * (1 - 0.95 * fade * (2 - fade) * k * second(110 * 2 ** (5 * place), k)[1])
        return whole
    return gain(5.4) * np.array([side(0), side(1 / 6)])


# TRLC-LINKS: REQ-SND-854
def lamp_cells():
    """The four stages of a lamp phaser half lit: the light, with the fall of a cell's resistance as its power 1.5, sets
    the corner that each capacitor gives."""
    light = 0.5 ** 2 * (1.4 + 0.6 * 0.5)
    conduct = 4e-6 + 1.9e-4 * light ** 1.5
    run = slope(0.08) * hp1(12) * (0.9 + 0.2 * light)
    for farad in (15e-9, 220e-9, 470e-12, 4.7e-9):
        run = run * turned(min(11000, conduct / (2 * math.pi * farad)))
    return np.array([1.26 * run, 1.21 * run])


# TRLC-LINKS: REQ-SND-854
def lamp_half_lit():
    return mixed(lamp_cells(), 0, 3.2)


# TRLC-LINKS: REQ-SND-854
def lamp_alone():
    return 0.6 * lamp_cells()


# TRLC-LINKS: REQ-SND-854
def pulsing_halves():
    """The two bands of a harmonic tremolo go down in turn, the right side as far on as Spread says."""
    low = lp1(650)
    def side(turns):
        up = 0.5 + 0.5 * sine(turns)
        return gain(3.6) * (low * (1 - 0.8 * up) + (1 - low) * (1 - 0.8 * (1 - up)))
    return [side(0.15), side(0.4)]


# TRLC-LINKS: REQ-SND-854
def biased():
    """The bias rests in the quiet part: a place u of the sine is u (0.55 + 0.45 u) of the way. Quiet is also dark."""
    u = 0.5 + 0.5 * sine(0.55)
    dip = 0.65 * (1 - u * (0.55 + 0.45 * u))
    return gain(2.5) * (1 - 0.93 * dip) * follow(1 - 0.62 * dip)


# TRLC-LINKS: REQ-SND-854
def lit():
    """The lamp of an optical tremolo at the start of its sine, half on: the cell's curve makes that 0.65 of the way."""
    return gain(5.5) * (1 - 0.75 * 0.5 * (1.6 - 0.6 * 0.5)) * EVEN


# TRLC-LINKS: REQ-SND-854
def closed_step():
    return gain(3.0) * (1 - 0.6) * EVEN


# TRLC-LINKS: REQ-SND-854
def open_step_on_a_side():
    """Pan 50: an even step is half as loud on the right."""
    return gain(3.0) * np.array([EVEN, 0.5 * EVEN])


# TRLC-LINKS: REQ-SND-854
def on_its_way():
    """A pan on its way to one side by the law of sine and cosine; the ear that it leaves hears it later."""
    def ear(place):
        return late(2 + 15 * 0.5 * (1 - place)) * math.sqrt(2) * math.sin(math.pi / 4 * (1 + place))
    place = sine(0.1 - 0.5 / (2 * math.pi * 30))
    return [ear(-place), ear(place)]


# TRLC-LINKS: REQ-SND-854
def pulsed():
    return gain(3.5) * (1 - 0.6 * (0.5 + 0.5 * sine(0.1))) * EVEN


# TRLC-LINKS: REQ-SND-854
def counter_lines():
    """Two lines that move against each other around 7.5 ms, each fed across inverted."""
    lag = 1 / (2 * math.pi * 8)
    a, b = (lp2(10000) * hp1(200) * moving(lambda t, side=side: 7.5 + side * 0.7 * triangle(0.25 * (t - lag)), 1.5)
            for side in (1, -1))
    return (1 - 0.28 * 0.55) * (1 + 0.55 * np.array([a - 0.7 * b, b - 0.7 * a]))


# TRLC-LINKS: REQ-SND-854
def ensemble():
    """Three lines a third of a cycle apart, each with a slow and a fast sweep; the third is on both sides."""
    a, b, c = (moving(lambda t, i=i: 5 + 0.96 * sine(0.6 * t + i / 3) + 0.099 * sine(3 * t + i / 3), 0.5) for i in range(3))
    return mixed(0.75 * lp2(8000) * np.array([a + 0.7 * c, b + 0.7 * c]), 1.5, 1.9)


# TRLC-LINKS: REQ-SND-854
def two_machines():
    """The copy sways around the direct sound, which waits for it, the right side 0.06 of a cycle ahead."""
    return gain(3.3) * 0.5 * np.array([ms(2.55) + moving(lambda t, out=out: 2.55 + 0.5 + 2.5 * sine(0.1 * t + out), 0.5) for out in (0, 0.06)])


# TRLC-LINKS: REQ-SND-854
def crossed_machines():
    """With the copy ahead of it, the direct sound waits that much longer; Invert turns the copy round."""
    return gain(3.3) * 0.5 * (ms(0.55) - ms(0.05))


# TRLC-LINKS: REQ-SND-854
def scanned(line, chorus):
    """Taps 6 samples apart, read in a straight line between two of them, darker from tap to tap."""
    place = 8 * line / 3 * (0.5 + 0.5 * triangle(0.25))
    tap = int(place)
    read = (1 - place + tap) * late(6 * tap) + (place - tap) * late(6 * tap + 6)
    scan = slope(0.08) * hp1(20) * lp2(8000) * read * follow(1 / (1 + 0.35 * place))
    return gain(-0.8) * (0.7 + 0.7 * scan if chorus else scan)


# TRLC-LINKS: REQ-SND-854
def second_vibrato():
    return scanned(2, chorus=False)


# TRLC-LINKS: REQ-SND-854
def third_chorus():
    return scanned(3, chorus=True)


# TRLC-LINKS: REQ-SND-854
def two_players():
    """At Loose 0 and Tuning 0 both copies come 12 ms and 4 samples late, one on each side."""
    return mixed(2 * late(580) * lp2(7000), -2.4, 1.3)


# TRLC-LINKS: REQ-SND-854
def still_rotor():
    """Both rotors stand across the left microphone, and 0.35 of a turn further to the right one, which at Mic Spread 70
    they face more: there the horn is louder, brighter and nearer. The drum plays below 800 Hz, the horn above."""
    low, _, high = second(800, 1.4142)
    near = 1 - 0.7 * 0.4
    def side(facing):
        rim = lp1(1800)
        horn = (rim + (0.6 + 0.55 * near * facing) * (1 - rim)) * (1 + 0.55 * near * facing) * late(24 - 19 * facing)
        drum = (1 + 0.4 * near * facing) * late(30 - 10 * facing)
        return gain(-2.5) * slope(0.1) * hp1(20) * (1.3 * low * drum + 1.4 * high * lp2(7500) * horn)
    return [side(0), side(sine(0.35))]


MODULATION = {
    "auto_pan": [answers(on_its_way, How(0.2), Speed=0.5, Depth=100, Doppler=50)],
    "barber_phaser": [answers(barber_notches, How(0.5), Speed=0.1)],
    "bias_tremolo": [answers(biased, How(1.1), Speed=0.5, Grit=0)],
    "bucket_chorus": [answers(bucket_chorus, How(0.7), Drive=0, **HALF)],
    "classic_chorus": [answers(chorus, How(0.5), Depth=100, **HALF)],
    "classic_flanger": [answers(flanger, How(0.5, near=MOVING), Speed=0.1, Depth=50, Manual=1, Feedback=50, Mix=50)],
    "drift_chorus": [answers(drift_at_rest, Depth=0, Flutter=0, Mix=50)],
    "eight_voice_chorus": [answers(eight_voices, How(0.5, near=MOVING), Depth=50, Size=100, **HALF)],
    "four_stage_phaser": [answers(plain_stages, How(0.5), Warmth=0, **HALF),
                          answers(resonant_stages, How(0.5, near=MOVING), Warmth=0, Resonant=1, **HALF)],
    "harmonic_tremolo": [answers(pulsing_halves, How(0.3), Speed=0.5, Spread=50)],
    "lamp_phaser": [answers(lamp_half_lit, Depth=0, Drive=0, Mix=50), answers(lamp_alone, Depth=0, Drive=0, Vibrato=1)],
    "loose_doubler": [answers(two_players, Loose=0, Tuning=0, Mix=50)],
    "optical_tremolo": [answers(lit, How(2.0), Speed=0.5, Shape=0, **{"Cell Lag": 5})],
    "pattern_tremolo": [answers(closed_step, How(0.75), Pattern=0, Speed=0.5, Depth=60, Pan=0),
                        answers(open_step_on_a_side, How(2.2), Pattern=6, Speed=0.5, Pan=50, Length=100)],
    "rotary_speaker": [answers(still_rotor, How(0.5), Rotor=2, Drive=0)],
    "scanner_vibrato": [answers(second_vibrato, How(0.625), Speed=2, Mode=2, Drive=0), answers(third_chorus, How(0.625), Speed=2, Mode=5, Drive=0)],
    "stage_phaser": [answers(twelve_stages, How(0.5, near=MOVING), Depth=50, **HALF)],
    "still_chorus": [answers(counter_lines, How(1.5), Mode=1, Mix=55)],
    "string_ensemble": [answers(ensemble, How(0.5, near=MOVING), Mix=50, **{"Slow Rate": 0.6, "Fast Rate": 3})],
    "tape_flanger": [answers(two_machines, How(0.5, near=MOVING), Speed=0.1, Offset=0.5, Wow=0, Mix=50),
                     answers(crossed_machines, How(0.5), Depth=0, Offset=-0.5, Invert=1, Wow=0, Mix=50)],
    "touch_flanger": [answers(touched_line, Range=0, Mix=50)],
    "touch_phaser": [answers(touched_stages, Range=0, Mix=50)],
    "touch_tremolo": [answers(pulsed, How(0.2), Speed=0.5, **{"Touch Speed": 0, "Touch Depth": 0})],
}

TABLE = {f"modulation/{name}": checks for name, checks in MODULATION.items()}

if __name__ == "__main__":
    sys.exit(main(TABLE, sys.argv[1:]))
