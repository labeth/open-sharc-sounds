# SPDX-License-Identifier: GPL-3.0-or-later
# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
"""Do the tests notice when a sound is broken? The part that the runs of the effects and of the guitar sounds share.

A breakage is [sound, what is wrong then, text, replacement]; a sound may name the library file that is changed before
it. Each is applied to a private copy of the library, and the tests of the sound run on it. The lists are chosen from
what the requirements and the texts of a sound promise, not from what the tests measure, so a breakage that gets
through shows what to test, and stays in the list. Only a measured value counts: a test that stops with an exception,
or a control that Faust drops because nothing uses it any more, proves nothing."""
import collections
import concurrent.futures as cf
import functools
import json
import os
import queue
import re
import shutil
import subprocess
import sys
import tempfile
from collections.abc import Callable
from dataclasses import dataclass
from pathlib import Path

import sounds

UNBUILT = ("faust:", "gcc:")
CONTROL = re.compile(
    r"(?:^|;)\s*(\w+)\s*=\s*(?:[^;=\n]*?\b)?(?:hslider|vslider|checkbox|nentry|button|fx\.\w+K\b|gl\.\w+Knob\b)", re.M)
PROCESS = re.compile(r"^process\b(.*?=)", re.M)


class StaleError(Exception):
    """A breakage does not fit the source any more."""


@dataclass
class Tests:
    """What a family of sounds is tested with. (test, what it says) of the first test that finds a fault; whether a
    test finds none in the whole sound; how a line looks that says where a test stopped, not what it measured; the share of
    the breakages that has to be noticed."""
    first: Callable
    whole: Callable
    crashed: re.Pattern
    share: float = 1.0
    workers: int = 3


# TRLC-LINKS: REQ-SND-141, REQ-SND-842
def source(library, where):
    """(file to change, sound to test) of a breakage in a library."""
    *shared, sound = where.split()
    if shared:
        return library / shared[0], sound
    path = library / f"{sound}.dsp"
    return path if path.exists() else path.with_suffix(".c"), sound


# TRLC-LINKS: REQ-SND-141, REQ-SND-842
def attached(text):
    """A Faust sound that shows all of its controls, also those that do nothing any more."""
    head = text[:PROCESS.search(text).start()]
    controls = " + ".join(CONTROL.findall(head)) or "0"
    rest = "par(i, outputs(whole) - 1, _)"
    return PROCESS.sub(r"whole\1", text, count=1) + f"\nprocess = whole : (attach(_, {controls}), {rest});\n"


# TRLC-LINKS: REQ-SND-141, REQ-SND-842
def said(library, script, *arguments):
    """The lines that a test in a library prints about a sound."""
    env = {**os.environ, "SOUND_ABI": str(sounds.ABI)}
    r = subprocess.run([sys.executable, library / "test" / script, *arguments], env=env, capture_output=True, text=True,
                       check=False)
    return (r.stdout + r.stderr).splitlines()


# TRLC-LINKS: REQ-SND-141, REQ-SND-842
def changed(library, breakage):
    """{file: its text} of a library with the breakage in it."""
    where, what, text, other = breakage
    path, sound = source(library, where)
    played = source(library, sound)[0]
    now = {p: p.read_text() for p in (path, played)}
    if text not in now[path]:
        raise StaleError(f"{where}, {what}: {text!r} is not in the source")
    now[path] = now[path].replace(text, other, 1)
    if played.suffix == ".dsp":
        now[played] = attached(now[played])
    return now


# TRLC-LINKS: REQ-SND-141, REQ-SND-842
def noticed(tests, library, breakage):
    """The failures that a breakage causes; [] if it gets through."""
    where, what, *_ = breakage
    broken = changed(library, breakage)
    whole = {p: p.read_text() for p in broken}
    for p, text in broken.items():
        p.write_text(text)
    try:
        test, found = tests.first(library, source(library, where)[1])
    finally:
        for p, original in whole.items():
            p.write_text(original)
    if any(word in line for line in found for word in UNBUILT):
        raise StaleError(f"{where}, {what}: {found[0]}")
    if found and not tests.whole(test, source(library, where)[1]):
        raise StaleError(f"{where}, {what}: the whole sound fails {test} as well")
    return found


# TRLC-LINKS: REQ-SND-141, REQ-SND-842
def tried(tests, copies, breakage):
    """(what came of it, text) for a breakage, on a copy of the library that nobody else uses."""
    name = f"{breakage[0].split()[-1]}: {breakage[1]}"
    library = copies.get()
    try:
        found = noticed(tests, library, breakage)
    except StaleError as e:
        return "STALE", str(e)
    finally:
        copies.put(library)
    if not found:
        return "THROUGH", name
    result = "CRASHED" if tests.crashed.search(found[0]) else "noticed"
    return result, f"{name} ({len(found)} failures: {found[0][5:]})"


# TRLC-LINKS: REQ-SND-141, REQ-SND-842
def enough(count, share):
    """Whether so many breakages were noticed; one that does not fit the source any more shows nothing and has to be mended."""
    return count["noticed"] > 0 and count["STALE"] == 0 and count["noticed"] >= share * count.total()


# TRLC-LINKS: REQ-SND-141, REQ-SND-842
def run(script, tests, names):
    """Tries the breakages in the list beside a script, those of the named sounds or all; the exit status."""
    table = json.loads(Path(script).with_suffix(".json").read_text())
    chosen = [b for b in table if not names or Path(b[0]).name in names]
    count = collections.Counter()
    copies = queue.Queue()
    with tempfile.TemporaryDirectory(prefix="snd-break-") as work, cf.ThreadPoolExecutor(tests.workers) as pool:
        for k in range(tests.workers):
            copies.put(shutil.copytree(sounds.LIB, Path(work) / str(k) / "library"))
        for result, text in pool.map(functools.partial(tried, tests, copies), chosen):
            count[result] += 1
            print(f"{result:8}{text}", flush=True)
    print(f"{count['noticed']} of {len(chosen)} breakages noticed, {count['THROUGH']} got through, "
          f"{count['CRASHED']} only stop a test, {count['STALE']} do not fit the source")
    return int(not enough(count, tests.share))
