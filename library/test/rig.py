# SPDX-License-Identifier: GPL-3.0-or-later
# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
"""Plays test signals through one sound with chosen control values, and measures what comes out."""
import array
import json
import math
import random

import sounds

FS = 48000
SETTLE = 2400  # samples until gates have opened and supplies are up


# TRLC-LINKS: REQ-SND-817
def wav(channels):
    """A 32-bit float WAV as the harness reads it."""
    n, size = len(channels), 4 * len(channels) * len(channels[0])
    head = array.array("I", [0x46464952, 36 + size, 0x45564157, 0x20746D66, 16, 3 | n << 16,
                             FS, 4 * n * FS, 4 * n | 32 << 16, 0x61746164, size])
    return head.tobytes() + array.array("f", [v for frame in zip(*channels, strict=True)
                                              for v in frame]).tobytes()


# TRLC-LINKS: REQ-SND-817
def samples(path):
    """What a rendered WAV holds. A comparison with a sample that is not finite is false, so it would pass."""
    y = array.array("f", path.read_bytes()[44:])
    if not y or not math.isfinite(sum(y)):
        raise ArithmeticError("nothing was rendered, or a sample is not finite")
    return y


class Rig:
    """One sound, played with chosen control values."""

    # TRLC-LINKS: REQ-SND-817
    def __init__(self, path, work):
        self.sound = sounds.load(path, work)
        self.name = f"{path.parent.name}/{path.stem}"
        self.controls = {c.label: c for c in self.sound.controls}

    # TRLC-LINKS: REQ-SND-897
    def setting(self, values):
        """One value per control: the given ones by label, a menu entry by its name, defaults for the rest."""
        unknown = set(values) - set(self.controls)
        if unknown:
            raise KeyError(f"{self.name} has no control {unknown}")
        asked = ((c, values.get(c.label, c.init)) for c in self.sound.controls)
        return [dict(c.choices)[v] if isinstance(v, str) else v for c, v in asked]

    # TRLC-LINKS: REQ-SND-817
    def run(self, what, channels, values):
        """Runs the harness over the input channels with control values by label."""
        row = self.setting(values)
        source, sink = self.sound.dir / "in.wav", self.sound.dir / "out.wav"
        source.write_bytes(wav(channels))
        if what != "render":
            return json.loads(self.sound.run([("one", row)], what, source))
        self.sound.run([("one", row)], "render", "0", source, sink)
        return samples(sink)

    # TRLC-LINKS: REQ-SND-891, REQ-SND-897
    def measured(self, what, *settings):
        """What a mode of the harness with its own signals measures under each of the settings."""
        rows = [(f"s{i}", self.setting(values)) for i, values in enumerate(settings)]
        return self.sound.measured(rows, what)

    # TRLC-LINKS: REQ-SND-817
    def play(self, x, **values):
        """The first output channel for the input x."""
        return self.run("render", [x], values)[::self.sound.outputs]

    # TRLC-LINKS: REQ-SND-890, REQ-SND-813
    def moved(self, x, moves, **values):
        """The first output channel while controls move: (sample, {label: value}), in ascending order."""
        rows = [("0", self.setting(values))]
        for at, change in moves:
            values = {**values, **change}
            rows.append((str(at), self.setting(values)))
        source, sink = self.sound.dir / "in.wav", self.sound.dir / "out.wav"
        source.write_bytes(wav([x]))
        self.sound.run(rows, "play", source, sink)
        return samples(sink)[::self.sound.outputs]

    # TRLC-LINKS: REQ-SND-825
    def both(self, left, right, **values):
        """The two output channels for two input channels."""
        y = self.run("render", [left, right], values)
        return y[::2], y[1::2]

    # TRLC-LINKS: REQ-SND-825
    def meter(self, x, **values):
        """What the first meter shows after x."""
        return self.run("meters", [x], values)[0]


# TRLC-LINKS: REQ-SND-817
def sine(f, level):
    """One second of a sine with its peak at `level` dBFS."""
    a, w = 10 ** (level / 20), 2 * math.pi * f / FS
    return [a * math.sin(w * i) for i in range(FS)]


# TRLC-LINKS: REQ-SND-895
def string(f, n, decay):
    """n samples of a plucked string: eight harmonics that decay faster the higher they are, and the noise of
    the pick; about 1 at the peak."""
    rnd = random.Random(1)
    parts = [(1 / k, 2 * math.pi * f * k / FS, 1 / (decay * FS / k ** 0.5)) for k in range(1, 9)]
    for i in range(n):
        tone = sum(b * math.sin(w * i) * math.exp(-i * d) for b, w, d in parts)
        pick = 2 * rnd.uniform(-1, 1) * math.exp(-i / 100) if i < 1000 else 0
        yield 0.4 * min(1, i / 48) * (tone + pick)


