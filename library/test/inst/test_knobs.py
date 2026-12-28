# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
# SPDX-License-Identifier: GPL-3.0-or-later
"""Every control of every instrument does what its label and its unit say.

  python3 test_knobs.py Knobs.test_synth
"""
import re
import unittest
from itertools import product

import numpy as np
from bench import Bench
from knobs import KEYS, MENUS, SYNTHS
from measures import pitch_curve, rate, rms_db
from oddities import silent_after
from promises import C4, Knob
from sound import LIBRARY, sources

# What the player and the song move; the wheel and the pressure of the keys do the same
WHEELS = ('mod', 'Pressure')
PLAYED = {'freq', 'gain', 'gate', 'legato', 'bend', 'Pedal', 'tempo', *WHEELS}


# TRLC-LINKS: REQ-SND-888
def menus(path):
    """The entries of each menu of a sound: {label: {name: number}}."""
    found = re.findall(r'"\[\d+\]([^\[]+)\[style:menu\{([^}]*)\}', path.read_text())
    return {label: {n: int(v) for n, v in re.findall(r"'([^']*)':(-?\d+)", entries)} for label, entries in found}


class Knobs(Bench):

    # TRLC-LINKS: REQ-SND-888
    def test_synth(self):
        self.every(sources('synth'), self.check_against(SYNTHS))

    # TRLC-LINKS: REQ-SND-888
    def test_keys(self):
        self.every(sources('keys'), self.check_against(KEYS))

    # TRLC-LINKS: REQ-SND-888
    def test_menus_name_their_numbers(self):
        """What a number sounds like is in the promises; here is what the player reads for it."""
        self.every(sources('synth', 'keys'), lambda path: self.assertEqual(menus(path), MENUS.get(path.stem, {})))

    # TRLC-LINKS: REQ-SND-885, REQ-SND-888
    def test_the_wheel_is_a_vibrato(self):
        self.every([p for p in sources('synth', 'keys') if p.stem not in ('guitarsynth', 'drawbar')], self.check_wheel)

    # TRLC-LINKS: REQ-SND-885, REQ-SND-888
    def check_wheel(self, path):
        """45 cents to each side at the top (the organ's turns its rotor instead), half of it in the middle, and a steady pitch at 0."""
        still = {**SYNTHS, **KEYS}[path.stem].still
        for wheel, (turn, depth) in product(WHEELS, ((0, 0), (0.5, 22), (1, 44))):
            x = self.voice(path, {**still, wheel: turn}).note(60, 3, 0.8)[0]
            curve = pitch_curve(x, C4)[24000:-24000]
            self.within((0.85 * depth - 1, 1.08 * depth + 2), float(np.ptp(np.percentile(curve, (0.5, 99.5)))) / 2, (wheel, turn))
            if turn:
                self.within((5, 6.5), rate(curve), 'speed')

    # TRLC-LINKS: REQ-SND-888
    def test_the_pedal_is_the_volume(self):
        self.every([p for p in sources('synth', 'keys') if p.stem != 'guitarsynth'], self.check_pedal)

    # TRLC-LINKS: REQ-SND-888
    def check_pedal(self, path):
        """12 dB at its middle, silence at its end."""
        still = {**SYNTHS, **KEYS}[path.stem].still
        up, middle, down = (rms_db(self.played(path, {**still, 'Pedal': p}, note=60, seconds=1, velocity=0.8)) for p in (1, 0.5, 0))
        self.within((11.9, 12.2), up - middle, 'middle')
        self.assertLess(down, -100)

    # TRLC-LINKS: REQ-SND-888
    def test_controllers_reach_their_controls(self):
        """By their MIDI numbers: 11 the pedal, 128 the pressure, 74 every knob called Cutoff."""
        for path in sources('synth', 'keys'):
            source = path.read_text()
            with self.subTest(path.stem):
                self.assertEqual(source.count('Cutoff['), source.count('[midi:ctrl 74]'))
        shared = (LIBRARY / 'lib/inst.lib').read_text()
        self.assertIn('Pressure[hidden:1][midi:ctrl 128]', shared)
        self.assertIn('Pedal[hidden:1][midi:ctrl 11]', shared)

    # TRLC-LINKS: REQ-SND-888
    def check_against(self, table):
        def check(path):
            """The table has a line for each control and no other."""
            still, promises, damped = table[path.stem]
            self.assertEqual(set(self.controls(path)) - PLAYED, set(promises))
            for label, promise in promises.items():
                with self.subTest('%s: %s' % (path.stem, label)):
                    promise(Knob(self, path, label, still))
            if damped:
                silent_after(damped)(Knob(self, path, 'Level', still))
        return check


if __name__ == '__main__':
    unittest.main()
