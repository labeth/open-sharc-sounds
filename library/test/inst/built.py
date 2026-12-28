# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
# SPDX-License-Identifier: GPL-3.0-or-later
"""Modules as soundc builds them for the unit, once in a run of the tests: a build measures the module on the simulated
DSP and takes a minute or more."""
import atexit
import re
import sys
import tempfile
from functools import cache
from pathlib import Path
from typing import NamedTuple

from sound import LIBRARY

sys.path.append(str(LIBRARY / 'test'))
import sounds

PEAK = re.compile(r'(\d+) cycles per block at most')
SIZE = re.compile(r'code (\d+) instructions, data (\d+) words, state (\d+) internal')
MODULES = tempfile.TemporaryDirectory(prefix='snd-')
atexit.register(MODULES.cleanup)


class Part(NamedTuple):
    """What a module takes of one DSP: cycles of its worst block, instructions, words of internal memory."""
    cycles: int
    code: int
    words: int


class Module(NamedTuple):
    file: Path
    parts: list


# TRLC-LINKS: REQ-SND-874, REQ-SND-885
@cache
def module(path):
    """The built module of a source; a sound that soundc refuses is an error (those of unproven.txt it builds as
    experimental)."""
    file = Path(MODULES.name) / (path.stem + '.ohx')
    told = sounds.build(path, file)
    parts = [Part(int(peak), int(code), int(data) + int(state))
             for peak, (code, data, state) in zip(PEAK.findall(told), SIZE.findall(told), strict=True)]
    return Module(file, parts)
