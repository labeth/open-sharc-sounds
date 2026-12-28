# ENGMODEL-OWNER-UNIT: FU-SND-GUITAR-MIDI
# SPDX-License-Identifier: GPL-3.0-or-later
"""Synthetic guitar and bass strings with known notes.

Modal string model: partial k of a stiff string at k f sqrt(1 + B k^2), amplitude from the pluck
position, the pickup position and the pick's width, a decay per partial, and two slightly detuned
polarisations. A pluck first damps what the string did before and adds scrape noise. All values are
generic textbook ones (Fletcher and Rossing, "The Physics of Musical Instruments").
"""
from dataclasses import dataclass, field, replace

import numpy as np
from scipy.signal import bilinear, butter, lfilter, sosfilt

FS = 48000
NYQUIST = 9000.0
GUITAR = (40, 45, 50, 55, 59, 64)
BASS = (23, 28, 33, 38, 43)
STIFFNESS = {40: 6e-5, 45: 5e-5, 50: 4e-5, 55: 9e-5, 59: 5e-5, 64: 2.5e-5,
             23: 1.8e-4, 28: 1.2e-4, 33: 9e-5, 38: 7e-5, 43: 5e-5}


@dataclass(frozen=True)
class Touch:
    """How a string is excited."""
    open_note: int
    level: float
    where: float = 0.13        # of the open string, from the bridge
    pickup: float = 0.12
    t60: float = 4.0           # of a 110 Hz fundamental
    bright: float = 1.0
    hammer: bool = False
    noise: float = 0.1         # pick scrape against the level
    damp_ms: float = 4.0       # contact before the release
    length: float = 1.8        # s


@dataclass(frozen=True)
class Note:
    """What a correct converter plays. `allow`: other notes that are right on the way."""
    t: float
    note: int
    kind: str
    level: float = 0.0
    allow: tuple = ()


@dataclass
class Case:
    """One test signal."""
    name: str
    x: np.ndarray
    truth: list = field(default_factory=list)
    string: int = 0
    curve: np.ndarray = None   # the true pitch from the first onset on, for bends


# TRLC-LINKS: REQ-SND-860
def hz(note):
    return 440.0 * 2 ** ((note - 69) / 12)


# TRLC-LINKS: REQ-SND-860
def pickup_filter(x, f0=3600.0, q=1.8):
    w = 2 * np.pi * f0
    b, a = bilinear([w * w], [1, w / q, w * w], FS)
    return lfilter(b, a, x)


# TRLC-LINKS: REQ-SND-860
def partial_level(k, fret, touch):
    """Amplitude of partial k: pluck point, pickup point, finite width of the pick."""
    where = np.sin(np.pi * k * min(0.5, touch.where / fret))
    return where * np.sin(np.pi * k * min(0.5, touch.pickup / fret)) / k


# TRLC-LINKS: REQ-SND-860
def ringing(angle, t60, detune):
    """One partial in two polarisations until it has faded by 60 dB."""
    n = min(len(angle), int(t60 / 0.45 * FS))
    a, fade = angle[:n], np.exp(-np.log(1000) / t60 / FS * np.arange(n, dtype=np.float32))
    return fade * (0.75 * np.sin(a) + 0.25 * fade ** -0.55 * np.sin(detune * a))


# TRLC-LINKS: REQ-SND-860
def modal(rng, pitch, touch):
    """The string from its release on, for a curve of the (fractional) MIDI pitch."""
    f = hz(pitch)
    f0 = f[0]
    fret = 2 ** (-(pitch[0] - touch.open_note) / 12)
    phase = 2 * np.pi * np.cumsum(f) / FS
    out = np.zeros(len(pitch))
    detune = 1 + rng.uniform(1e-4, 4e-4)
    k = np.arange(1, max(2, int(NYQUIST / f0) + 1))
    ratio = k * np.sqrt(1 + STIFFNESS[touch.open_note] / fret ** 2 * k * k)
    level = partial_level(k, fret, touch) * np.exp(-(k * f0 / (5000.0 * touch.bright)) ** 2)
    t60 = touch.t60 * (110 / f0) ** 0.5 / (1 + 0.15 * (k * f0 / 700.0) ** 1.4)
    start = rng.uniform(-0.15, 0.15, len(k)) + touch.hammer * np.pi / 2
    for i in np.flatnonzero((ratio * f0 <= NYQUIST) & (np.abs(level) > 1e-5)):
        y = level[i] * ringing((ratio[i] * phase + start[i]).astype(np.float32), t60[i], detune)
        out[:len(y)] += y
    return out * touch.level / (np.max(np.abs(out[:int(0.03 * FS)])) + 1e-12)


# TRLC-LINKS: REQ-SND-865
def scrape(rng, level, ms):
    n = max(8, int(ms * FS / 1000))
    x = rng.standard_normal(n) * np.hanning(2 * n)[:n] ** 0.7
    return level * sosfilt(butter(2, [900, 7000], 'bandpass', fs=FS, output='sos'), x)


class Line:
    """One string: every event replaces what the string did before."""

    # TRLC-LINKS: REQ-SND-860
    def __init__(self, rng, seconds):
        self.rng, self.x, self.truth = rng, np.zeros(int(seconds * FS)), []

    # TRLC-LINKS: REQ-SND-860
    def curve(self, i, pitch, touch):
        if np.isscalar(pitch):
            pitch = np.full(int(touch.length * FS), float(pitch))
        return pitch[:len(self.x) - i]

    # TRLC-LINKS: REQ-SND-860
    def pluck(self, t, pitch, touch):
        """pitch: a note number, or an array of the pitch curve."""
        i = int(t * FS)
        y = modal(self.rng, self.curve(i, pitch, touch), touch)
        noise = scrape(self.rng, touch.level * touch.noise, touch.damp_ms)
        a = max(0, i - len(noise))
        self.x[a:i] *= np.linspace(1, 0, i - a)
        self.x[i:] = 0
        self.x[i:i + len(y)] += y
        self.x[a:i] += noise[len(noise) - (i - a):]
        tail = min(48, len(self.x) - i)
        self.x[i:i + tail] += noise[-1] * np.linspace(1, 0, 48)[:tail]

    # TRLC-LINKS: REQ-SND-863
    def legato(self, t, pitch, touch):
        """Hammer-on or pull-off: the string goes on at the new pitch within 2 ms."""
        i, n = int(t * FS), int(0.002 * FS)
        y = modal(self.rng, self.curve(i, pitch, touch), replace(touch, hammer=True))
        rise = np.linspace(0, 1, n)
        self.x[i:i + n] *= 1 - rise
        self.x[i + n:] = 0
        y[:n] *= rise
        self.x[i:i + len(y)] += y
        self.x[i:i + n] += scrape(self.rng, touch.level * 0.05, 2)[:n]

    # TRLC-LINKS: REQ-SND-860
    def damp(self, t, ms=25):
        i, n = int(t * FS), int(ms * FS / 1000)
        self.x[i:] *= np.exp(-np.arange(len(self.x) - i) / (n / 4))


# TRLC-LINKS: REQ-SND-860
def finish(rng, x):
    """Pickup, amplifier noise at -72 dBFS and mains hum at -70; the end is faded."""
    n = len(x)
    t = np.arange(n) / FS
    x = pickup_filter(x)
    x[-960:] *= np.linspace(1, 0, 960)
    hum = np.sin(2 * np.pi * 50 * t) + 0.5 * np.sin(2 * np.pi * 150 * t)
    return x + 10 ** (-72 / 20) * rng.standard_normal(n) + 10 ** (-70 / 20) * hum
