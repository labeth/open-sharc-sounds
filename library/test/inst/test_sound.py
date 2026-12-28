# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
# SPDX-License-Identifier: GPL-3.0-or-later
"""A run that tests nothing fails, and so does a sound that gives something else than numbers."""
import os
import unittest
from pathlib import Path
from unittest import mock

import sound
from bench import Bench
from sound import asked, kits, selected, sources


class Selection(Bench):

    # TRLC-LINKS: REQ-SND-424
    def setUp(self):
        asked.cache_clear()
        self.addCleanup(asked.cache_clear)

    # TRLC-LINKS: REQ-SND-424
    def test_a_folder_without_sounds(self):
        with self.assertRaisesRegex(ValueError, 'without sounds'):
            sources('keys', 'drumms')

    # TRLC-LINKS: REQ-SND-424
    def test_paths_that_name_no_sound(self):
        with (mock.patch.dict(os.environ, LIBRARY_PATHS='library/keys/nosuch.dsp'),
              self.assertRaisesRegex(ValueError, 'names no sound')):
            kits()

    # TRLC-LINKS: REQ-SND-424
    def test_a_sound_of_another_folder(self):
        """There is nothing to do then for the kits, and that is no fault: their tests are skipped, not passed."""
        with mock.patch.dict(os.environ, LIBRARY_PATHS='library/keys/piano.c'):
            self.assertEqual(kits(), [])
            self.assertTrue(selected(sound.LIBRARY / 'keys/piano.c'))
            for each in (self.every, self.every_preset):
                with self.assertRaisesRegex(unittest.SkipTest, 'no sound of this test has changed'):
                    each([], self.fail)

    # TRLC-LINKS: REQ-SND-424
    def test_a_test_without_sounds_in_a_run_about_all(self):
        with mock.patch.dict(os.environ, LIBRARY_PATHS=''), self.assertRaisesRegex(AssertionError, 'no sound for this test'):
            self.every([], self.fail)


class Samples(Bench):

    # TRLC-LINKS: REQ-SND-870
    def test_a_sound_that_leaves_the_numbers(self):
        path = Path(self.tmp) / 'growing.dsp'
        path.write_text('process = 1 : + ~ *(1.1) <: _, _;\n')
        with self.assertRaisesRegex(ArithmeticError, 'not finite'):
            self.voice(path).run(1)


if __name__ == '__main__':
    unittest.main()
