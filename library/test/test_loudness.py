# SPDX-License-Identifier: GPL-3.0-or-later
# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
"""The measure of loudness against the figures that ITU-R BS.1770-5 and EBU Tech 3341 give for tones."""
import unittest

import loudness
import numpy as np


# TRLC-LINKS: REQ-SND-804
def tone(level, seconds=4, f=997):
    """A sine with peaks at `level` dBFS on one channel."""
    return 10 ** (level / 20) * np.sin(2 * np.pi * f / loudness.FS * np.arange(int(seconds * loudness.FS)))


class Loudness(unittest.TestCase):
    # TRLC-LINKS: REQ-SND-804
    def test_the_reference_tone(self):
        """BS.1770: 997 Hz at full scale in one channel is -3.01 LUFS; in both it is 3 dB more."""
        x = tone(0)
        self.assertAlmostEqual(loudness.loudness(np.stack((x, 0 * x))), -3.01, delta=0.02)
        self.assertAlmostEqual(loudness.loudness(np.stack((x, x))), 0, delta=0.02)
        self.assertAlmostEqual(loudness.loudness(x), 0, delta=0.02)

    # TRLC-LINKS: REQ-SND-804
    def test_the_gate_leaves_out_what_is_soft(self):
        """Tech 3341, case 3: 10 s at -36, 60 s at -23 and 10 s at -36 dBFS are -23 LUFS."""
        x = np.concatenate([tone(level, seconds) for level, seconds in ((-36, 10), (-23, 60), (-36, 10))])
        self.assertAlmostEqual(loudness.loudness(x), -23, delta=0.1)

    # TRLC-LINKS: REQ-SND-804
    def test_the_ear_hears_less_bass(self):
        self.assertLess(loudness.loudness(tone(-20, f=40)), loudness.loudness(tone(-20)) - 3)

    # TRLC-LINKS: REQ-SND-804
    def test_what_cannot_be_measured_is_refused(self):
        for x in (tone(-80), 0 * tone(0), tone(0, 0.3), tone(0) * np.nan, np.zeros(0)):
            with self.subTest(len(x)), self.assertRaises(ValueError):
                loudness.loudness(x)


if __name__ == "__main__":
    unittest.main()
