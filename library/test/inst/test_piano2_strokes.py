# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
# SPDX-License-Identifier: GPL-3.0-or-later
"""How the strings of the grand piano answer a stroke, a second one, the damper and each other."""
import unittest

import numpy as np
from bench import Bench
from instrument import instrument
from measures import click, partial, rms_db
from module import NOTE_OFF, NOTE_ON
from sound import FS, LIBRARY, hz

PIANO = LIBRARY / 'keys/piano2.c'
STILL = {'Room': 0, 'Resonance': 0, 'Knock': 0}


class Strokes(Bench):

    # TRLC-LINKS: REQ-SND-880, REQ-SND-881
    def heard(self, events, span, **values):
        """The unit's sound in a span of seconds."""
        made = instrument(PIANO, self.tmp, {**STILL, **values})
        x = made.play(events, span[1])
        made.close()
        return x[:, round(span[0] * FS):]

    # TRLC-LINKS: REQ-SND-872
    def test_the_softest_strokes_still_differ(self):
        for note in (36, 60, 84):
            levels = [rms_db(self.heard([(0, NOTE_ON, note, v)], (0, 0.5))) for v in (0.05, 0.1, 0.2, 0.3)]
            self.assertGreater(np.diff(levels).min(), 1.5, note)

    # TRLC-LINKS: REQ-SND-871, REQ-SND-880
    def test_a_stroke_does_not_cut_a_ringing_string_off(self):
        """The hammer takes a part of what rings, and without a tick."""
        for note in (36, 48, 60):
            x = self.heard([(0, NOTE_ON, note, 0.9), (0.5, NOTE_ON, note, 0.05)], (0, 0.6)).sum(0)
            self.assertLess(click(x, FS // 2), -13, note)

    # TRLC-LINKS: REQ-SND-881
    def test_the_dampers_of_the_bass_take_longer(self):
        def left(note):
            play = [(0, NOTE_ON, note, 0.8), (0.5, NOTE_OFF, note, 0)]
            return rms_db(self.heard(play, (0.59, 0.61))) - rms_db(self.heard(play[:1], (0.59, 0.61)))
        lowest, middle = left(28), left(60)
        self.assertGreater(lowest, middle + 15)
        self.assertLess(lowest, -10)

    # TRLC-LINKS: REQ-SND-880
    def test_a_loud_chord_does_not_hold_the_next_note_down(self):
        chord = [e for n in range(28, 88, 3) for e in ((0, NOTE_ON, n, 1.0), (0.5, NOTE_OFF, n, 0))]
        note = (2.5, NOTE_ON, 72, 0.6)
        after, alone = (rms_db(self.heard(events, (2.5, 2.8), Level=12)) for events in ([*chord, note], [note]))
        self.assertAlmostEqual(after, alone, delta=1)

    # TRLC-LINKS: REQ-SND-883
    def test_open_strings_answer_at_their_own_pitch(self):
        """The second partial of a key held in silence, after a short note an octave below it."""
        play = [(0, NOTE_ON, 60, 0.01), (0.5, NOTE_ON, 48, 1.0), (0.8, NOTE_OFF, 48, 0)]
        rung, plain = (self.heard(play, (1.2, 3.2), Resonance=r, Stretch=0, Unison=0).sum(0) for r in (10, 0))
        x = rung - plain
        self.assertLess(abs(1200 * np.log2(partial(x, 2 * hz(60)) / (2 * hz(60)))), 8)

    # TRLC-LINKS: REQ-SND-870, REQ-SND-883
    def test_open_strings_follow_the_stretch(self):
        """The top string without a damper, after a short note an octave below it, against the same string when it is struck."""
        for stretch in (0, 10):
            struck = self.heard([(0, NOTE_ON, 100, 0.8)], (0.2, 1.2), Stretch=stretch, Unison=0).sum(0)
            play = [(0.1, NOTE_ON, 88, 1.0), (0.3, NOTE_OFF, 88, 0)]
            rung, plain = (self.heard(play, (0.6, 1.6), Resonance=r, Stretch=stretch, Unison=0).sum(0) for r in (10, 0))
            both = [partial(x, hz(100)) for x in (rung - plain, struck)]
            self.assertLess(abs(1200 * np.log2(both[0] / both[1])), 5, stretch)


if __name__ == '__main__':
    unittest.main()
