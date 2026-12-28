# SPDX-License-Identifier: GPL-3.0-or-later
# ENGMODEL-OWNER-UNIT: FU-SND-POLICY
"""Tests of limits_check.py on a small repository: python3 -m unittest discover scripts"""
import tempfile
import unittest
from pathlib import Path

import limits_check

CRITERIA = """\
requirements:
- id: REQ-SND-807
  verificationCriteria: >-
    check.py measures. Limits in library/test/cost.py: BUDGET drive 12,
    amp 22; LEVEL drive -26 to -18; CODE_LIMIT 3000. Limits of single
    sounds: drive/quiet level -34 to -20, cycles 9.5.
"""
COST = 'BUDGET = {"drive": 12, "amp": 22}\nLEVEL = {"drive": (-26, -18)}\nCODE_LIMIT = 3000\n'
SOUND = 'declare helix_test "level=-34:-20,cycles=9.5,noalias";\nprocess = _;\n'
ROOM = "[module]\nnormal_cycles = 210000\nlarge_cycles = 234700\nkit_cycles = 150000\n"


class Limits(unittest.TestCase):
    # TRLC-LINKS: REQ-SND-081
    def found(self, criteria=CRITERIA, cost=COST, sound=SOUND):
        """What the check says about a repository with these files."""
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            for name, text in (("model/requirements.yml", criteria), ("library/test/cost.py", cost),
                               ("library/drive/quiet.dsp", sound)):
                (root / name).parent.mkdir(parents=True, exist_ok=True)
                (root / name).write_text(text)
            return list(limits_check.differences(root))

    # TRLC-LINKS: REQ-SND-081
    def test_the_same_numbers_pass(self):
        self.assertEqual(self.found(), [])

    # TRLC-LINKS: REQ-SND-081
    def plans(self, name, text):
        """What the check says about the cycles that one sound in C plans with."""
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            for file, words in ((limits_check.ABI, ROOM), (name, text)):
                (root / file).parent.mkdir(parents=True)
                (root / file).write_text(words)
            return list(limits_check.plans(root))

    # TRLC-LINKS: REQ-SND-081
    def test_a_sound_plans_with_the_cycles_of_its_size_and_class(self):
        unit = '/* declare helix_size "unit"; */\n#define CYCLES %du\n'
        plain = "#define CYCLES %du\n"
        for name, text, right in (("library/keys/grand.c", unit, 234700), ("library/keys/tine.c", plain, 210000),
                                  ("library/drums/kit.c", plain, 150000)):
            with self.subTest(name):
                self.assertEqual(self.plans(name, text % right), [])
                self.assertEqual(self.plans(name, text % 234900), [
                    f"{name} plans with 234900 cycles, {limits_check.ABI} gives it {right}"])

    # TRLC-LINKS: REQ-SND-081
    def test_a_number_changed_in_the_test_is_named(self):
        got = self.found(cost=COST.replace("22", "28"))
        self.assertEqual(got, ["library/test/cost.py BUDGET amp: the model says 22.0, the test 28.0"])

    # TRLC-LINKS: REQ-SND-081
    def test_a_number_changed_in_the_model_is_named(self):
        got = self.found(criteria=CRITERIA.replace("3000", "5000"))
        self.assertEqual(got, ["library/test/cost.py CODE_LIMIT: the model says 5000.0, the test 3000.0"])

    # TRLC-LINKS: REQ-SND-081
    def test_a_table_that_the_file_computes_is_compared(self):
        cost = COST.replace('{"drive": 12, "amp": 22}', '{"drive": 12, **dict.fromkeys(["amp"], 23)}')
        self.assertEqual(len(self.found(cost=cost)), 1)

    # TRLC-LINKS: REQ-SND-081
    def test_a_file_with_plain_numbers_is_read_without_running_it(self):
        self.assertEqual(self.found(cost="import no_such_module\n" + COST), [])
        both = COST.replace("CODE_LIMIT = 3000", "OTHER, CODE_LIMIT = 4, 3000")
        self.assertEqual(self.found(cost="import no_such_module\n" + both), [])

    # TRLC-LINKS: REQ-SND-081
    def test_a_table_of_sounds_is_compared(self):
        criteria = CRITERIA.replace("CODE_LIMIT", "ENDS keys/bells 12, synth/fmbell 6; CODE_LIMIT")
        self.assertEqual(self.found(criteria=criteria, cost=COST + 'ENDS = {"keys/bells": 12, "synth/fmbell": 6}\n'), [])

    # TRLC-LINKS: REQ-SND-081
    def test_both_ends_of_a_range_count(self):
        for old in ("-26", "-18"):
            self.assertEqual(len(self.found(cost=COST.replace(old, "-10"))), 1, old)

    # TRLC-LINKS: REQ-SND-081
    def test_a_class_missing_on_either_side_is_named(self):
        got = self.found(cost=COST.replace('"amp": 22', '"cab": 6'))
        self.assertEqual(got, ["library/test/cost.py BUDGET amp: the model says 22.0, the test nothing",
                               "library/test/cost.py BUDGET cab: the model says nothing, the test 6.0"])

    # TRLC-LINKS: REQ-SND-081
    def test_a_constant_that_is_gone_is_named(self):
        got = self.found(cost=COST.replace("CODE_LIMIT", "OTHER"))
        self.assertEqual(got, ["library/test/cost.py CODE_LIMIT: the model says 3000.0, the test nothing"])

    # TRLC-LINKS: REQ-SND-081
    def test_a_sound_may_not_set_a_limit_that_the_model_lacks(self):
        got = self.found(sound=SOUND.replace("cycles=9.5", "cycles=20,code=4000"))
        self.assertEqual(got, ["single sounds drive/quiet code: the model says nothing, the test 4000.0",
                               "single sounds drive/quiet cycles: the model says 9.5, the test 20.0"])

    # TRLC-LINKS: REQ-SND-081
    def test_a_limit_that_no_sound_uses_any_more_is_named(self):
        self.assertEqual(len(self.found(sound="process = _;\n")), 1)

    # TRLC-LINKS: REQ-SND-081
    def test_a_sentence_that_cannot_be_read_is_an_error(self):
        for wrong in (CRITERIA.replace(".py:", ".py"), ""):
            with self.subTest(wrong), self.assertRaisesRegex(ValueError, "can be read"):
                self.found(criteria=wrong)

    # TRLC-LINKS: REQ-SND-081
    def test_a_sentence_without_a_number_is_an_error(self):
        with self.assertRaises(ValueError):
            self.found(criteria=CRITERIA.replace("amp 22", "amp many"))

    # TRLC-LINKS: REQ-SND-081
    def test_a_name_after_a_comma_is_an_error(self):
        """Else only the first of `CODE_LIMIT 3000, PEAK 2` is compared."""
        for old, new in (("CODE_LIMIT 3000", "CODE_LIMIT 3000, PEAK 2"), ("amp 22", "amp 22, 9"),
                         ("amp 22", "amp 22, amp 23")):
            with self.subTest(new), self.assertRaisesRegex(ValueError, "neither one limit nor a table"):
                self.found(criteria=CRITERIA.replace(old, new))

    # TRLC-LINKS: REQ-SND-081
    def test_a_limit_that_is_stated_twice_with_two_numbers_is_an_error(self):
        for again in ("BUDGET amp 23", "CODE_LIMIT 5000", "BUDGET 9"):
            with self.subTest(again), self.assertRaisesRegex(ValueError, "stated twice"):
                self.found(criteria=f"{CRITERIA}    Limits in library/test/cost.py: {again}.\n")
        self.assertEqual(self.found(criteria=f"{CRITERIA}    Limits in library/test/cost.py: BUDGET amp 22.\n"), [])


if __name__ == "__main__":
    unittest.main()
