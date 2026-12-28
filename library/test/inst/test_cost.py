# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
# SPDX-License-Identifier: GPL-3.0-or-later
"""Cycles, code and memory of the instruments in the simulated DSP, as soundc measures them.

SOUNDC names the compiler; needs.py says what happens without it. A sound takes a minute or more.
"""
import json
import re
import sys
import tomllib
import unittest
from pathlib import Path

from bench import Bench
from built import module
from sound import LIBRARY, all_of, kits, pianos, sources

sys.path.append(str(LIBRARY / 'test'))
import needs  # the rule for tests that need a tool

LIMITS = tomllib.loads((LIBRARY.parent / 'crates/soundpack/abi/limits.toml').read_text())
# Measured cycles and 5 %, so that no sound grows unnoticed: an increase needs its reason in the commit
GUITAR_TO_MIDI = 45000        # cycles, 15 % of a block, and
GUITAR_TO_MIDI_WORDS = 4096   # words of internal memory: REQ-SND-867
RECORDED = json.loads((Path(__file__).parent / 'costs.json').read_text())


class Room(unittest.TestCase):

    # TRLC-LINKS: REQ-SND-884
    def test_the_pianos_count_with_the_time_that_a_unit_module_has(self):
        planned = [int(re.search(r'#define CYCLES (\d+)u', p.read_text()).group(1)) for p in all_of('keys', '*.c')]
        self.assertEqual(set(planned), {LIMITS['module']['large_cycles']})


@needs.tools('SOUNDC')
class Cost(Bench):

    # TRLC-LINKS: REQ-SND-874, REQ-SND-887
    def test_instruments_and_kits(self):
        for path in self.some((*sources('synth', 'keys'), *kits())):
            with self.subTest(path.stem):
                cost, = module(path).parts
                print('%s: %d cycles %d instructions' % (path.stem, cost.cycles, cost.code), flush=True)
                most = LIMITS['module']['kit_cycles' if path.parent.name == 'drums' else 'normal_cycles']
                self.assertLessEqual(cost.cycles, most)
                self.assertLessEqual(cost.cycles, RECORDED[path.stem])
                self.assertLessEqual(cost.code, LIMITS['module']['normal_code'])
                self.assertLessEqual(cost.words, LIMITS['module']['normal_internal'])

    # TRLC-LINKS: REQ-SND-867
    def test_guitar_to_midi(self):
        cost, = module(self.wanted(LIBRARY / 'midi/guitar-to-midi.c')).parts
        print('guitar-to-midi: %d cycles %d instructions' % (cost.cycles, cost.code), flush=True)
        self.assertLessEqual(cost.cycles, GUITAR_TO_MIDI)
        self.assertLessEqual(cost.words, GUITAR_TO_MIDI_WORDS)

    # TRLC-LINKS: REQ-SND-884
    def test_each_part_of_the_pianos(self):
        """soundc strikes 80 keys in five blocks, moves the pedal and every control, and releases them."""
        for path in self.some(pianos()):
            parts = module(path).parts
            self.assertEqual(len(parts), 2)
            for cost in parts:
                with self.subTest(path.stem):
                    print('%s: %d cycles %d instructions' % (path.stem, cost.cycles, cost.code), flush=True)
                    self.assertLessEqual(cost.cycles, LIMITS['module']['large_cycles'])
                    self.assertLessEqual(cost.code, LIMITS['memory']['code_words'])
                    self.assertLessEqual(cost.words, LIMITS['memory']['internal_words'])


if __name__ == '__main__':
    unittest.main()
