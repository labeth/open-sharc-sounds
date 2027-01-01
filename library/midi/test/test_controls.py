# ENGMODEL-OWNER-UNIT: FU-SND-GUITAR-MIDI
# SPDX-License-Identifier: GPL-3.0-or-later
"""Each control of guitar to MIDI does what its name says, and each preset plays."""
import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import cases
from pluck import BASS, GUITAR, Line, Touch, finish
from scoring import HERE, Converter

D = GUITAR[2]


# TRLC-LINKS: REQ-SND-888
def labels():
    """The controls in the order of their parameters."""
    pages = json.loads((HERE.parent / 'guitar-to-midi.ui.json').read_text())['ui']
    found = []
    while pages:
        item = pages.pop(0)
        pages = item.get('items', []) + pages
        if 'min' in item:
            found.append(item['label'])
    return found


# TRLC-LINKS: REQ-SND-888
def plucked(note, level=0.3, seconds=1.5):
    """On the highest string that has the note."""
    string = max(s for s in (*BASS, *GUITAR) if s <= note)
    line = Line(np.random.default_rng(2), seconds)
    line.pluck(0.25, note, Touch(string, level, length=seconds))
    return finish(np.random.default_rng(4), line.x)


# TRLC-LINKS: REQ-SND-888
def bent(by=2.0):
    """A tone that rises by some semitones and stays there."""
    t = np.arange(72000) / 48000
    note = 60 + by * np.clip((t - 0.5) / 0.3, 0, 1)
    phase = 2 * np.pi * np.cumsum(440 * 2 ** ((note - 69) / 12)) / 48000
    return (t > 0.1) * sum(0.2 / k * np.sin(k * phase) for k in (1, 2, 3))


# TRLC-LINKS: REQ-SND-878
def ons(events):
    return sum(e.kind == 'on' for e in events)


