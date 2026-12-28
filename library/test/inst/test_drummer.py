# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
# SPDX-License-Identifier: GPL-3.0-or-later
"""What a drummer meets: strokes that follow each other, that fall together, and that end a sound; a change of
preset between two of them."""
import unittest

import numpy as np
from bench import Bench
from instrument import Kit
from measures import rms_db
from module import NOTE_ON, drum_keys
from sound import FS, kits

KICK, SNARE, CLOSED, PEDAL, OPEN, CRASH, RIDE = 36, 38, 42, 44, 46, 49, 51
TOMS = (41, 43, 45, 47, 48, 50)
# What goes on ringing under another stroke. The hats are the only drums that end each other
RING_ON = [(CRASH, 55), (CRASH, 57), (CRASH, 52), (CRASH, CRASH), (RIDE, 53), (RIDE, RIDE), (CRASH, KICK),
           *zip(TOMS, TOMS[1:], strict=False)]
HAND_DRUMS = 'latin'
# Struck in one moment: a whole kit, toms that lie side by side and far apart, and the thin cymbals
TOGETHER = (KICK, SNARE, CLOSED, CRASH, 45), (41, 43), (45, 47), (41, 50), (48, 50), (55, 52), (55, 57)
ENDS = [(OPEN, CLOSED), (OPEN, PEDAL)]
HAND_ENDS = [(81, 80), (79, 78), (74, 73), (72, 71)]  # open and mute: triangle, cuica, guiro, whistle


class Drummer(Bench):

    # TRLC-LINKS: REQ-SND-875
    def played(self, path, strokes, seconds):
        """strokes: (second, note) or (second, note, velocity)."""
        k = Kit(path, self.tmp)
        self.addCleanup(k.close)
        return k.play([(t, NOTE_ON, note, v[0] if v else 0.8) for t, note, *v in strokes], seconds)

    # TRLC-LINKS: REQ-SND-875
    def test_no_two_strokes_are_the_same(self):
        self.every(kits(), self.check_strokes)

    # TRLC-LINKS: REQ-SND-875
    def check_strokes(self, path):
        """As loud as the first within 2 dB, and still not its copy; the drums of the machines vary least."""
        for note in sorted(drum_keys(path)):
            gap = 12
            x = self.played(path, [(0, note), (gap, note)], gap + 0.3)
            first, second = x[:, :round(0.3 * FS)], x[:, -round(0.3 * FS):]
            self.assertLess(abs(rms_db(second) - rms_db(first)), 2, note)
            self.assertGreater(rms_db(second - first), rms_db(first) - 45, note)

    # TRLC-LINKS: REQ-SND-875
    def test_a_drum_rings_on_under_the_next_one(self):
        self.every(kits(), self.check_ringing)

    # TRLC-LINKS: REQ-SND-875
    def check_ringing(self, path):
        """The sum of two drums is what they are apart, up to the overload of the mix and the chance of a stroke. So
        the first one, taken from the sum, leaves the second."""
        for first, second in RING_ON:
            both = self.played(path, [(0, first, 0.3), (0.15, second, 0.1)], 0.5)[:, 7200:]
            alone = self.played(path, [(0, first, 0.3)], 0.5)[:, 7200:]
            struck = self.played(path, [(0.15, second, 0.1)], 0.5)[:, 7200:]
            self.assertGreater(rms_db(both), 10 * np.log10(10 ** (rms_db(alone) / 10) + 10 ** (rms_db(struck) / 10)) - 1.5,
                               (first, second))

    # TRLC-LINKS: REQ-SND-875
    def test_a_mute_stroke_ends_the_open_one(self):
        self.every(kits(), self.check_ends)

    # TRLC-LINKS: REQ-SND-875
    def check_ends(self, path):
        for rings, mute in ENDS + (HAND_ENDS if path.stem == HAND_DRUMS else []):
            with self.subTest('%d ends %d' % (mute, rings)):
                open_, ended = (self.played(path, [(0, rings), *more], 0.4)[:, -4800:] for more in ([], [(0.1, mute, 0.1)]))
                self.assertLess(rms_db(ended), rms_db(open_) - 12)

    # TRLC-LINKS: REQ-SND-875
    def test_drums_of_one_moment_all_sound(self):
        self.every(kits(), self.check_moment)

    # TRLC-LINKS: REQ-SND-875
    def check_moment(self, path):
        """Up to five drums in one block; the engine strikes them within three blocks, which nobody hears as apart."""
        for together in TOGETHER:
            x = self.played(path, [(0, n, 0.2) for n in together], 0.25)
            for n in together:
                others = self.played(path, [(0, o, 0.2) for o in together if o != n], 0.25)
                alone = self.played(path, [(0, n, 0.2)], 0.25)
                self.assertGreater(rms_db(x - others), rms_db(alone) - 3, (together, n))

    # TRLC-LINKS: REQ-SND-888
    def test_a_preset_reaches_every_drum_at_once(self):
        self.every(kits(), self.check_preset)

    # TRLC-LINKS: REQ-SND-888
    def check_preset(self, path):
        """Within 40 ms, less than from one stroke to the next: the engine spreads the work over blocks. All drums
        at five times of their length are as long as in a kit that had a second for it."""
        for note in sorted(drum_keys(path)):
            self.assertLess(abs(self.late_level(path, note, 0.04) - self.late_level(path, note, 1)), 3, note)

    # TRLC-LINKS: REQ-SND-888
    def late_level(self, path, note, wait):
        """The end of a stroke `wait` seconds after all drums were made long."""
        k = Kit(path, self.tmp)
        self.addCleanup(k.close)
        for label in (name for name in k.ranges if name.endswith('Decay')):
            k.turn(label, 10)
        k.run(wait)
        return rms_db(k.play([(0, NOTE_ON, note, 0.8)], 0.3)[:, -4800:])


if __name__ == '__main__':
    unittest.main()
