# SPDX-License-Identifier: GPL-3.0-or-later
# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
"""The choice of the sounds that a change can affect, on a small library."""
import contextlib
import io
import subprocess
import tempfile
import unittest
from pathlib import Path

from changed import EFFECTS, INSTRUMENTS, NOTES, affected, differences

FILES = {
    "library/lib/base.lib": "",
    "library/lib/guitar.lib": 'import("base.lib");',
    "library/lib/inst.lib": "",
    "library/lib/filter.h": '#include "block.h"',
    "crates/soundpack/abi/block.h": "",
    "library/drive/warm.dsp": 'gl = library("guitar.lib");',
    "library/drive/warmer.dsp": 'import("stdfaust.lib");',
    "library/cab/box.c": '#include "filter.h"',
    "library/cab/box.ui.json": "",
    "library/keys/organ.dsp": 'in = library("inst.lib");',
    "library/keys/grand.c": 'declare helix_size "unit";\n#include "strings.h"',
    "library/keys/grand.ui.json": "",
    "library/keys/strings.h": "",
    "library/midi/notes.c": '#include "front.h"',
    "library/midi/notes.ui.json": "",
    "library/midi/front.h": '#include "notes.c"',
    "library/test/late.c": "",
    "library/test/late.ui.json": "",
}
WARM, WARMER = (EFFECTS, "library/drive/warm.dsp"), (EFFECTS, "library/drive/warmer.dsp")
BOX = EFFECTS, "library/cab/box.c"
FOLLOWER = [(NOTES, "library/midi/notes.c"), (INSTRUMENTS, "library/midi/notes.c")]
ORGAN = [(EFFECTS, "library/keys/organ.dsp"), (INSTRUMENTS, "library/keys/organ.dsp")]
GRAND = (INSTRUMENTS, "library/keys/grand.c")


class Changed(unittest.TestCase):
    # TRLC-LINKS: REQ-SND-424
    def setUp(self):
        work = tempfile.TemporaryDirectory()
        self.addCleanup(work.cleanup)
        self.root = Path(work.name).resolve()
        for name, text in FILES.items():
            self.write(name, text)

    # TRLC-LINKS: REQ-SND-424
    def write(self, name, text):
        path = self.root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text)

    # TRLC-LINKS: REQ-SND-424
    def assert_affected(self, changed, expected):
        with contextlib.redirect_stderr(io.StringIO()):  # which sounds another test covers
            self.assertCountEqual(affected(self.root, changed), expected)

    # TRLC-LINKS: REQ-SND-424
    def test_a_sound_is_affected_by_its_own_files_only(self):
        self.assert_affected(["library/drive/warm.dsp"], [WARM])
        self.assert_affected(["library/drive/warm.presets.json"], [WARM])
        self.assert_affected(["library/CATALOGUE-guitar.md", "studio/src/main.ts"], [])

    # TRLC-LINKS: REQ-SND-424
    def test_a_shared_file_affects_every_sound_that_uses_it(self):
        self.assert_affected(["library/lib/guitar.lib"], [WARM])
        self.assert_affected(["library/lib/base.lib"], [WARM])  # through guitar.lib
        self.assert_affected(["crates/soundpack/abi/block.h"], [BOX])
        self.assert_affected(["library/lib/inst.lib"], ORGAN)

    # TRLC-LINKS: REQ-SND-424
    def test_a_deleted_file_affects_the_sounds_that_still_name_it(self):
        (self.root / "library/lib/base.lib").unlink()
        self.assert_affected(["library/lib/base.lib"], [WARM])

    # TRLC-LINKS: REQ-SND-424
    def test_files_that_include_each_other_end(self):
        self.assert_affected(["library/midi/front.h"], FOLLOWER)

    # TRLC-LINKS: REQ-SND-424
    def test_a_sound_in_two_parts_goes_to_the_instruments_alone(self):
        self.assert_affected(["library/keys/strings.h"], [GRAND])

    # TRLC-LINKS: REQ-SND-424
    def test_changed_tests_run_on_all_their_sounds(self):
        self.assert_affected(["library/test/judge.py"], [WARM, WARMER, BOX, ORGAN[0]])
        self.assert_affected(["library/test/inst/measures.py"], [ORGAN[1], GRAND, FOLLOWER[1]])
        self.assert_affected(["library/midi/test/pluck.py"], [FOLLOWER[0]])
        self.assert_affected(["library/test/records/drive.json"], [WARM, WARMER])

    # TRLC-LINKS: REQ-SND-424
    def test_a_changed_builder_is_tried_on_a_sound_of_each_group(self):
        some = [WARM, BOX, *ORGAN, GRAND, *FOLLOWER]  # warmer.dsp is of the same group as warm.dsp
        for file in ("crates/soundc/src/main.rs", "crates/sound-dsp/c/biquad.c", "TOOLCHAIN_REF"):
            self.assert_affected([file], some)
        self.assert_affected(["TOOLCHAIN_REF", "library/drive/warmer.dsp"], [*some, WARMER])
        self.assert_affected(["crates/sound-bench/src/lib.rs", "docs/TOOLCHAIN_REF.md"], [])

    # TRLC-LINKS: REQ-SND-424
    def test_without_a_base_every_sound_is_affected(self):
        self.assert_affected(None, [WARM, WARMER, BOX, *ORGAN, GRAND, *FOLLOWER])

    # TRLC-LINKS: REQ-SND-424
    def test_a_renamed_file_counts_under_both_names(self):
        def git(*args):
            subprocess.run(["git", "-C", self.root, "-c", "user.name=test", "-c", "user.email=test@localhost",
                            *args], check=True, capture_output=True)
        git("init")
        git("add", ".")
        git("commit", "-m", "before")
        git("mv", "library/lib/inst.lib", "library/lib/other.lib")
        git("commit", "-m", "after")
        self.assertCountEqual(differences(self.root, "HEAD~1"),
                              ["library/lib/inst.lib", "library/lib/other.lib"])


if __name__ == "__main__":
    unittest.main()
