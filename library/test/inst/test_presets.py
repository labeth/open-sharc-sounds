# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
# SPDX-License-Identifier: GPL-3.0-or-later
"""A preset is a sound of its own: neither the default nor another preset again under a new name."""
import unittest
from itertools import combinations, pairwise

import numpy as np
from bench import Bench
from instrument import instrument
from measures import db, tone_of
from module import NOTE_ON
from sound import FS, hz, pianos, presets, sources

EDGES = np.geomspace(60, 16000, 17)                     # Hz
TIMES = ((0, 0.08), (0.15, 0.4), (0.7, 1.2))            # seconds: the attack, the note and what is left of it
FLOOR = -50                                             # dB re the loudest band: softer than that is not heard
APART = 2                                               # dB, root mean square over the bands and times


# TRLC-LINKS: REQ-SND-886
def colour(x):
    """The level of each band at each time, re the loudest; the level of the whole has no part in it."""
    levels = []
    for start, end in TIMES:
        part = x.mean(0)[round(start * FS):round(end * FS)]
        power = np.abs(np.fft.rfft(part * np.hanning(len(part)), FS)) ** 2
        levels += [10 * np.log10(power[int(a):int(b)].sum() + 1e-9) for a, b in pairwise(EDGES)]
    return np.maximum(np.array(levels) - max(levels), FLOOR)


# TRLC-LINKS: REQ-SND-886
def apart(a, b):
    return float(np.sqrt(np.mean((a - b) ** 2)))


class Presets(Bench):

    # TRLC-LINKS: REQ-SND-886
    def test_no_preset_is_another_one_again(self):
        self.every([p for p in (*sources('synth', 'keys'), *pianos()) if p.stem != 'guitarsynth'], self.check_presets)

    # TRLC-LINKS: REQ-SND-886
    def check_presets(self, path):
        found = {name: colour(self.middle_c(path, values)) for name, values in self.settings(path).items()}
        self.assertGreater(len(found), 1)
        near = {(a, b): apart(found[a], found[b]) for a, b in combinations(found, 2)}
        self.assertEqual({pair: round(d, 1) for pair, d in near.items() if d < APART}, {})

    # TRLC-LINKS: REQ-SND-886
    def test_a_fifth_is_a_fifth(self):
        """In a preset of that name G sounds beside C, and none of its neighbours does."""
        found = self.some((p, v) for p in sources('synth') for name, v in presets(p).items() if 'Fifth' in name and p.stem != 'guitarsynth')
        for path, values in found:
            with self.subTest(path.stem):
                at_once = {'Glide': 1} if 'Glide' in values else {}
                x = self.middle_c(path, {**values, **at_once})[0][round(0.1 * FS):]
                root, below, fifth, above = (np.mean(db(tone_of(x, hz(n), 1.04))) for n in (60, 66, 67, 68))
                self.assertGreater(fifth, root - 20)
                self.assertGreater(fifth, max(below, above) + 10)

    # TRLC-LINKS: REQ-SND-886
    def middle_c(self, path, values):
        made = instrument(path, self.tmp, values)
        self.addCleanup(made.close)
        return made.play([(0, NOTE_ON, 60, 0.7)], TIMES[-1][1])


if __name__ == '__main__':
    unittest.main()
