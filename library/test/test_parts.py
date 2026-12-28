# SPDX-License-Identifier: GPL-3.0-or-later
# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
"""The division of the library's tests (parts.py), on the real library and on a small directory of tests."""
import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

import changed
import complete
import parts
import sounds

SMALL = '''
import os, unittest
class A(unittest.TestCase):
    def test_good(self): pass
    def test_parts(self):
        for i in range(2):
            with self.subTest(i): self.assertEqual(i, int(os.environ.get("WRONG", i)))
    def test_together(self):
        if os.environ.get("LIBRARY_PATHS"): self.skipTest("needs several sounds")
class B(unittest.TestCase):
    @classmethod
    def setUpClass(cls): assert not os.environ.get("BROKEN")
    def test_prepared(self): pass
'''


class Division(unittest.TestCase):
    # TRLC-LINKS: REQ-SND-424
    def test_every_test_and_every_sound_is_in_a_part(self):
        found = parts.groups(changed.ROOT)
        divided = [g for part in parts.divide(found, 8) for g in part]
        self.assertCountEqual([json.dumps(g) for g in divided], [json.dumps(g) for g in found])
        pairs = [(g["suite"], s) for g in found for s in g["sounds"]]
        self.assertCountEqual(pairs, changed.affected(changed.ROOT, None))

    # TRLC-LINKS: REQ-SND-424
    def test_a_test_that_goes_over_no_sounds_is_in_one_group_only(self):
        found = [g for g in parts.groups(changed.ROOT) if g["suite"] == changed.EFFECTS]
        once = [t for g in found for t in g["only"]]
        self.assertIn("test_parts.Division.test_every_test_and_every_sound_is_in_a_part", once)
        self.assertNotIn("test_library.Library.test_aliasing", once)
        self.assertEqual(len(once), len(set(once)))
        self.assertEqual({tuple(g["without"]) for g in found if g["sounds"]}, {tuple(once)})


class Group(unittest.TestCase):
    # TRLC-LINKS: REQ-SND-424
    def result(self, only=(), without=(), **env):
        """(the status, the result) of a group of the small directory above."""
        with tempfile.TemporaryDirectory() as folder:
            suite, group, result = Path(folder) / "suite", Path(folder) / "group", Path(folder) / "result"
            suite.mkdir()
            (suite / "test_small.py").write_text(SMALL)
            group.write_text(json.dumps({"suite": str(suite), "only": list(only), "without": list(without)}))
            command = [sys.executable, parts.GROUP, str(group), str(result)]
            done = subprocess.run(command, env={"LIBRARY_PATHS": "a", **env}, capture_output=True, check=False)
            return done.returncode, json.loads(result.read_text())

    # TRLC-LINKS: REQ-SND-424
    def test_what_passed_and_what_was_skipped_is_told(self):
        status, result = self.result()
        self.assertEqual((status, result["failed"], result["skipped"]), (0, [], ["test_small.A.test_together"]))
        self.assertEqual(result["passed"], ["test_small.A.test_good", "test_small.A.test_parts", "test_small.B.test_prepared"])

    # TRLC-LINKS: REQ-SND-424
    def test_the_tests_are_chosen_by_name(self):
        only = self.result(only=["test_small.A.test_good"])[1]
        without = self.result(without=["test_small.A.test_good"])[1]
        self.assertEqual(only["passed"], ["test_small.A.test_good"])
        self.assertEqual(without["passed"], ["test_small.A.test_parts", "test_small.B.test_prepared"])

    # TRLC-LINKS: REQ-SND-424
    def test_a_failure_is_never_a_pass(self):
        cases = (("test_small.A.test_parts", "test_small.A.test_parts", {"WRONG": "0"}),
                 ("setUpClass (test_small.B)", "test_small.B.test_prepared", {"BROKEN": "1"}))
        for name, broken, env in cases:
            with self.subTest(name):
                status, result = self.result(**env)
                self.assertEqual((status, result["failed"]), (1, [name]))
                self.assertNotIn(broken, result["passed"])
        self.assertEqual(self.result(only=["test_small.A.gone"])[1]["failed"], ["test_small.A.gone"])

    # TRLC-LINKS: REQ-SND-424
    def test_a_runner_gets_the_command_and_must_leave_a_result(self):
        group = {"suite": "s", "sounds": ["a"], "only": [], "without": []}
        copies, idle = [sys.executable, "-c", "import shutil, sys; shutil.copy(*sys.argv[-2:])"], [sys.executable, "-c", ""]
        for runner, passes in ((copies, True), (idle, False)):
            with (self.subTest(passes=passes), tempfile.TemporaryDirectory() as folder,
                  mock.patch.object(parts, "RUNNER", runner), mock.patch("builtins.print")):
                self.assertEqual(parts.start(group, Path(folder) / "g"), passes)


TESTS = {"s": ["t.one", "t.two"]}
GOOD = {"suite": "s", "sounds": ["x", "y"], "passed": ["t.one", "t.two"], "failed": []}


class Check(unittest.TestCase):
    # TRLC-LINKS: REQ-SND-424, REQ-SND-073
    def test_what_is_missing_is_named(self):
        pairs = [("s", "x"), ("s", "y")]
        cases = {
            None: ([GOOD], ["x", "y"]),
            "s: t.two: passed nowhere": ([{**GOOD, "passed": ["t.one"]}], ["x", "y"]),
            "s: t.two: failed": ([GOOD, {**GOOD, "failed": ["t.two"]}], ["x", "y"]),
            "s: y: not tested": ([{**GOOD, "sounds": ["x"]}], ["x", "y"]),
            "y: not proven": ([GOOD], ["x"]),
        }
        for fault, (results, proven) in cases.items():
            with self.subTest(fault):
                self.assertEqual(parts.faults(results, TESTS, pairs) + parts.unproven([proven], pairs), [fault] if fault else [])


class Costs(unittest.TestCase):
    # TRLC-LINKS: REQ-SND-082, REQ-SND-424
    def test_the_chain_takes_the_costs_of_the_parts_only_when_they_are_complete(self):
        a, b = sounds.LIB / "amp/a.dsp", sounds.LIB / "amp/b.dsp"
        with tempfile.TemporaryDirectory() as folder:
            file = str(Path(folder) / "costs")
            with mock.patch.dict("os.environ", {"LIBRARY_COSTS_OUT": file}):
                complete.keep({str(a): 5})
            with mock.patch.dict("os.environ", {"LIBRARY_COSTS": file}):
                self.assertEqual(complete.kept([a]), {a: 5})
                with self.assertRaisesRegex(AssertionError, "b.dsp"):
                    complete.kept([a, b])
        self.assertEqual(complete.kept([a]), {})


if __name__ == "__main__":
    unittest.main()
