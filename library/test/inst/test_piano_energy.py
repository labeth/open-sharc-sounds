# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
# SPDX-License-Identifier: GPL-3.0-or-later
"""Only a hammer gives energy to a string of the grand pianos: no damper, pedal or control does.

A string that gains a little with every change is as loud as before in a short test, and without end in a long one. So
this looks at the strings themselves (piano_host.c) after every block, not at the sound."""
import ctypes
import unittest
from itertools import product

import numpy as np
from bench import Bench
from module import CONTROL, NOTE_OFF, NOTE_ON, SUSTAIN, Part
from sound import BLOCK, pianos

KEYS = range(21, 109)
RESONANCE, STRETCH, DAMPER = 1, 9, 10    # numbers of controls
RISE = 1.02          # of the energy in a block at most: single precision, for a slow swing whose coefficients change
SILENT = 1e-9        # an energy that nobody hears
QUEUE = 40           # blocks after which every stroke of a chord has been set up
SEEDS = 20


class Strings(Part):
    """One part of the piano, block by block."""
    HOST = 'piano_host.c'

    # TRLC-LINKS: REQ-SND-881
    def energies(self):
        """Of each voice, and of all listening strings together."""
        out = (ctypes.c_double * (self.lib.piano_voices() + 1))()
        self.lib.piano_energies(self.state, out)
        return np.array(out)

    # TRLC-LINKS: REQ-SND-881
    def after(self, blocks):
        """The energies so many blocks later."""
        self.run(np.zeros((2, blocks * BLOCK), np.float32))
        return self.energies()


class Energy(Bench):

    # TRLC-LINKS: REQ-SND-881
    def strings(self, path, part):
        s = Strings(path, self.tmp, part)
        self.addCleanup(s.close)
        return s

    # TRLC-LINKS: REQ-SND-881
    def every_part(self, check):
        for path, part, seed in product(self.some(pianos()), (0, 1), range(SEEDS)):
            with self.subTest(path.stem, part=part, seed=seed):
                check(self.strings(path, part), np.random.default_rng(seed))

    # TRLC-LINKS: REQ-SND-881
    def test_no_change_gives_energy_to_a_string(self):
        self.every_part(self.check_changes)

    # TRLC-LINKS: REQ-SND-881
    def check_changes(self, strings, rng):
        """Every key in chords, let go at any moment of their set-up; then dampers, pedal and controls in any order."""
        loudest = []
        for chord in np.array_split(rng.permutation(KEYS), 12):
            strings.param(RESONANCE, 10)
            strings.param(STRETCH, rng.uniform(0, 10))
            for key in chord:
                strings.event(NOTE_ON, int(key), rng.uniform(0.3, 1))
            for key in rng.permutation(chord):
                strings.after(int(rng.integers(0, 4)))
                strings.event(NOTE_OFF, int(key), 0)
            strings.after(QUEUE)
            strings.param(RESONANCE, 0)          # or the listening strings would hear the others
            loudest.append(strings.after(1)[:-1].max())
            self.watch(strings, rng, 80)
        self.assertGreater(max(loudest), SILENT)

    # TRLC-LINKS: REQ-SND-881
    def watch(self, strings, rng, blocks):
        before = strings.after(1)
        for _ in range(blocks):
            strings.event(CONTROL, SUSTAIN, float(rng.choice([0, 1, rng.uniform(0, 1)])))
            strings.param(DAMPER, float(rng.choice([20, 1000, rng.uniform(20, 1000)])))
            after = strings.after(int(rng.integers(1, 9)))
            self.assertGreaterEqual(after.min(), 0)
            self.assertLess(np.max(after / np.maximum(before, SILENT)), RISE)
            before = after


if __name__ == '__main__':
    unittest.main()
