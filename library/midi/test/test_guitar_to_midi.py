# ENGMODEL-OWNER-UNIT: FU-SND-GUITAR-MIDI
# SPDX-License-Identifier: GPL-3.0-or-later
"""The measured targets of guitar to MIDI. Run: python3 -m unittest discover library/midi/test
(numpy, scipy, cc; the engine's headers from the sibling repository open-helixlt-firmware)."""
import subprocess
import sys
import tempfile
import unittest
from itertools import product
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import cases
from pluck import BASS, FS, GUITAR, Line, Touch
from recordings import after_a_gap
from scoring import ENGINE, HERE, LATEST, Converter, Score, bend_error

RANGE, DYNAMICS, PITCH, THRU, LEGATO, JOINED = 1, 2, 3, 5, 6, 7
STATE_LIMIT = 4096
CHECK = 33                             # ms: the wait for a joined note, and one block


class GuitarToMidi(unittest.TestCase):
    # TRLC-LINKS: REQ-SND-860
    @classmethod
    def setUpClass(cls):
        cls.tmp = tempfile.TemporaryDirectory()
        cls.addClassCleanup(cls.tmp.cleanup)
        cls.neck = cases.make('neck', 1, GUITAR)
        cls.played = cls.play(cls.neck)

    # TRLC-LINKS: REQ-SND-860
    @classmethod
    def play(cls, found, **params):
        """(case, events) pairs."""
        c = Converter(cls.tmp.name, {globals()[k]: v for k, v in params.items()})
        return [(x, c.events(x.x)) for x in found]

    # TRLC-LINKS: REQ-SND-862
    def score(self, played):
        s = Score()
        for c, ev in played:
            s.add(c.name, ev, c.truth)
        return s

    # TRLC-LINKS: REQ-SND-065, REQ-SND-860, REQ-SND-879
    def test_every_fret_is_played_and_ended(self):
        self.assertEqual(self.score(self.played).missed, 0)
        for c, ev in self.played:
            kinds = [e.kind for e in ev if e.kind != 'bend']
            self.assertEqual(kinds, ['on', 'off'] * (len(kinds) // 2), c.name)

    # TRLC-LINKS: REQ-SND-879
    def test_a_damped_string_ends_its_note_soon(self):
        for string, fret in product(GUITAR, (0, 5, 12)):
            line = Line(np.random.default_rng(1), 2.0)
            line.pluck(0.25, string + fret, Touch(string, 0.3))
            line.damp(1.0)
            (_, ev), = self.play([cases.Case('damped', line.x)])
            self.assertEqual([e.kind for e in ev if e.kind != 'bend'], ['on', 'off'])
            self.assertTrue(1.0 < ev[-1].t < 1.15, (string + fret, ev[-1].t))

    # TRLC-LINKS: REQ-SND-879
    def test_a_note_ends_when_only_noise_is_left(self):
        """The hand rubs on the string that it damps: there is a level, but no pitch."""
        for string in GUITAR:
            line = Line(np.random.default_rng(1), 2.0)
            line.pluck(0.25, string + 5, Touch(string, 0.3))
            line.damp(1.0)
            line.x[FS:] += 0.02 * np.random.default_rng(2).standard_normal(len(line.x) - FS)
            (_, ev), = self.play([cases.Case('rubbed', line.x)])
            off = next(e.t for e in ev if e.kind == 'off')
            self.assertTrue(1.0 < off < 1.15, (string, off))

    # TRLC-LINKS: REQ-SND-861, REQ-SND-898
    def test_latency_per_string(self):
        self.check_latency('neck', self.played)

    # TRLC-LINKS: REQ-SND-861, REQ-SND-898
    def check_latency(self, name, played):
        for string, limit in enumerate(LATEST.values()):
            after_gap, _ = self.latencies([p for p in played if p[0].string == string])
            self.assertLess(np.percentile(after_gap, 95), limit, '%s, string %d, %d notes' % (name, string, len(after_gap)))

    # TRLC-LINKS: REQ-SND-861, REQ-SND-898
    def latencies(self, played):
        """In ms, of the notes after a gap in the signal and of the others."""
        found = [], []
        for c, ev in played:
            s = self.score([(c, ev)])
            for note, ms in zip(s.right, s.latency, strict=True):
                found[not after_a_gap(c.x, note.t)].append(ms)
        return found

    # TRLC-LINKS: REQ-SND-898
    def joined_sets(self, **params):
        """What was played on each string of sets with many joined notes, with the name of both."""
        for name in ('solo', 'fast', 'repeat'):
            played = self.play(cases.make(name, 1, GUITAR), **params)
            for string in range(len(GUITAR)):
                yield '%s, string %d' % (name, string), string, [p for p in played if p[0].string == string]

    # TRLC-LINKS: REQ-SND-898
    def test_joined_notes_at_once(self):
        """They are as early as the others, on repeated and quick notes as well."""
        limits = list(LATEST.values())
        for what, string, played in self.joined_sets(JOINED=1):
            self.assertLess(self.score(played).late(95), limits[string], what)

    # TRLC-LINKS: REQ-SND-898
    def test_joined_notes_that_are_checked(self):
        """The check adds its time and no more to the middle one of them."""
        for (what, _, early), (_, _, late) in zip(self.joined_sets(JOINED=1), self.joined_sets(), strict=True):
            added = np.median(self.latencies(late)[1]) - np.median(self.latencies(early)[1])
            self.assertLessEqual(added, CHECK, what)

    # TRLC-LINKS: REQ-SND-861
    def test_a_hammer_on_after_a_gap(self):
        """High notes die fast, so a hammer-on rises over what is left and is no joined note any more."""
        played = [p for seed in (1, 2, 3) for p in self.play(cases.make('legato', seed, GUITAR))]
        for string, limit in enumerate(LATEST.values()):
            late = self.latencies([p for p in played if p[0].string == string])[0]
            self.assertLess(np.percentile(late, 95), limit, string)

    # TRLC-LINKS: REQ-SND-861, REQ-SND-862, REQ-SND-864, REQ-SND-869
    def test_solos(self):
        """Soft and hard picks on ringing strings, mixed with hammer-ons and pull-offs. One solo has only a
        dozen notes per string after a gap, so the latency is taken over all three."""
        solos = [self.play(cases.make('solo', seed, GUITAR)) for seed in (1, 2, 3)]
        self.check_latency('solos', [p for played in solos for p in played])
        for played in solos:
            s = self.score(played)
            self.check_notes(s)
            self.assertGreater(s.velocity_r(), 0.9)

    # TRLC-LINKS: REQ-SND-862, REQ-SND-869
    def test_wrong_and_missed_notes(self):
        names = ('repeat', 'legato', 'slide', 'overlap')
        self.check_notes(self.score(self.played + [p for n in names for p in self.play(cases.make(n, 1, GUITAR))]))

    # TRLC-LINKS: REQ-SND-862, REQ-SND-869
    def check_notes(self, s):
        self.assertLess(s.wrong / s.n, 0.02, s.log)
        self.assertLess(s.missed / s.n, 0.05, s.log)
        self.assertLess(s.extra / s.n, 0.05, s.log)

    # TRLC-LINKS: REQ-SND-863
    def test_bends_and_vibrato_stay_one_note(self):
        played = self.play(cases.make('bend', 1, GUITAR))
        s = self.score(played)
        self.assertEqual((s.missed, s.wrong), (0, 0))
        self.assertLessEqual(s.extra, 1, s.log)
        self.assertLess(np.nanpercentile([bend_error(ev, c) for c, ev in played], 95), 25)

    # TRLC-LINKS: REQ-SND-878
    def test_hammer_ons_and_slides_are_new_notes(self):
        for name in ('legato', 'slide'):
            s = self.score(self.play(cases.make(name, 1, GUITAR)))
            self.assertLess((s.missed + s.wrong) / s.n, 0.05, s.log)

    # TRLC-LINKS: REQ-SND-878
    def test_slur_bends_instead(self):
        case = cases.make('slide', 1, GUITAR)[4 * 3]
        (_, ev), = self.play([case], LEGATO=1, PITCH=2)
        self.assertEqual([e.value for e in ev if e.kind == 'on'], [case.truth[0].note])
        last = [e.value for e in ev if e.kind == 'bend' and e.t < 1.4][-1]
        self.assertAlmostEqual(last, case.truth[1].note - case.truth[0].note, delta=0.3)

    # TRLC-LINKS: REQ-SND-864
    def test_velocity_follows_the_picking(self):
        self.assertGreater(self.score(self.played).velocity_r(), 0.9)
        flat = self.play(self.neck[:3], DYNAMICS=0)
        velocities = {e.velocity for _, ev in flat for e in ev if e.kind == 'on'}
        self.assertEqual(velocities, {0.75})

    # TRLC-LINKS: REQ-SND-865
    def test_dead_notes_and_handling_play_nothing(self):
        events = 6 * len(GUITAR) + 10
        s = self.score(self.play(cases.make('muted', 1, GUITAR) + cases.make('handling', 1, GUITAR)))
        self.assertLessEqual(s.extra, 0.1 * events, s.log)

    # TRLC-LINKS: REQ-SND-865
    def test_a_brush_after_loud_playing_is_no_note(self):
        """The same soft touch is a note when somebody plays softly."""
        def notes(loud):
            line = Line(np.random.default_rng(1), 2.0)
            line.pluck(0.25, 52, Touch(GUITAR[1], loud))
            line.damp(0.7)
            line.pluck(1.0, 57, Touch(GUITAR[2], 0.02))
            (_, ev), = self.play([cases.Case('brush', line.x)])
            return [e.value for e in ev if e.kind == 'on']
        self.assertEqual(notes(0.5), [52])
        self.assertEqual(notes(0.05), [52, 57])

    # TRLC-LINKS: REQ-SND-866
    def test_notes_under_a_ringing_string(self):
        s = self.score(self.play(cases.make('overlap', 1, GUITAR)))
        self.assertLess(s.missed / s.n, 0.05, s.log)

    # TRLC-LINKS: REQ-SND-867
    def test_state_fits(self):
        r = subprocess.run([str(Converter(self.tmp.name).exe), '--state'], capture_output=True,
                           check=True)
        self.assertLessEqual(int(r.stdout), STATE_LIMIT)

    # TRLC-LINKS: REQ-SND-868
    def test_bass(self):
        s = self.score(self.play(cases.make('neck', 1, BASS), RANGE=1))
        self.assertLess((s.missed + s.wrong) / s.n, 0.05, s.log)
        self.assertLess(s.extra / s.n, 0.05, s.log)

    # TRLC-LINKS: REQ-SND-860, REQ-SND-868
    def test_notes_over_the_last_fret(self):
        """Taps, harmonics and bends go beyond it: an octave on the guitar, and more on the bass."""
        for bass, open_note, notes in ((0, 64, range(88, 100)), (1, 43, range(64, 88))):
            for note in notes:
                line = Line(np.random.default_rng(note), 0.9)
                line.pluck(0.25, note, Touch(open_note, 0.3, length=0.6))
                found = cases.Case('note %d' % note, line.x)
                (_, ev), = self.play([found], RANGE=bass)
                self.assertEqual([e.value for e in ev if e.kind == 'on'], [note], found.name)

    # TRLC-LINKS: REQ-SND-860
    def test_a_low_d_that_is_flat(self):
        """The lowest string is often tuned down to D, and seldom exactly."""
        for cents in (-45, -20, 0, 30):
            line = Line(np.random.default_rng(1), 1.2)
            line.pluck(0.25, 38 + cents / 100, Touch(40, 0.3))
            (_, ev), = self.play([cases.Case('low D', line.x)])
            self.assertEqual([e.value for e in ev if e.kind == 'on'], [38], cents)

    # TRLC-LINKS: REQ-SND-860
    def test_silence_plays_nothing(self):
        silence = cases.Case('silence', np.zeros(FS))
        (_, ev), = self.play([silence], THRU=1)
        self.assertEqual(ev, [])


class Host(unittest.TestCase):
    # TRLC-LINKS: REQ-SND-860
    def test_sources_are_found(self):
        self.assertTrue((ENGINE / 'block.h').exists())
        self.assertTrue((HERE / 'gmidi_host.c').exists())


if __name__ == '__main__':
    unittest.main()
