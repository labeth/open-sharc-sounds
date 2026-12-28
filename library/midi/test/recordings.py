# ENGMODEL-OWNER-UNIT: FU-SND-GUITAR-MIDI
# SPDX-License-Identifier: GPL-3.0-or-later
"""Real guitar for the test: solo recordings of the GuitarSet data set, which are not in the repository;
and what is marked on the notes of any recording. electric.py reads the other data set.

Xi, Bittner, Pauwels, Ye, Bello, "GuitarSet: a dataset for guitar transcription", ISMIR 2018; CC BY
4.0, https://zenodo.org/records/3371780. A directory holds NAME_hex_cln.wav (one channel per string)
beside NAME.jams. The module gets the sum of the six strings, as from a pickup.

What is known of a note: the annotated onsets are late by 11 ms (median; 5 % by more than 32 ms).
So the onset is the steepest rise within 4 ms of the energy of its own string above 300 Hz, near the
annotation. Of 20 notes looked at, all but one of the picked ones sat within about 1 ms of the visible
attack. A note that rises by less than 10 dB has no attack to see (a slur, a soft pick on a ringing
string): it takes the annotated onset less 11 ms and does not count for the latency.

The search for the attack knows nothing of the module: it takes the energy over 2 ms in steps of 1 ms,
and of all rises within 4 ms, from 70 ms before the annotation to 50 ms after it, the one with the
largest ratio times the root of the level it reaches, which is the steepest. An attack often has two
rises some 20 to 50 ms apart; so the attack is the first rise by 10 dB that comes to within 6 dB of the
level that the steepest one reaches, when the string sounds from there on: a pick that first damps the
string gives a rise too, and then silence. The onset is where a quarter of it is done. Until 2026-12-23 the
steepest rise was the attack: `Recording.others` has the notes by that rule, as 'steepest rise'.
"""
import json
from dataclasses import dataclass, field, replace
from itertools import product

import numpy as np
from pluck import FS
from scipy.io import wavfile
from scipy.signal import butter, resample_poly, sosfiltfilt

EXCERPTS = ('BN1-129-Eb', 'BN1-147-Gb', 'BN2-131-B', 'BN2-166-Ab', 'BN3-119-G', 'BN3-154-E', 'Funk1-114-Ab',
            'Funk1-97-C', 'Funk2-108-Eb', 'Funk2-119-G', 'Funk3-112-C#', 'Funk3-98-A', 'Jazz1-130-D',
            'Jazz1-200-B', 'Jazz2-110-Bb', 'Jazz2-187-F#', 'Jazz3-137-Eb', 'Jazz3-150-C',
            'Rock1-130-A', 'Rock1-90-C#', 'Rock2-142-D', 'Rock2-85-F', 'Rock3-117-Bb', 'Rock3-148-C',
            'SS1-100-C#', 'SS1-68-E', 'SS2-107-Ab', 'SS2-88-F', 'SS3-84-Bb', 'SS3-98-C')
SEEN = ('BN1-129-Eb', 'Jazz2-187-F#')     # looked at before the rule was made, of every player
LATE_ANNOTATION = 0.011
ATTACK = 1.2                              # natural logarithm: 10 dB
STEP = 48                                 # samples from one energy to the next; each is taken over two steps
RISE = 4                                  # steps
PERIOD = 15                               # steps: a little more than the longest period, of the low E
REACHED = 0.5                             # of the level after the steepest rise: 6 dB
GAP = 10 ** (-8 / 20)
ABOVE = butter(2, 300, 'hp', fs=FS, output='sos')


@dataclass(frozen=True)
class Played:
    """A note that was played on the guitar."""
    onset: float
    end: float
    pitch: float
    string: int
    level: float             # peak of the first 20 ms
    attack: bool             # its onset can be seen in the energy
    slid: bool               # it begins on another fret
    alone: bool = False
    gap: bool = False        # the level fell by 8 dB before it


@dataclass(frozen=True)
class Labels:
    """What was done to the annotations of a recording."""
    given: int
    dropped: int = 0
    joined: int = 0
    offset: float = 0.0      # s that they were late, one value for the whole recording


@dataclass(frozen=True)
class Recording:
    name: str
    x: np.ndarray
    notes: list
    labels: Labels
    others: dict = field(default_factory=dict)  # the notes under fewer rules, by the name of the ruler


@dataclass(frozen=True)
class String:
    """The signal of one string, whole and above 300 Hz, and the contour of its pitch."""
    number: int
    whole: np.ndarray
    above: np.ndarray
    contour: tuple


# TRLC-LINKS: REQ-SND-862
def files(directory, proof):
    """Those for the development or for the proof (ADR-SND-MIDI-PROOF-SET)."""
    names = [(p, e) for p, e in product(range(6), EXCERPTS)]
    return {'solos': [directory / ('%02d_%s_solo_hex_cln.wav' % (p, e))
                      for p, e in names if (p > 3 and e not in SEEN) == proof]}


