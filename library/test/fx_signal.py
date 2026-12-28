# SPDX-License-Identifier: GPL-3.0-or-later
# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
"""Test signals and measurements for the fx_*_test.py files. A signal is a list of samples at 48 kHz."""
import atexit
import ctypes
import functools
import math
import random
import shutil
import tempfile
from pathlib import Path

import sounds

FS = 48000


# TRLC-LINKS: REQ-SND-831
def tone(partials, seconds, level=0.1):
    """Sines of the given frequencies, `level` high each."""
    w = [2 * math.pi * f / FS for f in partials]
    return [level * sum(math.sin(v * i) for v in w) for i in range(round(seconds * FS))]


# TRLC-LINKS: REQ-SND-830
def burst(seconds, rest, level=0.25):
    """White noise, the same on every run, then silence."""
    rnd = random.Random(1)
    return [rnd.uniform(-level, level) for _ in range(round(seconds * FS))] + silence(rest)


# TRLC-LINKS: REQ-SND-830
def silence(seconds):
    return [0.0] * round(seconds * FS)


# TRLC-LINKS: REQ-SND-832
def impulse(seconds, level=0.5):
    return [level, *silence(seconds)[1:]]


# TRLC-LINKS: REQ-SND-830
def db(x):
    return 20 * math.log10(x + 1e-10)


# TRLC-LINKS: REQ-SND-830
def rms(x, start=0.0, end=None):
    """dBFS between two times in seconds."""
    part = x[round(start * FS):None if end is None else round(end * FS)]
    return db(math.sqrt(sum(v * v for v in part) / len(part)))


# TRLC-LINKS: REQ-SND-835
def magnitude(x, f):
    """Amplitude of the frequency f in x under a Hann window (Goertzel's recursion)."""
    n, w = len(x), 2 * math.pi * f / FS
    c, a, b = 2 * math.cos(w), 0.0, 0.0
    step = 2 * math.pi / n
    for i, v in enumerate(x):
        a, b = v * (1 - math.cos(step * i)) + c * a - b, a
    return 2 / n * math.sqrt(max(0.0, a * a + b * b - c * a * b))


@functools.cache
# TRLC-LINKS: REQ-SND-836
def native():
    """The library of fx_measure.c, built once per run."""
    work = Path(tempfile.mkdtemp(prefix="fx-measure-"))
    atexit.register(shutil.rmtree, work)
    out = work / "measure.so"
    sounds.must("gcc", ["gcc", "-O2", "-shared", "-fPIC", sounds.HERE / "fx_measure.c", "-o", out, "-lm"])
    lib = ctypes.CDLL(str(out))
    lib.glide.argtypes = [ctypes.c_void_p, ctypes.c_int, ctypes.c_double, ctypes.c_int, ctypes.c_int, ctypes.c_void_p]
    lib.pluck.argtypes = [ctypes.c_void_p, ctypes.c_int, ctypes.c_int, ctypes.c_double, ctypes.c_double]
    return lib


# TRLC-LINKS: REQ-SND-836
def floats(x):
    return (ctypes.c_float * len(x))(*x)