# TRLC-LINKS: REQ-SND-894, REQ-SND-895
def ringing(notes, step, n):
    """n samples of the notes (each a pluck), one every `step` seconds, that ring into each other."""
    x = [0.0] * n
    for k, note in enumerate(notes):
        start = int(k * step * FS)
        for i, v in enumerate(note(n - start)):
            x[start + i] += v
    return x


# TRLC-LINKS: REQ-SND-895
def plucks(freqs, step, level):
    """A string plucked every `step` seconds, still ringing at the next pick; the peak is about `level` dBFS."""
    notes = [lambda n, f=f: string(f, n, 0.6) for f in freqs]
    return [10 ** (level / 20) * v for v in ringing(notes, step, int(FS * step * len(freqs)))]


# TRLC-LINKS: REQ-SND-818
def envelope(x):
    """dBFS of each millisecond."""
    return [power(x[i : i + 48]) for i in range(0, len(x) - 47, 48)]


# TRLC-LINKS: REQ-SND-823, REQ-SND-897
def bloom(rig, level=-6, **values):
    """dB that the first 6 ms of a note stand over the rest: a supply that falls under load lets the pick through."""
    y = envelope(rig.play([0.0] * (FS // 4) + sine(440, level), **values))
    return sum(y[251:257]) / 6 - sum(y[900:1000]) / 100


# TRLC-LINKS: REQ-SND-892, REQ-SND-893
def bands_of(rig, bands, **values):
    """Mean dB in each of the bands (low, high)."""
    freqs = [[lo * (hi / lo) ** (i / 11) for i in range(12)] for lo, hi in bands]
    got = response(rig, [f for part in freqs for f in part], **values)
    return [sum(got[12 * i : 12 * i + 12]) / 12 for i in range(len(bands))]


# TRLC-LINKS: REQ-SND-894
def strum(level=-24):
    """Six strings of an open chord, 12 ms apart, at `level` dBFS RMS: one second and a half."""
    strings = (82.41, 123.47, 164.81, 207.65, 246.94, 329.63)
    x = ringing([lambda n, f=f: string(f, n, 2) for f in strings], 0.012, FS * 3 // 2)
    gain = 10 ** ((level - power(x)) / 20)
    return [gain * v for v in x]


# TRLC-LINKS: REQ-SND-817
def peak(x):
    """dBFS of the largest sample."""
    return 20 * math.log10(max(map(abs, x)) + 1e-10)


# TRLC-LINKS: REQ-SND-817
def noise(level):
    """One second of white noise with peaks at `level` dBFS, the same on every run."""
    rnd, a = random.Random(1), 10 ** (level / 20)
    return [rnd.uniform(-a, a) for _ in range(FS)]


# TRLC-LINKS: REQ-SND-817
def rms(x):
    """dBFS of the second half, after things have settled."""
    half = x[len(x) // 2:]
    return 10 * math.log10(sum(v * v for v in half) / len(half) + 1e-20)


# TRLC-LINKS: REQ-SND-826
def power(x):
    """dBFS RMS of all of x."""
    return 10 * math.log10(sum(v * v for v in x) / len(x) + 1e-20)


# TRLC-LINKS: REQ-SND-826
def harmonic(x, f, n):
    """dB of harmonic n of f against the fundamental, at the end of x."""
    part = x[-FS // 5:]
    return 20 * math.log10(at(part, n * f) / at(part, f) + 1e-10)


# TRLC-LINKS: REQ-SND-817
def at(x, f):
    """Magnitude of the frequency f in x."""
    w = 2 * math.pi * f / FS
    return math.hypot(sum(v * math.cos(w * i) for i, v in enumerate(x)),
                      sum(v * math.sin(w * i) for i, v in enumerate(x)))


# TRLC-LINKS: REQ-SND-810
def harmonics(y, f):
    """dB of the harmonics 2 to 8 against the fundamental, over whole periods of f."""
    y = y[FS // 2: FS // 2 + FS // 4]
    rest = sum(at(y, f * k) ** 2 for k in range(2, 9))
    return 10 * math.log10(rest / at(y, f) ** 2 + 1e-12)


# TRLC-LINKS: REQ-SND-817
def response(rig, freqs, **values):
    """Gain in dB at each frequency, from an impulse of the given size that has to stay linear."""
    size = values.pop("size", 0.01)
    y = rig.play([0] * SETTLE + [size] + [0] * 9600, **values)[SETTLE:SETTLE + 8192]
    return [20 * math.log10(at(y, f) / size + 1e-9) for f in freqs]
