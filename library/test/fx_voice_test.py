#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
"""The levels of the voices that an effect adds to a steady tone, against those that its design gives: every shifted
copy, sideband and harmonic, on both sides.

  python3 library/test/fx_voice_test.py [SOUND ...]"""
import math
import sys
from typing import NamedTuple

import numpy as np
from fx_rig import main
from fx_signal import FS
from fx_wave import bent, envelope_of, low

WRONG = 0.5  # dB: what a voice may be off its level
LEVEL = 0.1  # of the tone


# ---- what a filter leaves of a frequency ----

# TRLC-LINKS: REQ-SND-856
def warped(f, corner):
    return math.tan(math.pi * f / FS) / math.tan(math.pi * corner / FS)


# TRLC-LINKS: REQ-SND-856
def lp1(f, corner):
    return 1 / (1 + 1j * warped(f, corner))


# TRLC-LINKS: REQ-SND-856
def hp1(f, corner):
    return 1 - lp1(f, corner)


# TRLC-LINKS: REQ-SND-856
def lp2(f, corner, k=1 / 0.7071):
    s = 1j * warped(f, corner)
    return 1 / (1 + k * s + s * s)


# TRLC-LINKS: REQ-SND-856
def gain(decibels):
    return 10 ** (decibels / 20)


# ---- the comparison ----

# TRLC-LINKS: REQ-SND-856
def strength(y, f):
    """The height of the partial of a piece of sound at a frequency."""
    window = np.hanning(len(y))
    return 2 * abs((y * window) @ np.exp(-2j * np.pi * f / FS * np.arange(len(y)))) / window.sum()


# TRLC-LINKS: REQ-SND-856
class Tone(NamedTuple):
    """A steady tone, and the times between which its partials are measured."""
    hertz: float
    begin: float = 1.5
    end: float = 3.0

    # TRLC-LINKS: REQ-SND-856
    def wave(self):
        return LEVEL * np.sin(2 * np.pi * self.hertz / FS * np.arange(round(self.end * FS)))


# TRLC-LINKS: REQ-SND-856
def makes(tone, voices, values):
    """A check with a tone: `voices` gives for each partial its frequency and its height for a tone of height 1, one for
    both sides or (left, right), None for a side that is not judged."""
    # TRLC-LINKS: REQ-SND-856
    def check(rig):
        x = tone.wave().tolist()
        sides = np.array(rig.play([x, x], **values))[:, round(tone.begin * FS):]
        for at, height in voices.items():
            wants = height if isinstance(height, tuple) else (height,) * len(sides)
            for side, y, want in (z for z in zip(("left", "right"), sides, wants, strict=False) if z[2] is not None):
                off = 20 * math.log10(strength(y, at) / (LEVEL * abs(want)))
                yield abs(off) < WRONG, f"{at:.0f} Hz of a tone of {tone.hertz} Hz is {off:+.1f} dB off its level, {side}, with {values}"
    return check


# TRLC-LINKS: REQ-SND-856
def sings(hertz, voices, **values):
    return makes(Tone(hertz), voices, values)


# TRLC-LINKS: REQ-SND-856
def up(f, semitones):
    return f * 2 ** (semitones / 12)


# ---- shifters ----

# TRLC-LINKS: REQ-SND-856
def two_voices():
    """Each voice at its interval and level, to its side by Spread."""
    f, level = 220, gain(-1.4)
    first, second = (level * share * abs(lp2(up(f, st), 6000)) for share, st in ((0.6, 7), (0.8, -12)))
    return sings(f, {f: 0.7 * level, up(f, 7): (1.5 * first, 0.5 * first), up(f, -12): (0.5 * second, 1.5 * second)},
                 **{"Shift 1": 7, "Shift 2": -12, "Fine 1": 0, "Fine 2": 0, "Level 1": 60, "Level 2": 80, "Direct": 70, "Spread": 50, "Tone": 6})


