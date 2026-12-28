# SPDX-License-Identifier: GPL-3.0-or-later
# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
"""A rig that is played on this computer, and what a pickup hears: what the promises of the rigs are measured with."""
import math

import numpy as np
import rig as measuring

FS = measuring.FS
HUM = -66  # dBFS RMS of the noise that a guitar picks up
FRAME = FS // 20
OCTAVES = [62.5 * 2**k for k in range(8)]
FLOOR = -70  # dBFS under which a frame counts as silence
HEARD = 40  # dB under the loudest octave of two sounds; what is softer is not compared


class Player:
    """A rig and the hands on it."""

    # TRLC-LINKS: REQ-SND-095
    def __init__(self, rig, library, without=None):
        """`without`: what is taken from every snapshot, as in hear()."""
        self.rig, self.library, self.without = rig, library, without or {}

    # TRLC-LINKS: REQ-SND-095
    def shot(self, name):
        return next(s for s in self.rig["snapshots"] if s["name"] == name)

    # TRLC-LINKS: REQ-SND-095
    def hear(self, x, shot, **changes):
        """The left and the right side of a snapshot for x; changes: {"set": {sound: {control: value}}, "off": [...],
        "add": [sounds behind the last one]}."""
        off, values = list(shot.get("off", ())), dict(shot.get("set", {}))
        chain = list(self.rig["chain"])
        for change in (changes, self.without):
            chain += ({"sound": sound} for sound in change.get("add", ()))
            off += change.get("off", ())
            values |= {sound: {**values.get(sound, {}), **more} for sound, more in change.get("set", {}).items()}
        return np.array(self.library.play({**self.rig, "chain": chain}, {"off": off, "set": values}, list(x)))

    # TRLC-LINKS: REQ-SND-095
    def one(self, x, name):
        """The mean of both sides of a snapshot, by its name."""
        return self.hear(x, self.shot(name)).mean(axis=0)

    # TRLC-LINKS: REQ-SND-095
    def with_it(self, sound):
        """The first snapshot in which a sound plays."""
        return next(s for s in self.rig["snapshots"] if sound not in s.get("off", ()))

    # TRLC-LINKS: REQ-SND-095
    def take(self, place):
        """Plays a snapshot by its name, the same without a sound (name, sound), or an end of the pedal: both sides."""
        if place in ("heel", "toe"):
            return lambda x: self.pedalled(x, place)
        name, *off = (place,) if isinstance(place, str) else place
        return lambda x: self.hear(x, self.shot(name), off=off)

    # TRLC-LINKS: REQ-SND-095
    def pedalled(self, x, end):
        p = self.rig["pedal"]
        return self.hear(x, self.with_it(p["sound"]), set={p["sound"]: {p["control"]: p[end]}})


# TRLC-LINKS: REQ-SND-095
def hum(n):
    return 10 ** (HUM / 20) * np.random.default_rng(1).standard_normal(n)


# TRLC-LINKS: REQ-SND-095
def stopped(x, seconds=1.0):
    """x, stopped by the hand within 10 ms, and silence after it."""
    return np.concatenate([x[:-480], x[-480:] * np.linspace(1, 0, 480), np.zeros(int(seconds * FS))])


# TRLC-LINKS: REQ-SND-095
def let_go(x, seconds=1.0):
    """The same with what the pickup hears of the room before and after."""
    y = stopped(x, seconds)
    return y + hum(len(y))


# TRLC-LINKS: REQ-SND-095
def level(y):
    """dBFS RMS."""
    return 10 * math.log10(float(np.mean(np.square(y))) + 1e-12)


# TRLC-LINKS: REQ-SND-095
def frames(y):
    """dBFS of every 50 ms, not under FLOOR."""
    whole = y[: len(y) // FRAME * FRAME].reshape(-1, FRAME)
    return np.maximum(10 * np.log10(np.mean(whole**2, axis=1) + 1e-12), FLOOR)


# TRLC-LINKS: REQ-SND-095
def bands(y):
    """dBFS in each octave, not under FLOOR."""
    power = 2 * np.abs(np.fft.rfft(y)) ** 2 / len(y) ** 2
    f = np.fft.rfftfreq(len(y), 1 / FS)
    sums = [power[(f >= c / 2**0.5) & (f < c * 2**0.5)].sum() for c in OCTAVES]
    return np.maximum(10 * np.log10(np.array(sums) + 1e-12), FLOOR)


# TRLC-LINKS: REQ-SND-095
def octave_apart(p, q):
    """dB in the octave that differs most, of those that can be heard."""
    louder = np.maximum(p, q)
    return np.abs(p - q)[louder > louder.max() - HEARD].max()


# TRLC-LINKS: REQ-SND-095
def distance(a, b):
    """dB between two sounds: the octave that differs most, or the mean over the frames, of either side."""
    pairs = list(zip(np.broadcast_to(a, (2, a.shape[1])), np.broadcast_to(b, (2, b.shape[1])), strict=True))
    tone = max(octave_apart(bands(p), bands(q)) for p, q in pairs)
    course = max(np.abs(frames(p) - frames(q)).mean() for p, q in pairs)
    return max(tone, course)


# TRLC-LINKS: REQ-SND-095
def at_least(value, least, what):
    return [] if value >= least else [f"{what}: {value:.1f}, not {least} or more"]


# TRLC-LINKS: REQ-SND-095
def at_most(value, most, what):
    return [] if value <= most else [f"{what}: {value:.1f}, not {most} or less"]


# TRLC-LINKS: REQ-SND-095
def note(f, seconds, peak=-18):
    """One plucked string."""
    return 10 ** (peak / 20) * np.fromiter(measuring.string(f, int(seconds * FS), 1.5), float)


# TRLC-LINKS: REQ-SND-095
def partial(y, f):
    """dBFS of the strongest partial within a quarter tone of f."""
    spectrum = 2 * np.abs(np.fft.rfft(y * np.hanning(len(y)))) / len(y) * 2
    near = np.abs(np.log2(np.maximum(np.fft.rfftfreq(len(y), 1 / FS), 1) / f)) < 1 / 24
    return 20 * math.log10(spectrum[near].max() + 1e-9)
