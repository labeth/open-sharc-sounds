# SPDX-License-Identifier: GPL-3.0-or-later
# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
"""Building blocks of effects as plain loops over samples, for fx_wave_test.py: what a design does to a wave, written from
the publications that library/lib names, with double precision and without the shortcuts of the unit."""
import math

import numpy as np
from fx_signal import FS

# ---- numbers that move ----

# TRLC-LINKS: REQ-SND-856
def pole(ms):
    """What a one-pole with this time constant keeps from one sample to the next."""
    return math.exp(-1000 / (ms * FS))


# TRLC-LINKS: REQ-SND-856
def run(step, state, *inputs):
    """The outputs of step(state, *values) -> (state, output) over the samples of the inputs."""
    out = np.empty(len(inputs[0]))
    for n, values in enumerate(zip(*(x.tolist() for x in inputs), strict=True)):
        state, out[n] = step(state, *values)
    return out


# TRLC-LINKS: REQ-SND-856
def cycle(hz):
    """The place 0..1 in a cycle, at each sample, of an oscillator with this frequency for each of them."""
    return np.cumsum(hz) / FS % 1


# TRLC-LINKS: REQ-SND-856
def spun_up(hz, ms):
    """The place in the cycle of a rotor that comes up to its speed, in numbers of 24 bits as the effect has them: what
    they round shifts it by 0.01 of a cycle or so, which nobody hears and a comparison of waves does."""
    place = speed = np.float32(0)
    goal, part, step = np.float32(hz), np.float32(1) - np.float32(pole(ms)), np.float32(1 / FS)
    while True:
        speed += (goal - speed) * part
        place += speed * step
        place -= np.float32(place >= 1)
        yield float(place)


# TRLC-LINKS: REQ-SND-856
def round_sine(place):
    """The sine of the slow oscillators: two parabolas and a correction, 0.1 % beside the true one. A sweep of octaves
    makes that much of it that the true one would not do here."""
    x = place - 0.5
    y = x * (16 * np.abs(x) - 8)
    return y * (0.775 + 0.225 * np.abs(y))


# TRLC-LINKS: REQ-SND-856
def envelope_of(x, attack, release):
    rise, fall = 1 - pole(attack), 1 - pole(release)

    # TRLC-LINKS: REQ-SND-856
    def step(y, v):
        y += (v - y) * (rise if v > y else fall)
        return y, y
    return run(step, 0.0, np.abs(x))


# TRLC-LINKS: REQ-SND-856
def swelling(x, rise, sens):
    """The gain that falls at each new note and rises to 1 in `rise` ms."""
    fast, slow = envelope_of(x, 1, 40), envelope_of(x, 30, 150)
    struck = (fast > 1.9 * slow) & (fast > 0.004 * 10 ** (-sens / 20))

    # TRLC-LINKS: REQ-SND-856
    def step(v, hit):
        v = min(1.0, max(0.0, v + (-0.01 if hit else 1000 / (rise * FS))))
        return v, v * v
    return low(run(step, 0.0, struck), 80)


# TRLC-LINKS: REQ-SND-856
def noise(count, seed):
    """The numbers -1..1 of the generator that the effects draw from."""
    state, out = 0, np.empty(count)
    for n in range(count):
        state = (state * 1103515245 + 12345 + 2 * seed + 2 ** 31) % 2 ** 32 - 2 ** 31
        out[n] = state / 2 ** 31
    return out


# ---- filters ----

# TRLC-LINKS: REQ-SND-856
def low(x, corner):
    """Low-pass of first order."""
    g = math.tan(math.pi * min(corner, 0.45 * FS) / FS)
    part = g / (1 + g)

    # TRLC-LINKS: REQ-SND-856
    def step(s, v):
        d = (v - s) * part
        return s + 2 * d, s + d
    return run(step, 0.0, x)


# TRLC-LINKS: REQ-SND-856
def high(x, corner):
    return x - low(x, corner)


# TRLC-LINKS: REQ-SND-856
class Low2:
    """Low-pass of second order, a sample at a time."""

    # TRLC-LINKS: REQ-SND-856
    def __init__(self, corner, q=0.7071):
        self.g = math.tan(math.pi * min(corner, 0.45 * FS) / FS)
        self.share = 1 / (1 + self.g * (self.g + 1 / q))
        self.band = self.low = 0.0

    # TRLC-LINKS: REQ-SND-856
    def __call__(self, x):
        band = self.share * (self.band + self.g * (x - self.low))
        out = self.low + self.g * band
        self.band, self.low = 2 * band - self.band, 2 * out - self.low
        return out

    # TRLC-LINKS: REQ-SND-856
    def over(self, x):
        return np.array([self(v) for v in x.tolist()])