# TRLC-LINKS: REQ-SND-856
def pulled_apart():
    """One copy lower on the left, one higher on the right; Spread 60 leaves 0.4 of the mean, 1.2 times it, on both."""
    f, level = 440, 1.15 * gain(1.0)
    lower, higher = up(f, -0.4), up(f, 0.4)
    first, second = (level * abs(lp2(at, 8000)) for at in (lower, higher))
    near, far = 0.6 + 0.4 * 0.6, 0.4 * 0.6
    return sings(f, {lower: (near * first, far * first), higher: (far * second, near * second)}, Detune=40, Mix=100, Spread=60, Tone=8)


# TRLC-LINKS: REQ-SND-856
def octaves():
    f, level = 220, gain(-1.9)
    voices = {2 * f: 0.5, f / 2: 1.1 * 0.6, f / 4: 1.2 * 0.7}
    return sings(f, {f: 0.3 * level, **{at: level * share * abs(lp2(at, 3000)) for at, share in voices.items()}},
                 **{"Up": 50, "Down": 60, "Down 2": 70, "Direct": 30, "Tone": 3})


# TRLC-LINKS: REQ-SND-856
def pressed():
    """Half way from Heel to Toe."""
    f, at = 330, up(330, 5)
    return sings(f, {at: abs(lp2(at, 4000))}, Pedal=50, Heel=-2, Toe=12, Tone=4)


# TRLC-LINKS: REQ-SND-856
def in_the_scale():
    """The third and the fifth above A in A minor."""
    f, level = 220, gain(-0.5)
    third, fifth = 0.9 * 0.6 * level, 0.9 * 0.5 * level
    return sings(f, {f: 0.4 * level, up(f, 3): (1.4 * third, 0.6 * third), up(f, 7): (0.6 * fifth, 1.4 * fifth)},
                 **{"Level 1": 60, "Level 2": 50, "Direct": 40, "Spread": 40})


# TRLC-LINKS: REQ-SND-856
def second_step():
    f, at = 220, up(220, 7)
    return makes(Tone(f, 2.5, 3.9), {at: gain(1.0) * abs(lp2(at, 5000))}, {"Speed": 0.5, "Pattern": 1, "Mix": 100, "Tone": 5})


# TRLC-LINKS: REQ-SND-856
def paired():
    """A low string gets its octave, a high one its unison; both a little sharp, with more treble by Bright."""
    level, shine = gain(-1.5), gain(-3 + 9 * 0.8)
    octave, unison = up(150, 12.25), up(600, 0.25)
    # TRLC-LINKS: REQ-SND-856
    def shelf(f):
        return lp1(f, 3000) + shine * hp1(f, 3000)
    first = level * 1.5 * 0.5 * abs(lp2(150, 300) * hp1(octave, 150) * lp2(octave, 1200) * shelf(octave))
    second = level * 0.8 * abs((1 - lp2(600, 300)) * shelf(unison))
    return [sings(150, {octave: (0.75 * first, first)}, Octave=50, Unison=0, Tuning=25, Split=300, Bright=80),
            sings(600, {unison: (0.75 * second, second)}, Octave=0, Unison=80, Tuning=25, Split=300, Bright=80)]


# ---- sidebands ----

# TRLC-LINKS: REQ-SND-856
def climbing(opposite):
    """Each pass of the loop moves the tone by Shift again and takes what Feedback and the low-pass leave; with
    Opposite the right side hears each pass moved the other way."""
    f, shift, back = 1000, 150, 0.6
    passes = [gain(1.0) * (1 - 0.5 * back) * (back ** k) * math.prod(abs(lp1(f + shift * i, 9000)) for i in range(1, k + 1)) for k in range(3)]
    voices = {f + shift * (k + 1): level for k, level in enumerate(passes)}
    if opposite:
        voices = {f + shift: (passes[0], passes[2]), f - shift: (None, passes[0]), f: (None, passes[1])}
    return sings(f, voices, Shift=shift, Fine=0, Feedback=60, Delay=10, Mix=100, Opposite=int(opposite))


# ---- voices that follow a note ----

# TRLC-LINKS: REQ-SND-856
def of_a_wave(wave, f, places):
    """{frequency: height for a tone of height 1} of a wave that a tone of LEVEL gives, at multiples of f."""
    late = wave[round(1.5 * FS):]
    return {f * k: strength(late, f * k) / LEVEL for k in places}


