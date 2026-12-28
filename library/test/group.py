#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
"""Runs one group of a divided run of the library's tests (parts.py) in a process of its own.

  python3 library/test/group.py SUITE              the names of the tests in a test directory
  python3 library/test/group.py GROUP RESULT       runs the group of that file; the result goes to RESULT

It imports no other file of the tests: two test directories have modules with the same name."""
import json
import sys
import unittest
from pathlib import Path


# TRLC-LINKS: REQ-SND-424
def each(suite):
    """Every single test in a suite of unittest."""
    for test in suite:
        if isinstance(test, unittest.TestSuite):
            yield from each(test)
        else:
            yield test


# TRLC-LINKS: REQ-SND-424
def one(group):
    """Runs a group in this process: {"passed": [...], "skipped": [...], "failed": [...]}."""
    loader = unittest.TestLoader()
    tests = list(each(loader.discover(group["suite"])))
    only, without = set(group["only"]), set(group["without"])
    chosen = [t for t in tests if t.id() not in without and (not only or t.id() in only)]
    result = unittest.TextTestRunner(verbosity=2).run(unittest.TestSuite(chosen))
    # a skipped part of a test (subTest) does not make the test a skipped one
    skipped = {t.id() for t, _ in result.skipped if not hasattr(t, "test_case")}
    bad = [*result.failures, *result.errors]
    # a part of a test (subTest), or what a class prepares, belongs to its test or stands for itself
    failed = {getattr(t, "test_case", t).id() for t, _ in bad} | {t.id() for t in result.unexpectedSuccesses}
    names = {t.id() for t in chosen}
    done = names - skipped - failed if result.wasSuccessful() or failed <= names else set()
    lost = sorted(only - {t.id() for t in tests})
    return {**group, "passed": sorted(done), "skipped": sorted(skipped), "failed": sorted(failed) + lost + loader.errors}


# TRLC-LINKS: REQ-SND-424
def main(args):
    if len(args) == 1:
        loader = unittest.TestLoader()
        print(*(t.id() for t in each(loader.discover(args[0]))), sep="\n")
        return 1 if loader.errors else 0
    done = one(json.loads(Path(args[0]).read_text()))
    Path(args[1]).write_text(json.dumps(done))
    return 1 if done["failed"] else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
