# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
# SPDX-License-Identifier: GPL-3.0-or-later
"""After the last stroke nothing gives energy to an instrument: no pedal, pitch or control, in any order.

A resonance or a loop that gains a little with every change of its decay or pitch seems right in a short test and grows
without end in a long one."""
import re
import unittest

import numpy as np
from bench import Bench
from instrument import TURN, instrument, voices
from measures import peak_db
from module import CONTROL, NOTE_OFF, NOTE_ON, SUSTAIN
from sound import BLOCK, FS, kits, sources, written

DECAYS = 'Damp|Decay|Release|Ring|Length|Mute|Stretch|Detune'    # controls of these names change how a sound fades or its pitch
STRUCK = 0.4         # seconds from the stroke, in which the sound may be at its loudest
CHANGES = 120        # one every so many blocks, afterwards
EVERY = 24
LOUDER = 3           # dB over the loudest sample until then
SEEDS = 3
BEND = 3


class Energy(Bench):

    # TRLC-LINKS: REQ-SND-876
    def test_no_change_makes_a_sound_louder_after_its_stroke(self):
        self.every([p for p in (*sources('synth', 'keys'), *kits()) if p.stem != 'guitarsynth'], self.check)

    # TRLC-LINKS: REQ-SND-876
    def check(self, path):
        for seed in range(SEEDS):
            rng = np.random.default_rng(seed)
            made = instrument(path, self.tmp)
            keys = [int(k) for k in self.keys(path, rng)]
            x = made.play([(0, NOTE_ON, k, 1.0) for k in keys], STRUCK)
            later = made.play(self.changes(path, keys, rng), (CHANGES + 1) * EVERY * BLOCK / FS)
            made.close()
            self.assertLess(peak_db(later) - peak_db(x), LOUDER, seed)

    # TRLC-LINKS: REQ-SND-876
    def keys(self, path, rng):
        if path.parent.name == 'drums':
            return rng.choice(np.arange(35, 82), 4, replace=False)
        return rng.choice(np.arange(28, 73), voices(path), replace=False)

    # TRLC-LINKS: REQ-SND-876
    def changes(self, path, keys, rng):
        """Keys go up one by one; before and after that the pedal, the pitch and the decays change."""
        ranges = self.decays(path)
        events = [(k * EVERY * BLOCK / FS, NOTE_OFF, key, 0) for k, key in enumerate(keys)]
        for k in range(CHANGES):
            at = (k + 0.5) * EVERY * BLOCK / FS
            events.append((at, CONTROL, SUSTAIN, float(rng.integers(0, 2))))
            for label, (low, high) in ranges.items():
                events.append((at, TURN, label, float(rng.choice([low, high, rng.uniform(low, high)]))))
        return events

    # TRLC-LINKS: REQ-SND-876
    def decays(self, path):
        if path.suffix == '.c':
            ranges = instrument(path, self.tmp).ranges
            return {label: ends for label, ends in ranges.items() if re.search(DECAYS + '|Tune', label)}
        ranges = {label: ends[:2] for label, ends in self.controls(path).items()}
        chosen = {label: ranges[label] for label in written(path) if re.search(DECAYS, label)}
        return {**chosen, 'bend': (-BEND, BEND)} if 'bend' in ranges else chosen


if __name__ == '__main__':
    unittest.main()
