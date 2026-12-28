#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
"""When a run of the breakages passes (breakages.py)."""
import collections
import unittest

import breakages
import guitar_breakages


class Enough(unittest.TestCase):
    # TRLC-LINKS: REQ-SND-141
    def test_a_run_passes_from_its_share_on(self):
        for noticed, through, crashed, stale, passes in (
                (9, 1, 0, 0, True), (8, 2, 0, 0, False), (8, 1, 1, 0, False), (10, 0, 0, 1, False), (0, 0, 0, 0, False)):
            count = collections.Counter(noticed=noticed, THROUGH=through, CRASHED=crashed, STALE=stale)
            with self.subTest(count):
                self.assertEqual(breakages.enough(count, guitar_breakages.SHARE), passes)

    # TRLC-LINKS: REQ-SND-842
    def test_without_a_share_every_breakage_counts(self):
        self.assertFalse(breakages.enough(collections.Counter(noticed=99, THROUGH=1), 1.0))
        self.assertTrue(breakages.enough(collections.Counter(noticed=100), 1.0))


if __name__ == "__main__":
    unittest.main()
