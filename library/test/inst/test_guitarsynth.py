# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
# SPDX-License-Identifier: GPL-3.0-or-later
"""The synthesiser that a guitar plays without MIDI."""
import sys
import unittest

import numpy as np
from bench import Bench
from measures import between_harmonics, lowest_period, mono_loss, peak_db, rms_db
from sound import FS, LIBRARY, hz

sys.path.insert(0, str(LIBRARY / 'midi/test'))
import cases
from pluck import GUITAR, Line, Touch, finish

PATH = LIBRARY / 'synth/guitarsynth.dsp'


# TRLC-LINKS: REQ-SND-877
def plucked(note, level=0.3):
    """One second of a string that is then damped, and a second of rest."""
    string = max(s for s in GUITAR if s <= note)
    line = Line(np.random.default_rng(5), 2.2)
    line.pluck(0.2, note, Touch(string, level))
    line.damp(1.2)
    return finish(np.random.default_rng(6), line.x)[None]


class GuitarSynth(Bench):

    # TRLC-LINKS: REQ-SND-877
    def play(self, x, **values):
        return self.voice(PATH, values).run(x.shape[1] / FS, x)

    # TRLC-LINKS: REQ-SND-877
    def test_follows_the_neck(self):
        right = total = 0
        for case in cases.make('neck', 1, GUITAR)[::3]:
            y = self.play(case.x[None], Sub=0, Resonance=0, Glide=1)[0]
            for played in case.truth:
                at = int((played.t + 0.12) * FS)
                total += 1
                right += between_harmonics(y[at:at + 12000], hz(played.note)) < -25
        self.assertGreater(right / total, 0.95)

    # TRLC-LINKS: REQ-SND-877, REQ-SND-885
    def test_octave(self):
        for octave, period in ((-1, 2), (0, 1), (1, 0.5)):
            y = self.play(plucked(57), Octave=octave, Sub=0, Resonance=0, Cutoff=2000)[0]
            self.assertEqual(lowest_period(y[24000:40000], hz(57)), period)

    # TRLC-LINKS: REQ-SND-872, REQ-SND-877
    def test_picking_harder_is_louder(self):
        soft, middle, hard = (peak_db(self.play(plucked(50, level))) for level in (0.05, 0.12, 0.3))
        self.assertLess(soft + 3, middle)
        self.assertLess(middle + 3, hard)

    # TRLC-LINKS: REQ-SND-876, REQ-SND-877
    def test_silent_with_the_string(self):
        y = self.play(plucked(50))
        self.assertLess(rms_db(y[:, :4800]), -70)
        self.assertLess(rms_db(y[:, -9600:]), -60)

    # TRLC-LINKS: REQ-SND-886
    def test_presets(self):
        self.every_preset([PATH], self.check_preset)

    # TRLC-LINKS: REQ-SND-886
    def check_preset(self, _path, values):
        for note in (40, 55, 70):
            y = self.play(plucked(note), **values)
            self.within((-24, 3), peak_db(y), note)
            self.assertLess(mono_loss(y), 3, note)


if __name__ == '__main__':
    unittest.main()
