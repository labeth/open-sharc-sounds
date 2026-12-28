# ENGMODEL-OWNER-UNIT: FU-SND-GUITAR-MIDI
# SPDX-License-Identifier: GPL-3.0-or-later
"""What a string does around the pick and long after it, and is no note: guitar to MIDI plays one note for each pick."""
import tempfile
import unittest
from itertools import product

import numpy as np
from pluck import BASS, FS, GUITAR, Line, Touch, finish, hz
from scoring import Converter

RANGE = 1
PICKS = np.arange(0.25, 3.0, 0.45)     # s
HELD = 0.3                             # s until the hand stops a note
FINGER = 0.034, -14                    # s before the pick, dB of the note: medians of recorded scales
LEFT = 0.039, -17
DULL = 0.2                             # the brightness of both: under the treble that a pick brings
PHASES = np.pi / 2, 3 * np.pi / 2       # the string starts at its highest point, which is the hardest
ROLL_OFF = 1.5, 2                      # partial k at k ** -r


# TRLC-LINKS: REQ-SND-862, REQ-SND-868
def steady(note, partials, seconds=0.5):
    """A string without a scrape: it starts at full level, with every partial at the same phase.
    `partials` = (that phase, how they roll off)."""
    phase, roll_off = partials
    t = np.arange(int(seconds * FS)) / FS
    k = np.arange(1, int(5000 / hz(note)) + 1)[:, None]
    y = (np.sin(2 * np.pi * hz(note) * k * t + phase) / k ** roll_off).sum(0) * np.exp(-2 * t)
    return np.concatenate([np.zeros(FS // 4), 0.3 * y / np.abs(y).max()])


# TRLC-LINKS: REQ-SND-889
def scale(string, before=None):
    """Picked notes up one string, with a gap before each. `before` = (seconds, dB, frets): so long before the pick the
    string sounds softly, so many frets off. Not before the first one: it takes a pick to know what is soft."""
    line, notes = Line(np.random.default_rng(string), PICKS[-1] + 0.6), []
    for i, t in enumerate(PICKS):
        note, touch = string + 3 + i, Touch(string, 0.3)
        if before and i:
            early, level, frets = before
            line.legato(t - early, note + frets, Touch(string, 0.3 * 10 ** (level / 20), where=0.4, bright=DULL))
        line.pluck(t, note, touch)
        line.damp(t + HELD)
        notes.append(note)
    return finish(line.rng, line.x), notes


class NoteStarts(unittest.TestCase):

    # TRLC-LINKS: REQ-SND-860
    @classmethod
    def setUpClass(cls):
        folder = tempfile.TemporaryDirectory()
        cls.addClassCleanup(folder.cleanup)
        cls.tmp = folder.name

    # TRLC-LINKS: REQ-SND-860
    def played(self, x, bass=0):
        """The numbers of the notes."""
        return [e.value for e in Converter(self.tmp, {RANGE: bass}).events(x) if e.kind == 'on']

    # TRLC-LINKS: REQ-SND-862, REQ-SND-868
    def off_at_first(self, notes, bass=0):
        """The first periods give a pitch that still falls. The share of the tones that start wrong for it."""
        tones = list(product(notes, PHASES, ROLL_OFF))
        off = [n for n, p, r in tones if self.played(steady(n, (p, r)), bass) != [n]]
        return len(off) / len(tones)

    # TRLC-LINKS: REQ-SND-868
    def test_the_first_pitch_on_a_bass(self):
        """From the E of four strings on: on the lowest five notes of the fifth string 8 of 20 tones are still wrong."""
        self.assertLess(self.off_at_first(range(BASS[1], BASS[-1] + 24), bass=1), 0.02)

    # TRLC-LINKS: REQ-SND-862
    def test_the_first_pitch_on_a_guitar(self):
        self.assertEqual(self.off_at_first(range(GUITAR[0], GUITAR[-1] + 24)), 0)

    # TRLC-LINKS: REQ-SND-889
    def too_many(self, *lead_ins):
        """Notes that nobody picked, for one that was, over all strings; none of these is missing."""
        extra = picked = 0
        for string, before in product(GUITAR, lead_ins):
            x, notes = scale(string, before)
            played = self.played(x)
            self.assertEqual(set(notes) - set(played), set(), string)
            extra += len(played) - len(notes)
            picked += len(notes)
        return extra / picked

    # TRLC-LINKS: REQ-SND-889
    def test_a_scale_by_itself(self):
        self.assertEqual(self.too_many(None), 0)

    # TRLC-LINKS: REQ-SND-889
    def test_the_finger_before_the_pick_is_seldom_a_note(self):
        """It sounds the pitch of the coming note, and is found where it brings treble into a silent string."""
        self.assertLess(self.too_many((*FINGER, 0)), 1 / 3)

    # TRLC-LINKS: REQ-SND-889
    def test_a_string_that_is_left_is_no_note(self):
        """The finger lifts and the string sounds another fret until the pick."""
        self.assertLess(self.too_many(*((*LEFT, frets) for frets in (-3, -1, 2))), 0.05)

    # TRLC-LINKS: REQ-SND-869, REQ-SND-889
    def test_a_dying_note_goes_over_into_its_harmonic(self):
        for string, up in product(GUITAR, (12, 19)):
            note = string + 5
            low, high = (steady(n, (1, 1.5), 3) for n in (note, note + up))
            over = np.clip((np.arange(len(low)) / FS - 1.6) / 0.1, 0, 1)
            self.assertEqual(self.played(low * (1 - over) + high * over), [note], (note, up))

    # TRLC-LINKS: REQ-SND-878
    def test_a_hammer_on_soon_after_the_pick_is_a_note(self):
        for string in GUITAR:
            line = Line(np.random.default_rng(string), 1.5)
            line.pluck(0.25, string + 3, Touch(string, 0.3))
            line.legato(0.4, string + 5, Touch(string, 0.2, where=0.4))
            self.assertEqual(self.played(finish(line.rng, line.x)), [string + 3, string + 5], string)


if __name__ == '__main__':
    unittest.main()
