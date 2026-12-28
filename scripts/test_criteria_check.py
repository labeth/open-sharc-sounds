# SPDX-License-Identifier: GPL-3.0-or-later
# ENGMODEL-OWNER-UNIT: FU-SND-POLICY
"""Tests of criteria_check.py, and the check itself on the model of this repository."""

import unittest

import criteria_check as check

MODEL = """\
- id: REQ-SND-001
  title: One
  verificationCriteria: The test a_tone_is_heard,
    and tools/cost.py.
  status: approved
- id: REQ-SND-002
  verificationCriteria: 'The test in open-helixlt-sounds, not_here.'
# ---- a heading ----
"""


class Criteria(unittest.TestCase):
    # TRLC-LINKS: REQ-SND-420
    def test_criteria_are_read_over_lines(self):
        want = [("REQ-SND-001", "The test a_tone_is_heard, and tools/cost.py."),
                ("REQ-SND-002", "'The test in open-helixlt-sounds, not_here.'")]
        self.assertEqual(list(check.criteria(MODEL)), want)

    # TRLC-LINKS: REQ-SND-420
    def test_a_name_that_is_gone_is_told(self):
        one, other = (text for _, text in check.criteria(MODEL))
        self.assertEqual(check.missing(one, ["dsp/tools/cost.py"], {"a_tone_is_heard"}), [])
        self.assertEqual(check.missing(one, ["dsp/tools/discost.py"], {"a_tone"}), ["tools/cost.py", "a_tone_is_heard"])
        self.assertEqual(check.missing(other, [], set()), [])

    # TRLC-LINKS: REQ-SND-420
    def test_the_criteria_of_this_model_name_what_is_here(self):
        self.assertEqual(check.main(), 0)


if __name__ == "__main__":
    unittest.main()
