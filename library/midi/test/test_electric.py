# ENGMODEL-OWNER-UNIT: FU-SND-GUITAR-MIDI
# SPDX-License-Identifier: GPL-3.0-or-later
"""The rules for the labels of electric.py, on a small data set of synthesised strings."""
import tempfile
import unittest
from itertools import pairwise
from pathlib import Path

import electric
import mido
import numpy as np
from cases import make
from pluck import FS, GUITAR
from recordings import ABOVE, attack
from scipy.io import wavfile
from scipy.signal import sawtooth, sosfiltfilt

LATE = 0.03
SECOND = 960                 # ticks: 120 beats a minute


# TRLC-LINKS: REQ-SND-862
def write(folder, x, labels):
    """labels: onset, end, note."""
    for d in ('midi', 'audio/directinput'):
        (folder / d).mkdir(parents=True)
    wavfile.write(folder / 'audio/directinput/directinput_X.wav', FS, (x * 32767).astype(np.int16))
    events = sorted([(a, 'note_on', n) for a, _, n in labels] + [(b, 'note_off', n) for _, b, n in labels])
    now, track = 0, mido.MidiTrack()
    for t, kind, note in events:
        tick = round(t * SECOND)
        track.append(mido.Message(kind, note=note, velocity=80, channel=2, time=tick - now))
        now = tick
    midi = mido.MidiFile(ticks_per_beat=SECOND // 2)
    midi.tracks.append(track)
    midi.save(folder / 'midi/midi_X.mid')
    return folder / 'midi/midi_X.mid'


class Labels(unittest.TestCase):

    # TRLC-LINKS: REQ-SND-862
    @classmethod
    def setUpClass(cls):
        """A staccato line with labels that are 30 ms late, and two faults of a pickup: a blip in the longest
        rest, and a second label for the note after it."""
        cls.case = make('staccato', 1, GUITAR)[9]
        labels = [(n.t + LATE, n.t + LATE + 0.08, n.note) for n in cls.case.truth]
        last, after = max(pairwise(cls.case.truth), key=lambda pair: pair[1].t - pair[0].t)
        blip, twin = last.t + LATE + 0.12, after.t + LATE + 0.01
        labels += [(blip, blip + 0.01, 70), (twin, twin + 0.04, 71)]
        with tempfile.TemporaryDirectory() as tmp:
            cls.found = electric.load(write(Path(tmp), cls.case.x, labels))

    # TRLC-LINKS: REQ-SND-861
    def test_onsets_are_those_of_the_strings(self):
        self.assertAlmostEqual(self.found.labels.offset, LATE, delta=0.006)
        self.assertEqual([n.pitch for n in self.found.notes], [n.note for n in self.case.truth])
        late = [n.onset - t.t for n, t in zip(self.found.notes, self.case.truth, strict=True)]
        self.assertLess(np.abs(late).max(), 0.006, 'the pick touches the string up to 6 ms before it lets go')
        self.assertTrue(all(n.attack and n.gap and n.alone for n in self.found.notes))

    # TRLC-LINKS: REQ-SND-862
    def test_faults_are_taken_out_and_counted(self):
        done = self.found.labels
        self.assertEqual((done.given, done.dropped, done.joined), (len(self.case.truth) + 2, 1, 1))
        self.assertEqual(len(self.found.others['raw labels']), done.given)

    # TRLC-LINKS: REQ-SND-861
    def test_a_note_on_a_ringing_string_is_joined(self):
        case = make('fast', 1, GUITAR)[9]
        labels = [(n.t, n.t + 0.06, n.note) for n in case.truth]
        with tempfile.TemporaryDirectory() as tmp:
            notes = electric.load(write(Path(tmp), case.x, labels)).notes
        self.assertGreater(np.mean([not n.gap for n in notes[1:]]), 0.5)

    # TRLC-LINKS: REQ-SND-862
    def test_players(self):
        """Nothing of the proof is among the files that may be looked at."""
        seen, proof = ({p for paths in electric.files(Path(), kind).values() for p in paths} for kind in (False, True))
        self.assertEqual({p.parts[0][:2] for p in seen}, {'P1', 'P2'})
        self.assertEqual({p.parts[0][:2] for p in proof}, {'P3'})


class Attacks(unittest.TestCase):
    """A tone of 100 Hz that is picked at 0.1 s, and what stands before or after its attack."""

    # TRLC-LINKS: REQ-SND-861
    def found(self, level, steepest=False):
        """In ms after 0.1 s; `level` gives the envelope for the time after it."""
        t = np.arange(round(0.3 * FS)) / FS - 0.1
        return 1000 * (attack(sosfiltfilt(ABOVE, level(t) * sawtooth(200 * np.pi * (t - 0.001))), 0.12, steepest)[0] - 0.1)

    # TRLC-LINKS: REQ-SND-861
    def test_the_first_of_two_rises(self):
        """The second is the steeper one: it comes out of a short silence and is louder."""
        twice = np.vectorize(lambda t: 0.0 if t < 0 or 0.036 < t < 0.04 else 0.7 if t < 0.04 else 1.0)
        self.assertAlmostEqual(self.found(twice), 0, delta=4)
        self.assertGreater(self.found(twice, steepest=True), 30)

    # TRLC-LINKS: REQ-SND-861
    def test_a_pick_that_damps_first(self):
        """Its click is as loud as the note, and then the string is silent for 35 ms."""
        self.assertAlmostEqual(self.found(np.vectorize(lambda t: float(t >= 0 or -0.045 < t < -0.035))), 0, delta=4)

    # TRLC-LINKS: REQ-SND-861
    def test_a_soft_tone_before_the_pick(self):
        """It is 10 dB softer, so it is not the attack."""
        self.assertAlmostEqual(self.found(np.vectorize(lambda t: 1.0 if t >= 0 else 0.3 if t > -0.04 else 0.0)), 0, delta=4)


if __name__ == '__main__':
    unittest.main()