# TRLC-LINKS: REQ-SND-856
def steady(f):
    return LEVEL * np.sin(2 * np.pi * f / FS * np.arange(3 * FS))


# TRLC-LINKS: REQ-SND-856
def synth():
    """Two saws or squares, as loud as the playing, through a low-pass with a peak."""
    f, k, level = 220, 1.4 - 1.15 * 0.5, gain(-3.0) * 1.3 * 2 * np.mean(envelope_of(steady(220), 2, 90)[2 * FS:]) / LEVEL
    saw = {f * n: level * 2 / (math.pi * n) * abs(lp2(f * n, 900, k)) for n in (1, 2, 3, 5)}
    square = {f / 2 * n: level * 2 / (math.pi * n) * abs(lp2(f / 2 * n, 900, k)) for n in (1, 3, 5)}
    plain = {"Detune": 0, "Filter": 900, "Touch": 0, "Resonance": 50, "Mix": 100}
    return [sings(f, saw, Wave=0, Octave=0, **plain), sings(f, square, Wave=100, Octave=-1, **plain)]


# TRLC-LINKS: REQ-SND-856
def singing():
    """An overtone of the note, bent by Grit, as loud as the note was 30 ms after its start."""
    f, grit = 220, 1 + 5 * 0.6
    loud = envelope_of(steady(f), 2, 90)[1440] / LEVEL
    wave = LEVEL * loud * 0.48 * 0.5 * gain(-1.0) * bent(grit * np.sin(2 * np.pi * 3 * f / FS * np.arange(3 * FS))) / bent(grit)
    return sings(f, of_a_wave(wave, 3 * f, (1, 3)), Feedback=50, Harmonic=3, Rise=50, Direct=0, Vibrato=0, Grit=60)


# TRLC-LINKS: REQ-SND-856
def flipped():
    """The string's own wave turned round at every second cycle, and that at every fourth, half a cycle later."""
    f, n = 220, np.arange(3 * FS)
    y = LEVEL * abs(hp1(f, 30) * lp2(f, 1.3 * f)) * np.sin(2 * np.pi * f / FS * n)
    half, quarter = (low(np.where((f / FS * n - after) / every % 1 < 0.5, 1.0, -1.0), 1800) for every, after in ((2, 0), (4, 0.5)))
    below = 1.4 * 0.5 * 1.8 * y * half
    lowest = 1.4 * 0.6 * 2.0 * y * half * quarter
    heights = {**of_a_wave(below, f / 2, (1,)), **of_a_wave(lowest, f / 4, (1,))}
    return sings(f, {at: height * abs(lp2(at, 800) * hp1(at, 25)) for at, height in heights.items()},
                 **{"Octave 1": 50, "Octave 2": 60, "Direct": 0, "Tone": 800, "Shape": 0})


# TRLC-LINKS: REQ-SND-856
def generated():
    """The harmonics of a triangle and of a saw of the height that Level says."""
    f, level = 440, gain(-12) / LEVEL
    waves = {0: {1: 1.0}, 1: {k: 8 / (math.pi * k) ** 2 for k in (1, 3, 5)}, 2: {k: 2 / (math.pi * k) for k in (1, 2, 3, 6)}}
    return [sings(at, {at * k: level * height for k, height in partials.items()}, Wave=wave, Frequency=at, Level=-12)
            for at in (f, 870, 1800) for wave, partials in waves.items()]


TABLE = {
    "modulation/frequency_shifter": [climbing(False), climbing(True)],
    "pitch/analog_octaver": [flipped()],
    "pitch/detune": [pulled_apart()],
    "pitch/dual_shifter": [two_voices()],
    "pitch/feedback_sustainer": [singing()],
    "pitch/follow_synth": synth(),
    "pitch/octave_stack": [octaves()],
    "pitch/pitch_pedal": [pressed()],
    "pitch/scale_harmony": [in_the_scale()],
    "pitch/step_shifter": [second_step()],
    "pitch/twelve_string": paired(),
    "utility/tone_generator": generated(),
}

if __name__ == "__main__":
    sys.exit(main(TABLE, sys.argv[1:]))
