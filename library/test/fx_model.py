# SPDX-License-Identifier: GPL-3.0-or-later
# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
"""The response of an effect against the one that its design gives, reckoned with complex numbers: what the
fx_model_*_test.py files share.

An effect that stands still, or moves slowly, answers a short click with the sum of what its delays and filters do. The
designs below say that sum: which delay a knob gives, which corner, which share of each voice. A part that is left out,
turned round or set to another value moves the response away from the design, and `off` says how far."""
import math
from typing import NamedTuple

import numpy as np
from fx_signal import FS

CLICK = 0.02  # soft: what bends loud sounds leaves it alone
LISTEN = 0.8  # s from the click on
FADE = 9.0  # 1/s: what comes later counts less, by 60 dB at the end, in the sound and in the design alike
NEAR = -36  # dB: what a response may differ from its design, against the design
MOVING = -30  # the same where a sweep moves on while the click passes
F = np.geomspace(70, 9000, 90)
W = (2j * math.pi * F + FADE) / FS
EVEN = np.ones(len(F))


# TRLC-LINKS: REQ-SND-854
class How(NamedTuple):
    """How a sound is asked for its response, and how strictly."""
    at: float = 0.5  # s: when the click comes
    sides: tuple = (1, 1)  # how high it is on each side
    level: bool = False  # leave out how loud the response is, for a sound that evens its loudness out
    near: float = NEAR


AT_REST = How()


# ---- filters and delays, as numbers for each frequency of F ----

# TRLC-LINKS: REQ-SND-854
def late(samples):
    return np.exp(-W * samples)


# TRLC-LINKS: REQ-SND-854
def between(samples):
    """A delay between two samples, read in a straight line from one to the next: a little of the treble goes."""
    whole = int(samples)
    return (1 - samples + whole) * late(whole) + (samples - whole) * late(whole + 1)


# TRLC-LINKS: REQ-SND-854
def ms(time):
    return late(time * FS / 1000)


# TRLC-LINKS: REQ-SND-854
def s_of(corner):
    """The frequency of an analog filter with this corner, for a digital one that is warped to it."""
    return (1 - late(1)) / (1 + late(1)) / math.tan(math.pi * min(corner, 0.45 * FS) / FS)


# TRLC-LINKS: REQ-SND-854
def lp1(corner):
    return 1 / (1 + s_of(corner))


# TRLC-LINKS: REQ-SND-854
def hp1(corner):
    return 1 - lp1(corner)


# TRLC-LINKS: REQ-SND-854
def second(corner, k):
    """The low-pass, the band (1/k high) and the high-pass of a filter of second order with damping k."""
    s = s_of(corner)
    whole = 1 + k * s + s * s
    return 1 / whole, s / whole, s * s / whole


# TRLC-LINKS: REQ-SND-854
def lp2(corner, q=0.7071):
    return second(corner, 1 / q)[0]


# TRLC-LINKS: REQ-SND-854
def hp2(corner):
    return second(corner, 1 / 0.7071)[2]


# TRLC-LINKS: REQ-SND-854
def follow(share):
    """A one-pole that goes this share of the way at each sample."""
    return share / (1 - (1 - share) * late(1))


# TRLC-LINKS: REQ-SND-854
def turned(corner):
    """A stage of a phaser: nothing but phase, a quarter of a cycle late at its corner."""
    s = s_of(corner)
    return (1 - s) / (1 + s)


# TRLC-LINKS: REQ-SND-854
def blurred(samples, g):
    """An allpass of M. R. Schroeder."""
    return (g + late(samples)) / (1 + g * late(samples))


# TRLC-LINKS: REQ-SND-854
def colour(high, low):
    return lp1(high) * hp1(low)


# TRLC-LINKS: REQ-SND-854
def looped(forward, back):
    """What goes round in a loop, one sample late: back is what a pass gives back to the start."""
    return forward / (1 - late(1) * back)


# TRLC-LINKS: REQ-SND-854
def slope(rest):
    """How much a stage that bends loud sounds passes of a soft one: the slope of its curve c (27 + c^2) / (27 + 9 c^2)
    at the place where it rests."""
    low, high = (c * (27 + c * c) / (27 + 9 * c * c) for c in (rest - 1e-4, rest + 1e-4))
    return (high - low) / 2e-4


# ---- movements ----

# TRLC-LINKS: REQ-SND-854
def sine(turns):
    return math.sin(2 * math.pi * turns)


# TRLC-LINKS: REQ-SND-854
def triangle(turns):
    """-1 at the start of a cycle, 1 in its middle."""
    return 1 - 4 * abs(turns % 1 - 0.5)


# TRLC-LINKS: REQ-SND-854
def moving(way, start):
    """A delay in ms that moves: `way` gives it for a time in seconds. What went in at `start` comes out that much later,
    and the delay is the one of that moment."""
    delay = 0
    for _ in range(5):
        delay = way(start + delay / 1000)
    return ms(delay)


# TRLC-LINKS: REQ-SND-854
def gain(decibels):
    return 10 ** (decibels / 20)


# ---- the comparison ----

# TRLC-LINKS: REQ-SND-854
def heard(rig, how, values):
    """The response of each output, a row for each, to a click on the inputs."""
    start = round(how.at * FS)
    x = np.zeros((2, start + round(LISTEN * FS)))
    x[:, start] = np.array(how.sides) * CLICK
    y = np.array(rig.play(x.tolist(), **values))[:, start:] / CLICK
    return np.array([y @ np.exp(-w * np.arange(y.shape[1])) for w in W]).T


# TRLC-LINKS: REQ-SND-854
def off(got, want, level):
    """dB of the difference between two responses against the second; with `level` a gain common to both sides is free."""
    if level:
        got = got * abs(np.vdot(got, want)) / np.vdot(got, got).real
    return 20 * math.log10(np.linalg.norm(got - want) / np.linalg.norm(want) + 1e-9)


# TRLC-LINKS: REQ-SND-854
def answers(design, how=AT_REST, **values):
    """A check that the response is the one of the design: one number for each frequency, or (left, right)."""
    # TRLC-LINKS: REQ-SND-854
    def check(rig):
        want = np.broadcast_to(np.array(design()), (rig.sound.outputs, len(F)))
        beside = off(heard(rig, how, values), want, how.level)
        yield beside < how.near, f"{design.__name__}: with {values} the response is {beside:.0f} dB beside the design"
    return check


# TRLC-LINKS: REQ-SND-854
def mixed(wet, trim, lift):
    """Half of the direct sound and half of the effect, made louder by `trim` dB, and `lift` dB for both."""
    return gain(lift) * 0.5 * (1 + gain(trim) * np.array(wet))