class Spectrum:
    """The energy of a sound over frequency, under a Hann window; levels in dB, a full sine at -3."""

    # TRLC-LINKS: REQ-SND-836
    def __init__(self, x, start=0.0, end=None):
        part = x[round(start * FS):None if end is None else round(end * FS)]
        size = 1 << math.ceil(math.log2(2 * len(part)))
        self.power = (ctypes.c_double * (size // 2 + 1))()
        native().power(floats(part), len(part), size, self.power)
        self.bin = FS / size
        self.blur = 2.0 * FS / len(part)  # Hz from a line to the first zero of its window

    # TRLC-LINKS: REQ-SND-836
    def cells(self, lo, hi):
        return range(max(0, math.ceil(lo / self.bin)), min(len(self.power), math.floor(hi / self.bin) + 1))

    # TRLC-LINKS: REQ-SND-836
    def band(self, lo, hi):
        """dB of everything between two frequencies."""
        return 10 * math.log10(sum(self.power[k] for k in self.cells(lo, hi)) + 1e-20)

    # TRLC-LINKS: REQ-SND-840
    def density(self, f):
        """dB at f itself, between the two nearest cells."""
        k = f / self.bin
        at, part = int(k), k - int(k)
        return 10 * math.log10((1 - part) * self.power[at] + part * self.power[at + 1] + 1e-20)

    # TRLC-LINKS: REQ-SND-835
    def line(self, f):
        """dB of the line at f."""
        return self.band(f - self.blur, f + self.blur)

    # TRLC-LINKS: REQ-SND-835
    def top(self, lo, hi):
        """The strongest frequency between two."""
        k = max(self.cells(lo, hi), key=self.power.__getitem__)
        a, b, c = (math.log(self.power[i] + 1e-30) for i in (k - 1, k, k + 1))
        return self.bin * (k + 0.5 * (a - c) / (a - 2 * b + c - 1e-30))

    # TRLC-LINKS: REQ-SND-836
    def beside(self, lines, reach, span):
        """dB of what lies in the span (from, to) more than `reach` from every line, against the whole."""
        near = set()
        for f in lines:
            near.update(self.cells(f - reach, f + reach))
        whole = rest = 1e-30
        for k in self.cells(*span):
            whole += self.power[k]
            rest += 0.0 if k in near else self.power[k]
        return 10 * math.log10(rest / whole)


# TRLC-LINKS: REQ-SND-838
def pitch_track(x, f):
    """Cents from f of the tone near f, 200 values a second, each over 30 ms."""
    hop = FS // 200
    out = (ctypes.c_double * (len(x) // hop + 1))()
    n = native().glide(floats(x), len(x), f / FS, round(0.03 * FS), hop, out)
    return [1200 * math.log2(max(out[i] * FS, 1.0) / f) for i in range(n)]


# TRLC-LINKS: REQ-SND-836
def plucked(notes, seconds, level=0.1):
    """A strummed chord of plucked strings, 12 ms from string to string."""
    x = (ctypes.c_float * round(seconds * FS))()
    for i, f in enumerate(notes):
        native().pluck(x, len(x), round(i * 0.012 * FS), f, level)
    return list(x)


# TRLC-LINKS: REQ-SND-830
def envelope(x, step=0.01):
    """dBFS of every `step` seconds."""
    n = round(step * FS)
    return [db(math.sqrt(sum(v * v for v in x[i:i + n]) / n)) for i in range(0, len(x) - n + 1, n)]


# TRLC-LINKS: REQ-SND-830
def middle(channels):
    """The mono sum of two sides."""
    return [0.5 * (a + b) for a, b in zip(*channels, strict=True)]


# TRLC-LINKS: REQ-SND-840
def dft(x, f):
    """The Fourier transform of x at f."""
    w = 2 * math.pi * f / FS
    return complex(sum(v * math.cos(w * i) for i, v in enumerate(x)),
                   -sum(v * math.sin(w * i) for i, v in enumerate(x)))


# TRLC-LINKS: REQ-SND-832
def ping(f, length=0.02, level=0.3):
    """A short tone that fades in and out, so that it is heard at one frequency and one moment."""
    n = round(length * FS)
    return [level * math.sin(math.pi * i / n) ** 2 * math.sin(2 * math.pi * f * i / FS) for i in range(n)]


# TRLC-LINKS: REQ-SND-832
def rising(span, seconds, level=0.2):
    """A tone that climbs over a span (from, to) in Hz, evenly for the ear."""
    lo, hi = span
    n, k = round(seconds * FS), math.log(hi / lo)
    return [level * math.sin(2 * math.pi * lo * seconds / k * (math.exp(k * i / n) - 1)) for i in range(n)]


# TRLC-LINKS: REQ-SND-832
def then(x, seconds):
    """x and silence after it, up to `seconds` in all."""
    return list(x) + silence(seconds)[len(x):]
