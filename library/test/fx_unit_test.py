# SPDX-License-Identifier: GPL-3.0-or-later
# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
"""The impulse reverb on the simulated unit: the real engine image with its FIR accelerator (on_unit.py), also without
its response."""
import array
import random
import sys
import tempfile
from pathlib import Path

import on_unit
import sounds
from fx_checks import off_the_sum
from fx_signal import ping

DIRECT = 1046  # taps that irverb.c gives to the core and the accelerator; the rest it transforms
LATER = 3000
LENGTH = 6000
# IR, Spread, Low Cut, High Cut and Mix, in the order of params[] in irverb.c
SETTINGS = "".join(f"0 1 param 1 {number} {value} 0\n" for number, value in ((0, 2), (3, 0), (4, 20), (5, 18), (6, 100)))
STEREO = "in=in7 out=linkout0", "in=in7,in7 out=linkout0,linkout1"  # the wires of one sound, for two channels


# TRLC-LINKS: REQ-SND-833
def heard(responses, x):
    """What the unit plays for x, on both inputs, through the reverb with each of these responses."""
    with tempfile.TemporaryDirectory(prefix="snd-") as out:
        script = on_unit.prepared(Path(out), sounds.LIB / "reverb/irverb.c", responses[0])
        text = script.read_text().replace(*STEREO)
        script.write_text(text.replace("0 1 param 1 0 2 0\n", SETTINGS))
        played = []
        for response in responses:
            (Path(out) / "item.f32").write_bytes(array.array("f", response).tobytes())
            played.append(on_unit.render(Path(out), x, script))
        return played


# TRLC-LINKS: REQ-SND-833
def error():
    """How far a dense response is from its sum of single echoes, in dB beside it.

    The note is low, because the later taps are played at half the sample rate, without the highest octave.
    The echo is the unit's own answer to a response of one tap, so the filters and the converters are in both."""
    draw = random.Random(1)
    taps = [(i, draw.uniform(-1, 1)) for i in range(DIRECT)] + [(LATER, 1.0)]
    dense, single = [0.0] * LENGTH, [1.0] + [0.0] * (LENGTH - 1)
    for at, height in taps:
        dense[at] = height
    got, one = heard((dense, single), [0.0] * 24000 + ping(2000, 0.004) + [0.0] * 7008)
    return off_the_sum(got, one, taps)


# TRLC-LINKS: REQ-SND-814
def without(name):
    """What the unit plays through a sound whose response was never loaded, and through one that has none chosen."""
    x = ping(500, 0.05) + [0.0] * 21600
    played = []
    for number in (2, 0):
        with tempfile.TemporaryDirectory(prefix="snd-") as out:
            script = on_unit.prepared(Path(out), sounds.LIB / name, [1.0])
            lines = [line for line in script.read_text().splitlines(keepends=True) if " resource " not in line]
            text = "".join(lines).replace("0 1 param 1 0 2 0\n", f"0 1 param 1 0 {number} 0\n")
            script.write_text(text.replace(*STEREO) if name == "reverb/irverb.c" else text)
            played.append(on_unit.render(Path(out), x, script))
    return played


if __name__ == "__main__":
    print(f"{error():.0f} dB")
    sys.exit()
