# SPDX-License-Identifier: GPL-3.0-or-later
# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
"""The rule for tests that need a tool, on a small suite in a process of its own."""

import os
import subprocess
import sys
import unittest
from pathlib import Path

SUITE = """
import unittest, needs
class One(unittest.TestCase):
    def test_always(self): pass
    @needs.tools("A_TOOL", "B_TOOL")
    def test_with_tools(self): print("ran one")
@needs.tools("A_TOOL")
class Two(unittest.TestCase):
    def test_all(self): print("ran two")
unittest.main()
"""


# TRLC-LINKS: REQ-SND-077
def suite(**env):
    """Exit status and everything that the suite says."""
    known = {k: v for k, v in os.environ.items() if k != "TESTS_REQUIRE_TOOLS"}
    done = subprocess.run([sys.executable, "-c", SUITE], cwd=Path(__file__).parent, env=known | env,
                          capture_output=True, text=True, check=False)
    return done.returncode, done.stdout + done.stderr


class Needs(unittest.TestCase):

    # TRLC-LINKS: REQ-SND-077
    def test_a_missing_tool_is_listed_at_the_end(self):
        status, text = suite(A_TOOL="x")
        self.assertEqual(status, 0)
        self.assertIn("ran two", text)
        last = text.strip().splitlines()[-1]
        self.assertEqual(last, "not tested: __main__.One.test_with_tools: B_TOOL not set")

    # TRLC-LINKS: REQ-SND-077
    def test_a_missing_tool_is_a_failure_where_tools_are_required(self):
        status, text = suite(TESTS_REQUIRE_TOOLS="1", A_TOOL="")
        self.assertEqual(status, 1)
        self.assertIn("One.test_with_tools: A_TOOL and B_TOOL not set", text)
        self.assertIn("Two: A_TOOL not set", text)
        self.assertNotIn("skipped", text)

    # TRLC-LINKS: REQ-SND-077
    def test_with_the_tools_every_test_runs(self):
        status, text = suite(TESTS_REQUIRE_TOOLS="1", A_TOOL="x", B_TOOL="y")
        self.assertEqual(status, 0)
        self.assertTrue("ran one" in text and "ran two" in text and "not tested" not in text, text)


if __name__ == "__main__":
    unittest.main()
