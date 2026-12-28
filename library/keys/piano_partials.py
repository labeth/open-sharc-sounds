# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
# SPDX-License-Identifier: GPL-3.0-or-later
"""Makes piano-partials.h from recordings of single notes: python3 piano_partials.py ARCHIVE

ARCHIVE is SalamanderGrandPianoV3_44.1khz16bit.tar.bz2 from https://archive.org/details/SalamanderGrandPianoV3; it is
not in the repository. Alexander Holm recorded the piano. "As of 4.3.2022, this is now public domain!" says his page,
https://rytmenpinne.wordpress.com/sounds-and-such/salamander-grandpiano/; the archive itself still says CC BY 3.0.

For each note the partials are looked for in a spectrum of 3 s, from the lowest up; stiffness is fitted on the way. The
level of each over time comes from a window that is wide enough to keep its neighbours out. Two decays, seen through that
window, are fitted to the median over five velocities. Where the recording says little, the fit stays near the curves of
piano.c. What a tuner would even out, one key against its neighbours, is taken out at the end. The stiffness of the wound
strings, which follows no curve, goes to piano-wound.h."""
import hashlib
import re
import sys
import tarfile
import tempfile
import textwrap
import wave
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path
from typing import NamedTuple

import numpy as np
from scipy.optimize import least_squares

ARCHIVE = 'fe595c7722b70860e6377f82948d1c0cfcf27ecebf500dc79534408a78a62892'  # SHA-256
FOLDER = 'SalamanderGrandPianoV3_44.1khz16bit/44.1khz16bit'
FS = 44100
HEADER = Path(__file__).with_name('piano-partials.h')
WOUND_HEADER = HEADER.with_name('piano-wound.h')
LAYERS = {5: 45, 8: 60, 11: 84, 14: 108, 16: 125}      # of the recordings, and their MIDI velocity
NOTES = range(21, 109, 3)
SIZE = 1 << 18                                         # of a spectrum
STEP = FS / SIZE
HOP = 441                                              # samples between two levels
WIDTH = {'measured_at': 100, 'measured': 108, 'wound': 100}    # of the lines in the headers
WOUND = 14                                             # notes from the lowest on whose stiffness is kept
PAIRED = 16                                            # the partials up to here have two decays, as SLOW in piano.c
LIMITS = np.array([31.5, 3.15, 3.15, 31.5])            # of what a byte holds, in the units of `UNITS`
UNITS = (4, 40, 40, 4)
LEAST = 9                                              # dB that a level must stand above the noise


class Partial(NamedTuple):
    """One, or arrays of many."""
    note: int
    number: int
    frequency: float


class Track(NamedTuple):
    """A partial in one recording."""
    partial: Partial
    levels: np.ndarray


class Fit(NamedTuple):
    partial: Partial
    level: float                                       # dB over the curve
    fast: float                                        # logarithms of dB per second
    slow: float
    late: float                                        # dB, the slow part against the whole


# TRLC-LINKS: REQ-SND-880
def place(partial):
    """The two variables of the curves."""
    return (partial.note - 60) * 0.025, np.log2(partial.frequency / 440) / 4


# TRLC-LINKS: REQ-SND-880
def level_curve(partial, velocity=0.7):
    """Level in dB as in tone_of and partials of piano.c. The terms with v are those from before the table was made;
    piano.c had them fitted anew afterwards. They move the five velocities, hardly their median."""
    u, x = place(partial)
    v = np.clip(velocity, 0.2, 1) - 0.7
    c0 = (-22.5 + u * (23.8 + u * (23.3 + 15.1 * u)) + v * (17.1 - 17.9 * v - 4.7 * u)
          + 20 * np.maximum(u - 0.6, 0) + 14 * np.minimum(u + 0.6, 0))
    c1 = -27.6 + u * (-33.3 - 41 * u) + v * (24.5 - 7.5 * v)
    c2 = -2.7 + 21 * u + 2.6 * v
    return c0 + x * (c1 + x * (c2 - 17.5 * x)) + 5 * np.log10(np.sin(0.376991118 * partial.number) ** 2 + 0.06)


