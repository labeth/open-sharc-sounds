# SPDX-License-Identifier: GPL-3.0-or-later
# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
"""Sounds that play an item of the user's library, when that item is not there: REQ-SND-814 (item_test.c)."""
import tempfile
import unittest
from pathlib import Path

import fx_unit_test
import needs
import sounds
from fx_signal import rms

RESPONSES = "reverb/irverb.c", "cab/ircab.c"  # the sounds that play an impulse response
CHECKS = "-fsanitize=address,undefined", "-fno-sanitize-recover=all"
SILENT = -80  # dBFS


class Items(unittest.TestCase):
    # TRLC-LINKS: REQ-SND-814
    def test_every_sound_with_a_response_is_named_here(self):
        found = {f"{p.parent.name}/{p.name}" for p in sounds.LIB.glob("*/*.c") if "PF_IR" in p.read_text()}
        self.assertEqual(found - {f"{p.parent.name}/{p.name}" for p in sounds.HERE.glob("*.c")}, set(RESPONSES))

    # TRLC-LINKS: REQ-SND-814
    def test_the_set_up_ends_whatever_the_response_is(self):
        for name in RESPONSES:
            with self.subTest(sound=name), tempfile.TemporaryDirectory(prefix="snd-") as work:
                test = Path(work) / "item_test"
                sounds.must("gcc", ["gcc", "-std=c11", "-O1", *CHECKS, "-I", sounds.HERE, "-I", sounds.LIB / "lib",
                                    "-I", sounds.ABI, sounds.HERE / "item_test.c", sounds.LIB / name, "-o", test, "-lm"])
                done = sounds.run([test], env={"ASAN_OPTIONS": "detect_leaks=0"})  # the stand-in engine frees nothing
                self.assertEqual(done.returncode, 0, done.stdout + done.stderr[:600])
                self.assertGreater(int(done.stdout), 0)

    # TRLC-LINKS: REQ-SND-814
    @needs.tools("DSP_RENDER", "ENGINE_LDR")
    def test_the_unit_plays_a_sound_whose_response_is_missing(self):
        for name in RESPONSES:
            with self.subTest(sound=name):
                missing, none = fx_unit_test.without(name)
                self.assertGreater(rms(none, 0), SILENT)
                self.assertEqual(missing, none)


if __name__ == "__main__":
    unittest.main()
