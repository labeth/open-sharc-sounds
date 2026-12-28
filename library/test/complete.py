#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
"""Whether a complete chain of the dearest sounds fits the unit, and one with the chord shifter
(ADR-SND-SOUND-COST, ADR-SND-SINGLE-COST).

  python3 library/test/complete.py          measures every sound of the chain's classes first

The host of the unit places the modules that soundc builds: `ohfw-xtask fits` of open-helixlt-firmware, which
is beside this repository. A sound that can play an impulse response counts with one."""
import concurrent.futures as cf
import json
import os
import re
import sys
import tempfile
import tomllib
from pathlib import Path

import cost
import families
import sounds

HOST = sounds.LIB.parent.parent / "open-helixlt-firmware/host/Cargo.toml"
FITS = ["cargo", "run", "--quiet", "--manifest-path", HOST, "-p", "ohfw-xtask", "--", "fits"]
LIMITS = tomllib.loads((sounds.ABI / "limits.toml").read_text())
RESPONSE = re.compile(r'"resource": "ir"|\[resource:ir\]')
RESPONSE_CYCLES = LIMITS["items"]["ir"] + LIMITS["items"]["ir_wait"]
CLASSES = ("dynamics", "drive", "amp", "cab", "eq", "modulation", "delay", "reverb", "pitch")
# The chain in its order: a class, the sounds of it that count (all if None), and how many of them.
CHAIN = (("dynamics", families.GATES, 1), ("dynamics", families.COMPRESSORS, 1), ("drive", None, 2),
         ("amp", None, 1), ("cab", None, 1), ("eq", None, 1), ("modulation", None, 1), ("delay", None, 1),
         ("reverb", None, 1))
# The chord shifter has a DSP to itself, so its chain is a shorter one.
SHIFTED = (("pitch", ("chord_shifter",), 1), ("amp", None, 1), ("cab", None, 1), ("delay", None, 1),
           ("reverb", None, 1))
# One with a stereo effect in front of the amplifier, for an amplifier whose input the player sets to stereo.
WIDE = (("modulation", None, 1), *SHIFTED[1:])


# TRLC-LINKS: REQ-SND-082
def responses(path):
    """How many impulse responses a sound plays: its controls for them."""
    source = path.with_suffix(".ui.json") if path.suffix == ".c" else path
    return len(RESPONSE.findall(source.read_text()))


# TRLC-LINKS: REQ-SND-082
def loaded(cycles):
    """{path: cycles of a block}, with those that the unit adds for the responses of a sound."""
    return {p: c + responses(p) * RESPONSE_CYCLES for p, c in cycles.items()}


# TRLC-LINKS: REQ-SND-082
def dearest(cycles, places=CHAIN):
    """The paths of a chain, from {path: cycles of a block} of the library's sounds."""
    chain = []
    for cls, names, count in places:
        of = [p for p in cycles if p.parent.name == cls and (names is None or p.stem in names)]
        chain += sorted(of, key=cycles.get, reverse=True)[:count]
    return chain


# TRLC-LINKS: REQ-SND-082, REQ-SND-424
def keep(cycles):
    """Writes the measured cycles where a divided run collects them (parts.py)."""
    if os.environ.get("LIBRARY_COSTS_OUT"):
        Path(os.environ["LIBRARY_COSTS_OUT"]).write_text(
            json.dumps({Path(p).relative_to(sounds.LIB).as_posix(): c for p, c in cycles.items()}))


# TRLC-LINKS: REQ-SND-082, REQ-SND-424
def kept(paths):
    """{path: cycles} as the parts of a divided run measured them, empty in any other run. Each of these sounds
    has to be among them, for a dearest sound that is missing would make the chain too cheap unseen."""
    if not os.environ.get("LIBRARY_COSTS"):
        return {}
    cycles = {sounds.LIB / p: c for p, c in json.loads(Path(os.environ["LIBRARY_COSTS"]).read_text()).items()}
    missing = sorted(str(p) for p in paths if p not in cycles)
    if missing:
        raise AssertionError(f"the parts have not measured {', '.join(missing)}")
    return cycles


# TRLC-LINKS: REQ-SND-082
def build(path, out):
    """Builds the module `out` of a sound and returns its cycles per block."""
    with tempfile.TemporaryDirectory(prefix="snd-") as work:
        sound = sounds.load(path, work)
        cycles, _ = cost.measure(sound)
        out.write_bytes((sound.dir / "module.ohx").read_bytes())
    return cycles


# TRLC-LINKS: REQ-SND-082
def place(chain, stereo=None):
    """What the unit's host says about the chain, in which the sounds of the class `stereo` have their input
    set to stereo; a BuildError with the reason if it does not fit."""
    with tempfile.TemporaryDirectory(prefix="chain-") as work:
        modules = [Path(work) / f"{i:02}.ohx" for i in range(len(chain))]
        for path, module in zip(chain, modules, strict=True):
            build(path, module)
        marks = ["stereo:" if path.parent.name == stereo else "" for path in chain]
        return sounds.must("fits", [*FITS, *(f"{mark}{m}" for mark, m in zip(marks, modules, strict=True))])


# TRLC-LINKS: REQ-SND-082
def measured():
    """{path: cycles of a block} of every sound of the chain's classes."""
    paths = [p for cls in CLASSES for p in sorted((sounds.LIB / cls).glob("*.*")) if p.suffix in (".dsp", ".c")]
    with tempfile.TemporaryDirectory(prefix="cost-") as work, cf.ThreadPoolExecutor(2) as pool:
        outs = [Path(work) / f"{i}.ohx" for i in range(len(paths))]
        return dict(zip(paths, pool.map(build, paths, outs), strict=True))


# TRLC-LINKS: REQ-SND-082
def show(chain, cycles):
    """Prints a chain and what the host says about it; whether it fits."""
    for path in chain:
        print(f"{path.parent.name}/{path.stem:24} {cycles[path] / cost.ONE_PERCENT:5.1f} %")
    try:
        print(place(chain))
    except sounds.BuildError as e:
        print(f"does not fit: {e}")
        return False
    return True


# TRLC-LINKS: REQ-SND-082
def main():
    cycles = loaded(measured())
    fits = [show(dearest(cycles, places), cycles) for places in (CHAIN, SHIFTED)]
    return 0 if all(fits) else 1


if __name__ == "__main__":
    sys.exit(main())
