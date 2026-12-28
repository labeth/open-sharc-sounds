#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
"""The direct convolution that modules share, accfir.h: the path over the FIR accelerator, which the unit runs,
and the one on the core alone must both be a convolution, for every number of taps. An output of the accelerator that
does not come in time must not be heard as more than a short gap in the tail.

  python3 library/test/test_accfir.py"""
import itertools
import os
import subprocess
import tempfile
import unittest
from pathlib import Path

import sounds

BLOCK = 32
HEAD = 2 * BLOCK  # taps on the core
# One less, equal and one more: than the least, whole blocks, a partition of irverb and its taps, a cabinet.
EDGES = HEAD + 2, HEAD + BLOCK, 256, 256 + HEAD, 1024, 1046, 1920
LENGTHS = sorted({edge + d for edge in EDGES for d in (-1, 0, 1)})
LATE = 1056, 1920  # irverb, ircab
CHECKS = "-fsanitize=address,undefined", "-fno-sanitize-recover=all"


class Accfir(unittest.TestCase):
    # TRLC-LINKS: REQ-SND-075, REQ-SND-140
    def build(self, source, taps):
        """The test program for so many taps."""
        work = tempfile.TemporaryDirectory()
        self.addCleanup(work.cleanup)
        test = Path(work.name) / source
        sounds.must("gcc", ["gcc", "-O1", "-g", *CHECKS, f"-DACCFIR_TAPS={taps}u", "-I", sounds.HERE,
                            "-I", sounds.LIB / "lib", "-I", sounds.ABI, sounds.HERE / f"{source}.c",
                            "-o", test, "-lm"])
        return test

    # TRLC-LINKS: REQ-SND-075, REQ-SND-140
    def passes(self, *command, **path):
        """The program finds nothing wrong."""
        done = subprocess.run(command, env={**os.environ, **path}, capture_output=True, text=True, check=False)
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr[:600])

    # TRLC-LINKS: REQ-SND-075
    def test_it_is_a_convolution(self):
        """With the accelerator and without, and no word beside a buffer changes."""
        for taps in LENGTHS:
            test = self.build("accfir_test", taps)
            for path in {}, {"NO_ACCELERATOR": "1"}:
                with self.subTest(taps=taps, **path):
                    self.passes(test, **path)

    # TRLC-LINKS: REQ-SND-140
    def test_an_output_that_does_not_come_is_a_short_gap(self):
        """Whether the engine stops a late run, lets it go on, or does not take the channel, once and in a row."""
        for taps in LATE:
            test = self.build("accfir_late_test", taps)
            for way, blocks in itertools.product("012", "01234"):
                with self.subTest(taps=taps, way=way, blocks=blocks):
                    self.passes(test, way, blocks)

    # TRLC-LINKS: REQ-SND-140
    def test_the_gap_is_a_glide_and_the_late_output_is_not_read(self):
        """Once, in a row, and again while the tail comes back; the late buffer holds numbers that are none."""
        for taps in LATE:
            test = self.build("accfir_glide_test", taps)
            for late in "0", "1", "11", "111", "101", "1101", "10101", "1001":
                with self.subTest(taps=taps, late=late):
                    self.passes(test, late)


if __name__ == "__main__":
    unittest.main()
