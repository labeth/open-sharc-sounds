# SPDX-License-Identifier: GPL-3.0-or-later
# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
"""The list of the sounds that are not proven, against what soundc says (proven.py)."""
import tempfile
import unittest
from pathlib import Path

import needs
import proven
import sounds

SOUND = """/* declare helix_class "utility";
 * declare author "a";
 * declare license "MIT"; */
#include "block.h"
typedef struct { float a[8]; } st;
static int init(void *p) { (void)p; return 1; }
static void process(void *p, float *const *in, float *const *out, uint32_t n)
{ st *s = p; (void)n; s->a[WORD] = in[0][0]; out[0][0] = s->a[0]; }
const blk_class module_class = { .n_in = 1, .n_out = 1, .state_size = sizeof(st), .init = init, .process = process };
"""


class List(unittest.TestCase):
    # TRLC-LINKS: REQ-SND-073
    def test_only_the_listed_sounds_may_be_unproven(self):
        def check(path):
            return path.startswith("good"), "text"
        self.assertEqual(proven.faults(["good.c", "bad.c"], {"bad.c"}, check), [])
        self.assertEqual(proven.faults(["bad.c"], set(), check), ["bad.c: not proven\ntext"])
        left = proven.faults(["good.c"], {"good.c"}, check)
        self.assertIn("has to leave library/unproven.txt", left[0])

    # TRLC-LINKS: REQ-SND-073
    def test_every_listed_sound_exists(self):
        self.assertTrue(sounds.UNPROVEN)
        for path in sounds.UNPROVEN:
            self.assertTrue((sounds.LIB.parent / path).is_file(), path)

    # TRLC-LINKS: REQ-SND-073
    @needs.tools("SOUNDC")
    def test_soundc_tells_the_two_apart(self):
        with tempfile.TemporaryDirectory(prefix="snd-") as out:
            for word, expected in (("7", True), ("8", False)):
                path = Path(out) / f"at{word}.c"
                path.write_text(SOUND.replace("WORD", word))
                said, text = proven.prove(path)
                self.assertEqual(said, expected, text)


if __name__ == "__main__":
    unittest.main()
