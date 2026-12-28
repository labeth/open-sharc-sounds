# SPDX-License-Identifier: GPL-3.0-or-later
# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
"""Whether the tone network of an amplifier is the one of its circuit, connected to its controls.

The change of the response between two positions of the controls depends on nothing but the network, so
the finished amplifier is compared with the nodal analysis of the circuit (blocks.py)."""

from blocks import STACKS, nodal
from rig import response

AMPLIFIERS = {
    "barking": "stackCrunch",
    "chime": "stackChime",
    "cleanlarge": "stackClean",
    "focused": "stackLead",
    "loose": "stackModern",
    "loudclean": "stackLoud",
    "opencrunch": "stackCrunch",
    "percussive": "stackModern",
    "rawlarge": "stackEarly",
    "smoothlead": "stackLead",
    "touch": "stackCrunch",
    "transistormetal": "stackModern",
    "vocal": "stackCrunch",
}
CENTRE = (5, 5, 5)
POSITIONS = ((9, 5, 5), (2, 5, 5), (5, 9, 5), (5, 1, 5), (5, 5, 9), (5, 5, 2))
FREQS = (80, 250, 800, 3000)
SMALL = 1e-4  # an impulse that no stage bends


# TRLC-LINKS: REQ-SND-824
def network(name, position):
    """dB of the circuit at the frequencies, for control positions from 0 to 10."""
    t, m, b = (v / 10 for v in position)
    if name == "chime":
        m = 1  # no middle control: its resistor is fixed
    return [nodal(STACKS[AMPLIFIERS[name]].branches((t, m, b), f)) for f in FREQS]


# TRLC-LINKS: REQ-SND-824
def amplifier(rig, position):
    """dB of the amplifier at its lowest gain."""
    t, m, b = position
    first = next(iter(rig.controls))
    values = {first: 0, "Treble": t, "Middle": m, "Bass": b}
    if "Middle" not in rig.controls:
        del values["Middle"]
    if "Gate" in rig.controls:
        values["Gate"] = rig.controls["Gate"].lo
    return response(rig, FREQS, **values, size=SMALL)


# TRLC-LINKS: REQ-SND-824
def change(response_at, position):
    """dB between a position of the controls and all in the centre."""
    return [a - b for a, b in zip(response_at(position), response_at(CENTRE), strict=True)]


# TRLC-LINKS: REQ-SND-824
def errors(rig):
    name = rig.sound.path.stem
    for p in POSITIONS if name in AMPLIFIERS else ():
        got = change(lambda q: amplifier(rig, q), p)
        want = change(lambda q: network(name, q), p)
        if max(abs(a - b) for a, b in zip(got, want, strict=True)) > 1:
            yield (
                f"treble, middle, bass {p} change {FREQS} Hz by {[round(v, 1) for v in got]} dB, "
                f"the circuit by {[round(v, 1) for v in want]}"
            )
