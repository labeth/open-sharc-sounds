#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
"""The filters that C modules share, filter.h: their curves are those of the cookbook, and no curve hangs on the last
bit of a coefficient, which the compiler of the unit and that of the PC may round to different sides.

  python3 library/test/test_filter.py"""
import tempfile
import unittest
from pathlib import Path

import sounds

CURVE = 0.01        # dB from the formula in double precision
LAST_BIT = -80      # dB: what one last bit may change; the bar of a sound of the unit against the PC


class Filter(unittest.TestCase):

    # TRLC-LINKS: REQ-SND-820
    def test_curves_and_the_last_bit(self):
        with tempfile.TemporaryDirectory() as work:
            test = Path(work) / "filter"
            sounds.must("gcc", ["gcc", "-O2", "-Wall", "-Wextra", "-Werror", "-I", sounds.LIB / "lib", "-I", sounds.ABI,
                                sounds.HERE / "filter_test.c", "-o", test, "-lm"])
            rows = [line.split() for line in sounds.must("filter", [test]).splitlines()]
        self.assertEqual(len(rows), 50)
        for kind, hz, db, curve, bit in rows:
            with self.subTest(kind=kind, hz=hz, db=db):
                self.assertLess(float(curve), CURVE)
                self.assertLess(float(bit), LAST_BIT)


if __name__ == "__main__":
    unittest.main()
