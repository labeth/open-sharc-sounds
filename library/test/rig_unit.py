# SPDX-License-Identifier: GPL-3.0-or-later
# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
"""Whether the unit plays the rigs: its own reader, its footswitches and its own estimate of the load.

  python3 library/test/rig_unit.py [NAME ...]      the highest load of both DSPs with each rig

`ohfw-xtask rig` of open-helixlt-firmware, which is beside this repository, loads the exported preset with
the modules that soundc builds, steps on footswitches 1 to 5 and 7 to 11 twice in a row and moves the pedal."""
import concurrent.futures as cf
import hashlib
import json
import re
import sys
import tempfile
from pathlib import Path

import complete
import rigs
import sounds

PLAY = [*complete.FITS[:-1], "rig"]
STEP = re.compile(r"^\d+ (.+): snapshot (\d+), on ([01]+), load (\d+) and (\d+) permille$", re.MULTILINE)
FIRST_OWN = 7  # the footswitch of a rig's first switch
# % of each DSP that a rig may take, the engine's share included, so that the tuner and more effects find room.
MOST = 71
TIME = complete.LIMITS["time"]
# % that a DSP may use at all, with the margin of the contract: the limit of the rigs in FULL.
WHOLE = 100 * TIME["full"] / TIME["block"]
# The instruments that may fill the unit, and why. A name comes in only by a decision of the project, not to make a test pass.
FULL = {"organ": "The chord shifter needs a DSP to itself, and the smaller shifters add wrong tones to chords."}


# TRLC-LINKS: REQ-SND-096
def meant(rig):
    """{footswitch: (snapshot, blocks that are on)} after each step of the first round."""
    names = [step["sound"] for step in rig["chain"]]
    steps = {}
    for number, shot in enumerate(rig["snapshots"], 1):
        on = [name not in shot.get("off", ()) for name in names]
        steps[number] = number, on
    for number, switch in enumerate(rig["switches"], FIRST_OWN):
        if switch["do"] == "block":
            on = [is_on != (name == switch["sound"]) for name, is_on in zip(names, on, strict=True)]
        steps[number] = len(rig["snapshots"]), on
    return steps


# TRLC-LINKS: REQ-SND-096
def told(out):
    """[(step, snapshot, blocks that are on, load of both DSPs in %)] of what the unit prints."""
    return [(step, int(shot), [c == "1" for c in on], (int(one) / 10, int(two) / 10))
            for step, shot, on, one, two in STEP.findall(out)]


# TRLC-LINKS: REQ-SND-096
def allowed(name):
    """% of each DSP that this rig may take."""
    return WHOLE if name in FULL else MOST


# TRLC-LINKS: REQ-SND-096
def wrong(rig, steps, limit=MOST):
    """What the unit did that the rig does not say, and what leaves too little room."""
    first = {}
    for step, *did in steps:
        first.setdefault(step, did)
    for number, (shot, on) in meant(rig).items():
        did = first.get(f"footswitch {number}", (None, None))[:2]
        if list(did) != [shot, on]:
            yield f"footswitch {number} gives {did[0]} {did[1]}, not {shot} {on}"
    load = most(steps)
    if max(load) > limit:
        yield f"takes {load[0]} and {load[1]} % of the DSPs, at most {limit:g}"


# TRLC-LINKS: REQ-SND-096
def most(steps):
    """The highest load of each DSP in %."""
    return tuple(max(load[dsp] for *_, load in steps) for dsp in (0, 1))


# TRLC-LINKS: REQ-SND-096
def export(chosen, modules, work):
    """Writes the rigs as presets that name the files of their sounds: a sound's name alone plays nothing on the unit."""
    rigs.export(chosen, work)
    items = {name: hashlib.sha256(path.read_bytes()).digest()[:16].hex() for name, path in modules.items()}
    for name, rig in chosen.items():
        path = work / f"{name}.json"
        preset = json.loads(path.read_text())
        for block, step in zip(preset["parts"]["guitar"]["blocks"], rig["chain"], strict=True):
            block["item"] = items[step["sound"]]
        path.write_text(json.dumps(preset))


# TRLC-LINKS: REQ-SND-096
def played(chosen):
    """{name: what the unit did} of the rigs; a BuildError if it does not take one."""
    with tempfile.TemporaryDirectory(prefix="rig-") as place, cf.ThreadPoolExecutor(3) as pool:
        work = Path(place)
        names = sorted({step["sound"] for rig in chosen.values() for step in rig["chain"]})
        modules = {name: work / f"{n}.ohx" for n, name in enumerate(names)}
        list(pool.map(complete.build, map(rigs.source, names), modules.values()))
        export(chosen, modules, work)
        return {name: told(sounds.must("rig", [*PLAY, work / f"{name}.json", work / f"{name}.txt",
                                               *(modules[step["sound"]] for step in rig["chain"])]))
                for name, rig in chosen.items()}


if __name__ == "__main__":
    chosen = rigs.load(sys.argv[1:])
    for name, steps in played(chosen).items():
        print(f"{name:14} {most(steps)} % {'; '.join(wrong(chosen[name], steps, allowed(name))) or 'ok'}")
