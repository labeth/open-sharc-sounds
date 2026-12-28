# SPDX-License-Identifier: GPL-3.0-or-later
# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
"""Tests that need a tool which not every computer has: the tool's place is in an environment variable.

  @needs.tools("DSP_RENDER", "ENGINE_LDR")      on a test, or on a class of tests

Without the variables the test is skipped, and the run ends with a list of what was skipped; with
TESTS_REQUIRE_TOOLS=1, which CI sets, the test fails. The variables: SOUNDC, the module compiler;
LIBRARY_SHARC=1, build and measure every sound on the simulated DSP; DSP_RENDER and ENGINE_LDR, dsp-render
and the engine image of open-helixlt-firmware. scripts/library-tests.sh sets them all."""

import atexit
import os
import sys
import unittest

ABSENT = []


# TRLC-LINKS: REQ-SND-077
def tools(*names):
    """A decorator: the test runs only where all these variables are set."""
    missing = [n for n in names if not os.environ.get(n)]

    # TRLC-LINKS: REQ-SND-077
    def decorate(test):
        if not missing:
            return test
        why = f"{test.__module__}.{test.__qualname__}: {' and '.join(missing)} not set"
        if os.environ.get("TESTS_REQUIRE_TOOLS") == "1":
            return failing(test, why)
        ABSENT.append(why)
        return unittest.skip(why)(test)
    return decorate


# TRLC-LINKS: REQ-SND-077
def failing(test, why):
    """The test, or every test of the class, fails with the reason."""
    # TRLC-LINKS: REQ-SND-077
    def fail(*_):
        raise AssertionError(why)
    if isinstance(test, type):
        test.setUpClass = classmethod(fail)
        return test
    return fail


@atexit.register
# TRLC-LINKS: REQ-SND-077
def tell():
    for why in ABSENT:
        print(f"not tested: {why}", file=sys.stderr)