class Controls(unittest.TestCase):

    # TRLC-LINKS: REQ-SND-888
    @classmethod
    def setUpClass(cls):
        tmp = tempfile.TemporaryDirectory()
        cls.addClassCleanup(tmp.cleanup)
        cls.tmp = tmp.name
        cls.names = labels()

    # TRLC-LINKS: REQ-SND-888
    def play(self, x, *more, **controls):
        return Converter(self.tmp, {self.names.index(k): v for k, v in controls.items()}).events(x, *more)

    # TRLC-LINKS: REQ-SND-888
    def first(self, x, **controls):
        return next(e for e in self.play(x, **controls) if e.kind == 'on')

    # TRLC-LINKS: REQ-SND-888
    def test_octave_moves_the_notes(self):
        for octave in range(-3, 4):
            ev = self.play(plucked(55), Octave=octave)
            self.assertEqual({e.value for e in ev if e.kind != 'bend'}, {55 + 12 * octave})

    # TRLC-LINKS: REQ-SND-888
    def test_tuning_is_the_pitch_of_a(self):
        for tuning, off in ((440, 0), (430, 39.8), (450, -38.9)):
            bends = [e.value for e in self.play(plucked(57), Tuning=tuning, Pitch=2) if e.kind == 'bend']
            self.assertAlmostEqual(100 * np.median(bends or [0]), off, delta=6)

    # TRLC-LINKS: REQ-SND-863
    def test_a_note_starts_at_its_bent_pitch(self):
        """The bend goes out before the note on, or the synthesiser would start out of tune."""
        ev = self.play(plucked(57), Tuning=450, Pitch=2)
        self.assertEqual([e.kind for e in ev[:2]], ['bend', 'on'])

    # TRLC-LINKS: REQ-SND-863, REQ-SND-888
    def test_pitch_sends_steps_bends_or_everything(self):
        steps = self.play(bent(), Pitch=0)
        self.assertEqual([e for e in steps if e.kind == 'bend'], [])
        for pitch in (1, 2):
            ev = self.play(bent(), Pitch=pitch)
            self.assertEqual([e.value for e in ev if e.kind == 'on'], [60])
            self.assertAlmostEqual([e.value for e in ev if e.kind == 'bend'][-1], 2, delta=0.1)

    # TRLC-LINKS: REQ-SND-863, REQ-SND-888
    def test_only_everything_follows_a_small_error(self):
        """10 cents are the natural error of a finger."""
        small = {pitch: [e.value for e in self.play(bent(0.1), Pitch=pitch) if e.kind == 'bend'] for pitch in (1, 2)}
        self.assertEqual(small[1], [])
        self.assertAlmostEqual((small[2] or [0])[-1], 0.1, delta=0.02)

    # TRLC-LINKS: REQ-SND-888
    def test_thru_is_the_level_of_the_guitar(self):
        x = plucked(55)
        for thru in (0, 0.5, 1):
            (last,) = (e for e in self.play(x, '--thru', Thru=thru) if e.kind == 'out')
            self.assertAlmostEqual(last.value, thru * np.abs(x).max(), delta=0.02)

    # TRLC-LINKS: REQ-SND-864, REQ-SND-888
    def test_sensitivity_dynamics_and_softest_shape_the_velocity(self):
        soft, hard = plucked(55, 0.03), plucked(55, 0.3)
        self.assertGreater(self.first(soft, Sensitivity=1).velocity, self.first(soft, Sensitivity=0).velocity + 0.2)
        steps = [self.first(hard, Dynamics=d).velocity - self.first(soft, Dynamics=d).velocity for d in (0, 0.5, 1)]
        self.assertEqual(steps[0], 0)
        self.assertGreater(steps[1], 0.1)
        self.assertGreater(steps[2], steps[1] + 0.1)
        self.assertGreaterEqual(self.first(soft, Softest=0.8).velocity, 0.8)

    # TRLC-LINKS: REQ-SND-879, REQ-SND-888
    def test_hold_lets_a_fading_note_last(self):
        ends = [next(e.t for e in self.play(plucked(43, seconds=6), Hold=h) if e.kind == 'off') for h in (0, 0.5, 1)]
        self.assertGreater(ends[1], ends[0] + 0.3)
        self.assertGreater(ends[2], ends[1])

    # TRLC-LINKS: REQ-SND-861, REQ-SND-888
    def test_speed_decides_earlier(self):
        slow, fast = (np.mean([self.first(plucked(n), Speed=s).t for n in range(40, 50)]) for s in (0, 1))
        self.assertGreater(slow, fast + 0.003)

    # TRLC-LINKS: REQ-SND-861
    def test_a_window_is_as_long_as_by_exact_numbers(self):
        """Also with a Speed that is a hair off, for the unit computes with longer numbers than this computer."""
        listed = subprocess.run([Converter(self.tmp).exe, '--windows'], capture_output=True, check=True, text=True)
        rows = [[int(n) for n in line.split()] for line in listed.stdout.splitlines()]
        self.assertGreater(len(rows), 3 * 101 * 190)
        self.assertEqual([r for r in rows if r[2] != max(36, r[1] * (11500 - 60 * r[0]) // 10000 + 14)], [])

    # TRLC-LINKS: REQ-SND-888, REQ-SND-889
    def test_joined_checks_that_the_string_was_not_stopped(self):
        """A finger stops the string, which gives a short pitch in its last moment; a new note goes on."""
        for stopped in (True, False):
            line = Line(np.random.default_rng(2), 2.0)
            line.pluck(0.25, D + 2, Touch(D, 0.3))
            line.legato(0.5, D + 7, Touch(D, 0.15))
            if stopped:
                line.damp(0.512, ms=8)
            checked, at_once = (self.play(line.x, Joined=v) for v in (0, 1))
            self.assertEqual((ons(checked), ons(at_once)), (1, 2) if stopped else (2, 2))

    # TRLC-LINKS: REQ-SND-889
    def test_a_ringing_note_is_no_gap_before_a_stopped_hammer_on(self):
        """The quiet part of the ringing note's waveform is not taken for the silence before a pick: the short pitch
        of a string stopped 12 ms after a hammer-on gives no note. Of 36 pairs of string and fret two still do."""
        rolls = [(D, 7, seed) for seed in range(20)]
        frets = [(string, 2 + up, 2) for string in GUITAR for up in range(1, 7)]
        self.assertEqual([c for c in rolls if self.stopped(*c) != 1], [])
        self.assertLessEqual(len([c for c in frets if self.stopped(*c) != 1]), 2)

    # TRLC-LINKS: REQ-SND-889
    def stopped(self, string, fret, seed):
        """How many notes a pluck at the second fret, a hammer-on and a stop 12 ms later give."""
        line = Line(np.random.default_rng(seed), 2.0)
        line.pluck(0.25, string + 2, Touch(string, 0.3))
        line.legato(0.5, string + fret, Touch(string, 0.15))
        line.damp(0.512, ms=8)
        return ons(self.play(line.x, Joined=0))

    # TRLC-LINKS: REQ-SND-878
    def test_legato_ties_hammer_ons_and_not_picked_notes(self):
        """Guards what there is. The goals of REQ-SND-878, nine of ten slurs and one pick of 50, are not met."""
        slurs = [self.play(c.x, Legato=1, Pitch=2) for c in cases.make('legato', 1, GUITAR)]
        self.assertGreater(sum(3 - ons(ev) for ev in slurs) / (2 * len(slurs)), 0.3)
        picked = cases.make('phrase', 1, GUITAR)
        wanted = sum(len(c.truth) for c in picked)
        self.assertGreater(sum(ons(self.play(c.x, Legato=1)) for c in picked) / wanted, 0.96)

    # TRLC-LINKS: REQ-SND-862, REQ-SND-868, REQ-SND-888
    def test_every_preset_plays_its_strings(self):
        presets = json.loads((HERE.parent / 'guitar-to-midi.presets.json').read_text())['presets']
        extra = [self.check_strings(p['params']) for p in presets]
        self.assertLess(sum(extra) / (13 * len(presets)), 0.05, extra)

    # TRLC-LINKS: REQ-SND-868, REQ-SND-888
    def check_strings(self, params):
        """Plays 13 notes; every note that comes must be right. Returns how many came twice."""
        first = 24 if params.get('Range') else 40
        extra = 0
        for note in range(first, first + 39, 3):
            ev = [e for e in self.play(plucked(note), **params) if e.kind != 'bend']
            self.assertEqual({e.value for e in ev}, {note + 12 * params.get('Octave', 0)}, params)
            self.assertEqual([e.kind for e in ev], ['on', 'off'] * (len(ev) // 2), params)
            extra += len(ev) // 2 - 1
        return extra


if __name__ == '__main__':
    unittest.main()