# TRLC-LINKS: REQ-SND-861
def first_rise(ratio, reached, steepest):
    """The first rise before the steepest one that belongs to the same attack, else the steepest itself."""
    loud = reached >= REACHED * reached[steepest]
    sounds = np.array([loud[k:k + PERIOD].any() for k in range(steepest)], bool)
    last_silence = int(np.flatnonzero(~sounds)[-1]) + 1 if not sounds.all() else 0
    earlier = np.flatnonzero((ratio >= ATTACK) & loud)
    earlier = earlier[(earlier >= last_silence) & (earlier < steepest - RISE)]
    if not len(earlier):
        return steepest
    near = slice(earlier[0], earlier[0] + RISE)
    return int(earlier[0]) + int(np.argmax(ratio[near] * np.sqrt(reached[near])))


# TRLC-LINKS: REQ-SND-861
def attack(y, t, steepest=False):
    """The onset near t of a string, and by how much its level rises there."""
    first = max(0, int((t - 0.07) * FS))
    y = y[first:int((t + 0.05) * FS) + 2 * STEP]
    energy = np.sqrt(np.convolve(y * y, np.ones(2 * STEP) / (2 * STEP), 'valid')[::STEP]) + 1e-5
    level = np.log(energy)
    ratio = level[RISE:] - level[:-RISE]
    rises = ratio * np.sqrt(energy[RISE:] / energy.max())
    i = int(np.argmax(rises))
    strength = rises[i]
    if not steepest:
        i = first_rise(ratio, energy[RISE:], i)
    begun = level[i:i + RISE + 1] >= 0.75 * level[i] + 0.25 * level[i + RISE]
    return (first + (i + int(np.argmax(begun)) + 1) * STEP) / FS, strength


# TRLC-LINKS: REQ-SND-862
def begins_elsewhere(note, contour):
    """The contour of the pitch is more than 0.6 semitones off the annotated note for 30 ms in a row
    within the first 60 ms."""
    times, pitches = contour
    near = (times >= note['time']) & (times <= note['time'] + 0.06)
    off = np.abs(pitches[near] - note['value']) > 0.6
    runs = np.diff(np.flatnonzero(np.concatenate([[True], ~off, [True]]))) - 1
    return runs.max() * np.median(np.diff(times)) >= 0.03 if off.any() else False


# TRLC-LINKS: REQ-SND-862
def contour_of(data):
    voiced = np.array([v['voiced'] and v['frequency'] > 0 for v in data['value']], bool)
    hertz = np.array([v['frequency'] for v in data['value']], float)[voiced]
    return np.array(data['time'], float)[voiced], 69 + 12 * np.log2(hertz / 440)


# TRLC-LINKS: REQ-SND-861, REQ-SND-862, REQ-SND-864
def played(note, string, steepest=False):
    onset, rise = attack(string.above, note['time'], steepest)
    onset = onset if rise >= ATTACK else note['time'] - LATE_ANNOTATION
    return Played(onset, note['time'] + note['duration'], note['value'], string.number,
                  first_peak(string.whole, onset), bool(rise >= ATTACK), begins_elsewhere(note, string.contour))


# TRLC-LINKS: REQ-SND-864
def first_peak(x, onset):
    return float(np.abs(x[int(max(0, onset) * FS):][:FS // 50]).max())


# TRLC-LINKS: REQ-SND-862
def is_alone(note, notes):
    """No note of another string sounds within it or in the 100 ms before it; 30 ms do not count,
    because the annotation is no more exact than that."""
    return not any(o.string != note.string and o.onset < note.end - 0.03 and o.end > note.onset - 0.07
                   for o in notes)


# TRLC-LINKS: REQ-SND-861
def after_a_gap(x, onset):
    """The level, taken over 15 ms, falls to 8 dB under that of the new note in the 60 ms before it."""
    n, at = int(0.015 * FS), int(onset * FS)
    power = np.convolve(x[max(0, at - 4 * n):at + 2 * n] ** 2, np.ones(n) / n, 'valid')
    before = max(1, len(power) - 2 * n)
    return bool(power[:before].min() < GAP ** 2 * power[before:].max())


# TRLC-LINKS: REQ-SND-861, REQ-SND-862
def marked(x, notes):
    """In order, with the marks that depend on the other notes and on the whole signal."""
    return [replace(n, alone=is_alone(n, notes), gap=after_a_gap(x, n.onset))
            for n in sorted(notes, key=lambda n: n.onset)]


# TRLC-LINKS: REQ-SND-862
def load(path):
    """The sum of the strings, peaks at -6 dBFS, and its notes in order."""
    rate, x = wavfile.read(path)
    x = resample_poly(x / np.iinfo(x.dtype).max, FS // 300, rate // 300)
    with open(path.with_name(path.name.replace('_hex_cln.wav', '.jams'))) as fh:
        found = json.load(fh)['annotations']
    gain = 0.5 / np.abs(x.sum(1)).max()
    contours = [contour_of(a['data']) for a in found if a['namespace'] == 'pitch_contour']
    notes, old = [], []
    for s, data in enumerate(a['data'] for a in found if a['namespace'] == 'note_midi'):
        y = gain * x[:, s]
        string = String(s, y, sosfiltfilt(ABOVE, y), contours[s])
        notes += [played(o, string) for o in data]
        old += [played(o, string, steepest=True) for o in data]
    x = (gain * x.sum(1)).astype(np.float32)
    return Recording(path.name.replace('_hex_cln.wav', ''), x, marked(x, notes), Labels(len(notes)),
                     {'steepest rise': marked(x, old)})