# TRLC-LINKS: REQ-SND-856
class Low1:
    """Low-pass of first order, a sample at a time."""

    # TRLC-LINKS: REQ-SND-856
    def __init__(self, corner):
        g = math.tan(math.pi * min(corner, 0.45 * FS) / FS)
        self.part, self.held = g / (1 + g), 0.0

    # TRLC-LINKS: REQ-SND-856
    def __call__(self, x):
        d = (x - self.held) * self.part
        out = self.held + d
        self.held = out + d
        return out


# TRLC-LINKS: REQ-SND-856
class Tuned:
    """The filter of Low2 with a corner that moves: all three outputs, the band as high as the others at its top."""

    # TRLC-LINKS: REQ-SND-856
    def __init__(self, damping):
        self.k, self.band, self.low = damping, 0.0, 0.0

    # TRLC-LINKS: REQ-SND-856
    def __call__(self, x, corner):
        g = math.tan(math.pi * min(corner, 0.45 * FS) / FS)
        band = (self.band + g * (x - self.low)) / (1 + g * (g + self.k))
        out = self.low + g * band
        self.band, self.low = 2 * band - self.band, 2 * out - self.low
        return out, self.k * band, x - self.k * band - out


# TRLC-LINKS: REQ-SND-856
class Blur:
    """The allpass of M. R. Schroeder, a sample at a time."""

    # TRLC-LINKS: REQ-SND-856
    def __init__(self, length, g):
        self.line, self.g, self.at = [0.0] * length, g, 0

    # TRLC-LINKS: REQ-SND-856
    def __call__(self, x):
        old = self.line[self.at]
        new = x - self.g * old
        self.line[self.at] = new
        self.at = (self.at + 1) % len(self.line)
        return old + self.g * new


# ---- curves ----

# TRLC-LINKS: REQ-SND-856
def bounded(x):
    """The ceiling of the loops: straight for soft sounds, never above 2."""
    c = min(3.0, max(-3.0, x))
    return c - c ** 3 / 27


# TRLC-LINKS: REQ-SND-856
def bent(x):
    """The curve of the drives, after H. Pade: it follows tanh and reaches 1 at 3."""
    c = np.clip(x, -3, 3)
    return c * (27 + c * c) / (27 + 9 * c * c)


# TRLC-LINKS: REQ-SND-856
def rounded(x, bits):
    steps = 2 ** (bits - 1)
    return math.floor(x * steps + 0.5) / steps


# ---- delays ----

# TRLC-LINKS: REQ-SND-856
def curved_read(x, delay):
    """x as late as `delay` says for each sample, by the cubic through four neighbours (C. Hermite)."""
    whole = delay.astype(int)
    f = delay - whole
    padded = np.concatenate([np.zeros(4096), x])
    a, b, e, h = (padded[np.arange(len(x)) + 4096 - whole + 1 - k] for k in range(4))
    slope, after = 0.5 * (e - a), 0.5 * (h - b)
    return b + f * (slope + f * (3 * (e - b) - 2 * slope - after + f * (2 * (b - e) + slope + after)))


# TRLC-LINKS: REQ-SND-856
def straight(line, at):
    """The line at a place between two samples, on a straight way from one to the next; 0 before its beginning."""
    whole = math.floor(at)
    a, b = (line[k] if 0 <= k < len(line) else 0.0 for k in (whole, whole + 1))
    return a + (at - whole) * (b - a)


# TRLC-LINKS: REQ-SND-856
def cubic(line, at):
    """The same by the cubic through four neighbours (C. Hermite)."""
    whole = math.floor(at)
    a, b, e, h = (line[k] if 0 <= k < len(line) else 0.0 for k in range(whole - 1, whole + 3))
    f, slope, after = at - whole, 0.5 * (e - a), 0.5 * (h - b)
    return b + f * (slope + f * (3 * (e - b) - 2 * slope - after + f * (2 * (b - e) + slope + after)))


# TRLC-LINKS: REQ-SND-856
def echoes(x, back, read):
    """What comes back from a line that hears x and `back` times its own echo; read(line, n) is the echo of sample n."""
    line, out = [0.0] * len(x), np.zeros(len(x) + 1)
    for n, v in enumerate(x.tolist()):
        line[n] = bounded(v + back * out[n - 1])
        out[n] = read(line, n)
    return out[:-1]
