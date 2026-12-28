# ENGMODEL-OWNER-UNIT: FU-SND-GUITAR-MIDI
# SPDX-License-Identifier: GPL-3.0-or-later
"""Runs guitar-to-midi.c on the PC and scores its events against the played notes.

A played note is matched with the first note on from `early` before to 100 ms after it.
  latency  note on minus onset, to the end of the block that decided; the converters' and the
           instrument's own latency are not included
  missed   no note on
  wrong    the first note on has another number (octave: 12 or 24 semitones off)
  extra    note ons that match nothing
"""
import subprocess
from collections import namedtuple
from pathlib import Path

import numpy as np

FS = 48000
BLOCK = 32
HERE = Path(__file__).resolve().parent
ENGINE = HERE.parents[2] / 'crates/soundpack/abi'
LATEST = {'low_E': 30, 'A': 25, 'D': 20, 'G': 16, 'B': 15, 'high_E': 15}  # ms until 95 % of the notes on: REQ-SND-861, REQ-SND-898
LATE = 0.1
Event = namedtuple('Event', 't kind value velocity')


class Converter:
    """guitar-to-midi.c with a set of parameters (index: value)."""

    # TRLC-LINKS: REQ-SND-860
    def __init__(self, directory, params=()):
        self.exe = Path(directory) / 'gmidi'
        self.params = ['%d=%g' % p for p in dict(params).items()]
        if not self.exe.exists():
            subprocess.run(['cc', '-O2', '-I', str(ENGINE), str(HERE / 'gmidi_host.c'), '-o',
                            str(self.exe)], check=True)

    # TRLC-LINKS: REQ-SND-860
    def events(self, x, *more):
        x = np.concatenate([x, np.zeros(FS // 5)]).astype(np.float32)
        r = subprocess.run([str(self.exe), *self.params, *more], capture_output=True, check=True,
                           input=x[:len(x) // BLOCK * BLOCK].tobytes())
        rows = [line.split() for line in r.stdout.decode().splitlines()]
        return [Event(int(t) / FS, k, float(a), float(v)) for t, k, a, v in rows]


class Score:
    """Counts over any number of cases."""

    HEAD = '%-18s %5s %6s %6s %6s %7s %7s %7s %5s %6s' % (
        'case', 'notes', 'med ms', 'p95 ms', 'max ms', 'missed', 'wrong', 'octave', 'extra',
        'vel r')

    # TRLC-LINKS: REQ-SND-862
    def __init__(self, early=0.005):
        self.early = early
        self.n = self.missed = self.wrong = self.octave = self.extra = 0
        self.latency, self.levels, self.right, self.log = [], [], [], []

    # TRLC-LINKS: REQ-SND-862
    def add(self, name, events, truth):
        """Scores one signal."""
        ons = [e for e in events if e.kind == 'on']
        ends = [*(n.t + 0.003 for n in truth[1:]), np.inf][:len(truth)]
        for note, end in zip(truth, ends, strict=True):
            hit = self.match(ons, note, end)
            self.judge(name, note, hit)
            if hit:
                ons.remove(hit)
        stray = [e for e in ons if not passing(e, truth)]
        self.extra += len(stray)
        self.log += ['%s: extra %d at %.3f' % (name, e.value, e.t) for e in stray]

    # TRLC-LINKS: REQ-SND-862
    def match(self, ons, note, end):
        """The note on that answers a played note, or None."""
        last = min(note.t + LATE, end)
        near = [e for e in ons if note.t - self.early <= e.t <= last]
        return next((e for e in near if e.value == note.note or e.value not in note.allow), None)

    # TRLC-LINKS: REQ-SND-861, REQ-SND-862, REQ-SND-864
    def judge(self, name, note, hit):
        self.n += 1
        if hit is None:
            self.missed += 1
            self.log.append('%s: missed %d at %.3f (%s)' % (name, note.note, note.t, note.kind))
        elif hit.value != note.note:
            self.wrong += 1
            self.octave += abs(hit.value - note.note) in (12, 24)
            self.log.append('%s: %d instead of %d at %.3f (%s)' % (
                name, hit.value, note.note, note.t, note.kind))
        else:
            self.latency.append(1000 * (hit.t - note.t))
            self.right.append(note)
            self.levels.append((note.level, hit.velocity))

    # TRLC-LINKS: REQ-SND-861
    def late(self, percent):
        """A percentile of the latency in ms."""
        return float(np.percentile(self.latency, percent)) if self.latency else float('nan')

    # TRLC-LINKS: REQ-SND-864
    def velocity_r(self):
        """Correlation of the velocity with the picking level in dB."""
        v = np.array([x for x in self.levels if x[0] > 0])
        if len(v) < 6 or np.ptp(v[:, 0]) == 0 or np.ptp(v[:, 1]) == 0:
            return float('nan')
        return float(np.corrcoef(np.log(v[:, 0]), v[:, 1])[0, 1])

    # TRLC-LINKS: REQ-SND-862
    def line(self, name):
        part = 100 / max(1, self.n)
        return '%-18s %5d %6.1f %6.1f %6.1f %6.1f%% %6.1f%% %6.1f%% %5d %6.2f' % (
            name, self.n, self.late(50), self.late(95), self.late(100), self.missed * part,
            self.wrong * part, self.octave * part, self.extra, self.velocity_r())


# TRLC-LINKS: REQ-SND-863
def passing(event, truth):
    """A fret that a slide passes."""
    return any(event.value in n.allow and n.t - 0.5 < event.t < n.t + LATE for n in truth)


# TRLC-LINKS: REQ-SND-863
def played_pitch(events):
    """Times and pitches (note plus bend) of what the instrument would play."""
    note, bend, out = None, 0.0, []
    for e in events:
        note = e.value if e.kind == 'on' else None if e.kind == 'off' else note
        bend = e.value if e.kind == 'bend' else bend
        out.append((e.t, np.nan if note is None else note + bend))
    return np.array(out).reshape(-1, 2)


# TRLC-LINKS: REQ-SND-863
def pitch_at(events, times):
    """The played pitch at some times, nan where nothing sounds."""
    p = played_pitch(events)
    k = np.searchsorted(p[:, 0], times, side='right') - 1
    pitch = np.concatenate([[np.nan], p[:, 1]])
    return pitch[k + 1]


# TRLC-LINKS: REQ-SND-863
def bend_error(events, case):
    """Cents between the played and the true pitch, from 60 ms after the onset on."""
    g = np.arange(0.06, 1.4, 0.002)
    return 100 * np.abs(pitch_at(events, case.truth[0].t + g) - case.curve[(g * FS).astype(int)])