# TRLC-LINKS: REQ-SND-880
def decay_curves(partial):
    """Logarithms of the first and the second decay, and the level of the second, as in piano.c."""
    u, x = place(partial)
    fast = 2.95 + u * (1.51 + u * (-0.04 - 0.30 * u)) + x * ((0.24 - 0.81 * u) + x * 1.11)
    slow = 1.15 + u * (0.5 + u * (0.4 - 0.14 * u)) + x * ((0.75 + 0.42 * u) + x * 0.77)
    late = -17.8 + u * (-17.1 + u * (4.6 + 7.2 * u)) + x * (0.3 + 4.7 * u + 1.2 * x)
    return np.where(partial.number > PAIRED, 0.5 * (fast + slow), fast), slow, late


# TRLC-LINKS: REQ-SND-880
def name_of(note, layer):
    return '%s%dv%d.wav' % ({0: 'C', 3: 'D#', 6: 'F#', 9: 'A'}[note % 12], note // 12 - 1, layer)


# TRLC-LINKS: REQ-SND-880
def unpack(archive, directory):
    """The recordings of the notes and layers that are measured, from the very archive that the table was made of."""
    with archive.open('rb') as f:
        if hashlib.file_digest(f, 'sha256').hexdigest() != ARCHIVE:
            sys.exit('%s is not the archive that the table is made of' % archive)
    wanted = {'%s/%s' % (FOLDER, name_of(note, layer)) for note in NOTES for layer in LAYERS}
    with tarfile.open(archive) as tar:
        tar.extractall(directory, (m for m in tar if m.name in wanted), filter='data')


# TRLC-LINKS: REQ-SND-880
def recorded(directory, note, layer):
    """One recording, both channels together, from the stroke on."""
    with wave.open(str(directory / name_of(note, layer))) as w:
        x = np.frombuffer(w.readframes(w.getnframes()), '<i2').reshape(-1, w.getnchannels()).mean(1) / 32768
    loud = np.abs(x)
    return x[max(0, np.flatnonzero(loud > loud.max() * 0.02)[0] - 20):]


# TRLC-LINKS: REQ-SND-880
def spectrum(x):
    """Magnitudes over 3 s, SIZE points apart by FS / SIZE."""
    length = min(len(x), SIZE // 2)
    part = x[1000:1000 + length]
    return np.abs(np.fft.rfft(part * np.hanning(length)[:len(part)], SIZE))


# TRLC-LINKS: REQ-SND-880
def peak_near(s, f, pitch):
    """The frequency of the highest point near f, or None where nothing stands out."""
    near = min(pitch * 0.35, max(pitch * 0.08, f * 0.006))
    first = int((f - near) / STEP)
    i = first + int(np.argmax(s[first:int((f + near) / STEP) + 2]))
    around = s[max(0, int((f - pitch * 0.5) / STEP)):int((f + pitch * 0.5) / STEP)]
    return i * STEP if s[i] > 6 * np.median(around) else None


# TRLC-LINKS: REQ-SND-880
def string_of(seen, guess):
    """Pitch and stiffness of the string that has the partials {number: frequency}; the guess, if they are too few."""
    if len(seen) < 3:
        return guess
    n = np.array(list(seen), float)
    slope, square = np.polyfit(n * n, (np.array(list(seen.values())) / n) ** 2, 1, w=n ** 0.5)
    return (np.sqrt(square), max(1e-6, slope / square)) if square > 0 else guess


# TRLC-LINKS: REQ-SND-880
def frequencies(x, note):
    """The pitch of the string without stiffness, and {number: frequency} of the partials that can be seen."""
    s, seen = spectrum(x), {}
    pitch, stiff = 440 * 2 ** ((note - 69) / 12), 3e-4 if note < 80 else 2e-3
    for k in range(1, 120):
        f = k * pitch * np.sqrt(1 + stiff * k * k)
        if f > 14000:
            break
        found = peak_near(s, f, pitch)
        if found is not None:
            seen[k] = found
            pitch, stiff = string_of(seen, (pitch, stiff))
    return pitch, seen


# TRLC-LINKS: REQ-SND-880
def window_seconds(pitch):
    return 1.6 / min(pitch * 0.4, 60)


# TRLC-LINKS: REQ-SND-880
def tracks(x, note):
    """The pitch, and the level of each partial every 10 ms."""
    pitch, seen = frequencies(x, note)
    size = int(FS / min(pitch * 0.4, 60) * 1.6)
    window = np.hanning(size) / np.hanning(size).sum()
    steps = min((len(x) - size) // HOP, 1200)
    t = np.arange(len(x)) / FS
    out = []
    for number, f in seen.items():
        z = x * np.exp(-2j * np.pi * f * t)
        tone = np.array([(z[i * HOP:i * HOP + size] * window).sum() for i in range(steps)])
        out.append(Track(Partial(note, number, f), 20 * np.log10(2 * np.abs(tone) + 1e-9)))
    return pitch, out


# TRLC-LINKS: REQ-SND-880
def over_noise(y):
    """The levels until the first one, after 80 ms, that sinks into the noise or 62 dB under the peak."""
    noise = np.median(y[-40:]) if len(y) > 300 else -110
    y = np.where(y > max(noise + LEAST, y.max() - 62), y, np.nan)
    lost = np.flatnonzero(np.isnan(y[8:]))
    if len(lost):
        y[8 + lost[0]:] = np.nan
    return y


# TRLC-LINKS: REQ-SND-880
def median_of(curves):
    """Times and levels of the median, where at least two velocities have one; None if it is too short."""
    size = max(map(len, curves))
    y = np.array([np.pad(c, (0, size - len(c)), constant_values=np.nan) for c in curves])
    known = np.flatnonzero(np.isfinite(y).sum(0) >= 2)
    if len(known) < 4:
        return None
    return known * HOP / FS, np.nanmedian(y[:, known], 0)


# TRLC-LINKS: REQ-SND-880
class Decays:
    """The two decays of a partial, seen through the window of `tracks`."""

    # TRLC-LINKS: REQ-SND-880
    def __init__(self, curve, reach, *, single):
        t, y = curve
        self.y, self.single, self.reach = y, single, reach
        self.window = np.hanning(41) / np.hanning(41).sum()
        self.at = t[:, None] + np.linspace(0, reach, 41) - 20 / FS
        self.weight = np.where(t < 0.15, 2.0, 1.0) / np.sqrt(1 + t / 0.3)
        if single:
            self.weight *= np.where(y > y.max() - 30, 1, 0.2)
        self.first_fall = max(1, (y[0] - y[-1]) / max(0.05, t[-1] - t[0]))

    # TRLC-LINKS: REQ-SND-880
    def falling(self, rate):
        return (np.where(self.at >= 0, np.exp(-np.maximum(self.at, 0) * np.exp(rate) * 0.115129), 0) * self.window).sum(1)

    # TRLC-LINKS: REQ-SND-880
    def levels(self, p):
        if self.single:
            return p[0] + 20 * np.log10(self.falling(p[1]) + 1e-9)
        slow = 10 ** (min(p[3], -1) / 20)
        return p[0] + 20 * np.log10((1 - slow) * self.falling(p[1]) + slow * self.falling(p[2]) + 1e-9)

    # TRLC-LINKS: REQ-SND-880
    def fitted(self, expected):
        """Level, both decays and the late level; far from what is expected only where the recording asks for it."""
        low, high = np.array([-90, -1.6, -1.8, -45]), np.array([60, 6.9, 5.5, -1])
        pull = np.sqrt(len(self.y)) / np.array([1e9, 0.5, 0.4, 6])
        s = self.first_fall
        best = None
        for a, b, late in ((s * 2, s * 0.6, -10), (s * 4, s * 0.8, -15), (s * 1.2, s, -3)):
            start = np.clip([self.y[0] + 0.5 * self.reach * s, np.log(a), np.log(b), late], low + 0.01, high - 0.01)
            found = least_squares(lambda p: np.concatenate([(self.levels(p) - self.y) * self.weight, (p - expected) * pull]),
                                  start, bounds=(low, high), loss='soft_l1', f_scale=2.0)
            if best is None or found.cost < best.cost:
                best = found
        level, fast, slow, late = best.x
        if not self.single and fast < slow:
            return level, slow, fast, 20 * np.log10(1 - 10 ** (min(late, -1) / 20))
        return level, fast, slow, late


# TRLC-LINKS: REQ-SND-880
def curves_of(directory, note):
    """{number: (partial, seconds of the window, levels beside the curve at each velocity)}"""
    out = {}
    for layer, velocity in LAYERS.items():
        pitch, found = tracks(recorded(directory, note, layer), note)
        for partial, levels in found:
            before = out[partial.number][2] if partial.number in out else []
            curve = over_noise(levels) - level_curve(partial, velocity / 127)
            out[partial.number] = partial, window_seconds(pitch), [*before, curve]
    return out


# TRLC-LINKS: REQ-SND-880
def fits(task):
    """All partials of one note that two velocities show long enough."""
    curves = curves_of(*task)
    medians = [(partial, reach, median_of(levels)) for _, (partial, reach, levels) in sorted(curves.items()) if len(levels) >= 2]
    return [Fit(partial, *Decays(median, reach, single=partial.number > PAIRED).fitted([0, *decay_curves(partial)]))
            for partial, reach, median in medians if median is not None]


# TRLC-LINKS: REQ-SND-880
def trend(values):
    """A line through the neighbours of each note, weighted by a bell of 6 semitones."""
    notes = np.array(NOTES)
    out = []
    for note in notes:
        near = np.exp(-0.25 * ((note - notes) / 6) ** 2)
        out.append([np.polyfit(notes, column, 1, w=near) @ [note, 1] for column in values.T])
    return np.array(out)


# TRLC-LINKS: REQ-SND-880
def beside_curves(found):
    """What each partial has beside the curves: rows of level, first decay, second decay, late level."""
    every = Partial(*np.array([f.partial for f in found]).T)
    values = np.array([f[1:] for f in found])
    smooth = level_curve(every)
    rest = values - np.stack([np.full(len(found), np.median(values[every.number < 20, 0])),
                              *decay_curves(every)], 1)
    rest[every.number > PAIRED, 2:] = 0
    keys = []
    for n in NOTES:
        i = every.note == n
        power = 10 ** ((smooth[i] + rest[i, 0]) / 10)
        share = power / power.sum()
        keys.append([10 * np.log10(power.sum() / (10 ** (smooth[i] / 10)).sum()), share @ rest[i, 1], share @ rest[i, 2]])
    keys = np.array(keys)
    even = trend(keys)
    keys[:, 0] += even[:, 0].mean()                    # no louder on the whole than the curves
    for n, own in zip(NOTES, keys - even, strict=True):
        rest[every.note == n, :3] -= own
    return np.clip(rest, -LIMITS, LIMITS)


# TRLC-LINKS: REQ-SND-880
def packed(found, rest):
    """Where each note begins, and a word for each partial."""
    words, at = [], [0]
    for note in NOTES:
        rows = {f.partial.number: r for f, r in zip(found, rest, strict=True) if f.partial.note == note}
        for number in range(1, max(rows) + 1):
            row = np.round(rows[number] * UNITS).astype(int) if number in rows else [-128, 0, 0, 0]
            words.append(sum((int(b) & 255) << (8 * i) for i, b in enumerate(row)))
        at.append(len(words))
    return at, words


# TRLC-LINKS: REQ-SND-880
def stiffness(task):
    """Of the string of one note: the median over the velocities."""
    directory, note = task
    found = (frequencies(recorded(directory, note, layer), note) for layer in LAYERS)
    return float(np.median([string_of(seen, (pitch, 0))[1] for pitch, seen in found]))


# TRLC-LINKS: REQ-SND-880
def written(header, tables):
    """The header with these tables, {name: numbers as they stand in C}, in the place of its own."""
    for name, numbers in tables.items():
        rows = textwrap.fill(', '.join(numbers), width=WIDTH[name], initial_indent='    ', subsequent_indent='    ')
        table = '%s[%d] = {\n%s\n};' % (name, len(numbers), rows)
        header = re.sub(r'\b%s\[\d+\] = \{.*?\};' % name, lambda _, table=table: table, header, flags=re.S)
    return header


# TRLC-LINKS: REQ-SND-880
def main():
    with tempfile.TemporaryDirectory() as directory, ProcessPoolExecutor() as pool:
        unpack(Path(sys.argv[1]), directory)
        tasks = [(Path(directory) / FOLDER, note) for note in NOTES]
        wound = list(pool.map(stiffness, tasks[:WOUND]))
        found = [f for note in pool.map(fits, tasks) for f in note]
    at, words = packed(found, beside_curves(found))
    tables = {HEADER: {'measured_at': [str(i) for i in at], 'measured': ['0x%08xu' % w for w in words]},
              WOUND_HEADER: {'wound': ['%.2ef' % b for b in wound]}}
    for path, numbers in tables.items():
        path.write_text(written(path.read_text(), numbers))


if __name__ == '__main__':
    main()
