#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
"""What a sound with an impulse response does on the simulated unit when the run of the FIR accelerator is late:
late_run.c beside it gives the accelerator more to do than fits into a block. A run that is late once goes on for
one more block; one that is late twice is stopped by the engine. The engine counts every block in which a run is
late: one for a run that goes on, two for one that it stops. While all runs are too long, a run begins every second
block either way; were it not stopped, it would be every third, and fewer blocks would count."""

import math
import re
import tempfile
import unittest
from pathlib import Path

import needs
import on_unit
import sounds

MS = on_unit.MS
START, END = 500, 760  # ms: the accelerator gets too much from START on
STEP = 0.12  # of the peak: test_accfir.py asks the same of the convolution alone
SETTLED = 100  # ms after which the filters of the sound have forgotten the gap
SAME = 1e-3  # of the peak
CASES = {"late in one block": (3, 1), "late for 20 ms": (3, 20), "stopped once": (6, 1), "stopped for 20 ms": (6, 20)}
AFTER_COUNT = 3  # words of the engine's state (g_eng, engine.h) from acc_late on, which are its last
NODE = """\
0 1 node 2 m3 0 0 in=in7 out=g2
0 1 graph_end
"""


# TRLC-LINKS: REQ-SND-140
def script(work):
    """The scene of on_unit.py with the cabinet and late_run.c beside it."""
    response = [math.exp(-i / 500) * (0.5 if i % 7 < 3 else -0.4) for i in range(1920)]
    text = on_unit.prepared(work, sounds.LIB / "cab/ircab.c", response).read_text()
    module = work / "late.ohx"
    sounds.build(sounds.HERE / "late_run.c", module)
    first, rest = text.split("\n", 1)
    return f"{first}\n0 1 module 3 {module}\n" + rest.replace("0 1 graph_end\n", NODE, 1)


# TRLC-LINKS: REQ-SND-140
def counter():
    """The arguments that let dsp-render say the count of late blocks; its place is in the map beside the image."""
    table = Path(on_unit.IMAGE).with_suffix(".map")
    words = re.search(r"^\s*0x\w+\s+(\d+) = \w _g_eng$", table.read_text(), re.MULTILINE)
    return "--map", table, "--watch", f"g_eng+{int(words[1]) - AFTER_COUNT}"


# TRLC-LINKS: REQ-SND-140
def counted(told):
    """How many blocks of DSP 1 found a run late, at the end."""
    return int(re.findall(r"run dsp1 .* g_eng\+\d+=(0x[0-9a-f]+)", told)[-1], 16)


# TRLC-LINKS: REQ-SND-140
def moves(x):
    """The largest step from one sample to the next."""
    return max(abs(a - b) for a, b in zip(x, x[1:], strict=False))


@needs.tools("DSP_RENDER", "ENGINE_LDR")
class LateRun(unittest.TestCase):
    # TRLC-LINKS: REQ-SND-140
    @classmethod
    def setUpClass(cls):
        place = tempfile.TemporaryDirectory(prefix="snd-")
        cls.addClassCleanup(place.cleanup)
        cls.work = Path(place.name)
        cls.script = script(cls.work)
        cls.right, cls.usual = cls.heard("")

    # TRLC-LINKS: REQ-SND-140
    @classmethod
    def heard(cls, changes):
        """(the sound, how many blocks found a run late)"""
        path = cls.work / "scene.txt"
        path.write_text(cls.script + changes)
        tone = [0.25 * math.sin(0.05 * k) for k in range(END * MS)]
        sound, told = on_unit.played(cls.work, tone, ["--script", path, *counter()])
        return sound, counted(told)

    # TRLC-LINKS: REQ-SND-140
    def test_a_late_run_is_a_gap_without_a_click(self):
        top = max(map(abs, self.right[(START - 50) * MS :]))
        late = {}
        for name, (channels, length) in CASES.items():
            with self.subTest(name):
                got, late[name] = self.heard(f"{START} 1 param 2 0 {channels} 0\n{START + length} 1 param 2 0 0 0\n")
                apart = [abs(a - b) / top for a, b in zip(got, self.right, strict=True)]
                again = (START + length + SETTLED) * MS
                self.assertLess(max(apart[: START * MS]), SAME, "before the run is late")
                self.assertGreater(max(apart), 0.1, "the run was not late")
                self.assertLess(max(apart[again:]), SAME, "after the gap")
                self.assertLess(moves(got[(START - 50) * MS :]), STEP * top + moves(self.right[(START - 50) * MS :]))
        self.assertEqual(self.usual, 0, "no run is late without late_run.c at work")
        self.assertEqual((late["late in one block"], late["stopped once"]), (1, 2), late)
        self.assertGreater(late["late for 20 ms"], 10, late)
        self.assertEqual(late["stopped for 20 ms"], 2 * late["late for 20 ms"], late)


if __name__ == "__main__":
    unittest.main()
