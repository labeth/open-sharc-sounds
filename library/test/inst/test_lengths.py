# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
# SPDX-License-Identifier: GPL-3.0-or-later
"""A length that is a whole number of samples by exact numbers is that number, also where the arithmetic comes out a
hair beside it: the unit computes with longer numbers than this computer."""
import unittest
from fractions import Fraction
from pathlib import Path

import numpy as np
from bench import Bench
from sound import BLOCK, FS

HAIRS = (1 - 1e-7, 1, 1 + 1e-7)      # the least change of a 32-bit number either way
KEYS = (55, 110, 220, 440)           # Hz
SPOTS = (11, 22, 33, 44)             # hundredths of a string
AT = 100 * BLOCK                     # the sample with the impulse
PROBE = 'in = library("inst.lib"); process = in.comb(1024, in.freq, nentry("Spot", 0.11, 0, 1, 0.01)) <: _, _;\n'


class Lengths(Bench):

    # TRLC-LINKS: REQ-SND-885
    def echo(self, path, hertz, spot):
        """The samples from an impulse to its copy."""
        s = self.voice(path)
        s.put({'freq': hertz, 'Spot': spot})
        x = np.zeros((1, 2 * AT), np.float32)
        x[0, AT] = 1
        return int(np.argmin(s.run(2 * AT / FS, x)[0])) - AT

    # TRLC-LINKS: REQ-SND-885
    def test_where_a_string_is_plucked(self):
        path = Path(self.tmp) / 'probe.dsp'
        path.write_text(PROBE)
        for hertz, spot in ((h, s) for h in KEYS for s in SPOTS):
            meant = Fraction(FS * spot, hertz * 100)
            self.assertEqual(meant.denominator, 1)
            self.assertEqual({self.echo(path, hertz * hair, spot / 100) for hair in HAIRS}, {int(meant)}, (hertz, spot))


if __name__ == '__main__':
    unittest.main()
