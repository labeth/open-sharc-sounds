# SPDX-License-Identifier: GPL-3.0-or-later
# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
"""Loudness of the presets and how far they are apart, the Mix control, and what a sound does with two channels."""

import re
from itertools import combinations

import controls
import measures
import rig as measuring

SPREAD = 4  # dB a preset may differ from the default setting
BOOST_SPREAD = 1.5  # and a boost from what is stated for it
# Presets that are there to be louder, and by how many dB: a boost in front of an amplifier, a lift for a solo.
BOOSTS = {
    ("cleanboost", "Bright Push"): 4,
    ("cleanboost", "Fat Push"): 4,
    ("blend", "Clean Boost"): 6.5,
    ("middle", "Amp Tightener"): 9,
    ("treblebooster", "Amp Pusher"): 11,
    ("vintage", "Amp Kicker"): 8,
    ("limiter", "Louder"): 8.5,
    ("limiter", "Flat Out"): 12,
    ("guitar7", "Solo Boost"): 8.5,
    ("parametric", "Lead Lift"): 5,
}
# Presets that are quieter by design, and by at most how much.
QUIET = {
    ("swell", "Pad"): 14,
    ("swell", "Slow Bloom"): 18,
}  # still rising when the chord is measured


# TRLC-LINKS: REQ-SND-827
def allowed(name, preset):
    """How many dB a preset may be from the default setting."""
    if (name, preset) in BOOSTS:
        return BOOSTS[name, preset] - BOOST_SPREAD, BOOSTS[name, preset] + BOOST_SPREAD
    return -QUIET.get((name, preset), SPREAD), SPREAD


# TRLC-LINKS: REQ-SND-827
def loudness(path, voices):
    """Presets that are louder or softer than the default without being meant to. Those of an amplifier and of a
    cabinet are measured in the usual chain, as the ear hears them, by chain.py."""
    if path.parent.name in ("amp", "cab"):
        return
    start = voices[0].row["level"]
    for v in voices[1:]:
        change = v.row["level"] - start
        least, most = allowed(path.stem, v.preset)
        if not least <= change <= most:
            yield f"{v.preset} is {change:+.1f} dB from the default, not {least} to {most}"


APART = 1  # dB between two presets; one step of a tone knob is about 0.5
# Or three times what character.py lets pass. The distance compares spectrum and course of a phrase that is loud
# enough to keep every gate open: it does not hear a threshold, a hold or a release. So the presets of a gate
# or of a fader for noise may be 0 dB apart by it, and differ here, by the way they open and close.
HEARD = 3


# TRLC-LINKS: REQ-SND-808
def distinct(rig, table, voices):
    """Presets that sound like the default or like each other, all with an item of the library if one is played."""
    items = {i for i, c in enumerate(rig.sound.controls) if "resource" in c.meta}
    table = [(name, [1 if i in items else v for i, v in enumerate(row)]) for name, row in table]
    played = [measures.Played(row) for row in rig.sound.measured(table, "played")]
    for (a, v), (b, w) in combinations(zip(played, voices, strict=True), 2):
        near = a.distance(b)
        if near < APART and controls.difference(v.row, w.row) < HEARD:
            yield f"{w.preset} is only {near:.1f} dB from {v.preset}"


# Words that promise less and more distortion than the default setting.
CLEANER = re.compile(
    r"\b(Clean|Jazz|Sparkle|Light|Soft|Edge|Warm|Bedroom|Hint|Jangle|Crystal|Glass)\b"
)
DIRTIER = re.compile(
    r"\b(Lead|Full|Cranked|Saturated|Roar|Fuzz|Wall|Doom|Metal|Singing|Pushed|Up)\b"
)
SLACK = 2  # dB
# Names in which the word means something else, or where the strongest harmonic says little.
OTHERWISE = {
    ("hollow", "Hollow Wall"),
    ("loose", "Scooped Wall"),
    ("clear", "Uneven Edge"),
    ("loudclean", "Fuzz Platform"),
    ("tight", "Loose Doom"),
    ("octave", "Clean Octave"),
    ("octave", "Plain Fuzz"),
    ("rawsmall", "Full Up"),
}


# TRLC-LINKS: REQ-SND-827
def named(path, voices):
    """Presets of drives and amplifiers whose distortion contradicts their name."""
    if path.parent.name not in ("drive", "amp"):
        return
    for v in voices[1:]:
        more = v.distortion() - voices[0].distortion()
        promise = bool(DIRTIER.search(v.preset)) - bool(CLEANER.search(v.preset))
        if promise * more < -SLACK and (path.stem, v.preset) not in OTHERWISE:
            yield f"{v.preset} distorts {more:+.1f} dB against the default"


# TRLC-LINKS: REQ-SND-828
def apart(a, b):
    """dB of the difference of two signals, against the louder one."""
    rest = [x - y for x, y in zip(a, b, strict=True)]
    return measuring.power(rest) - max(measuring.power(a), measuring.power(b))


# TRLC-LINKS: REQ-SND-828
def same_process(rig, x):
    """The two sides are the same process: at the defaults, and off them, where every band is at work."""
    turned = {c.label: c.lo + 0.7 * (c.hi - c.lo) for c in rig.sound.controls if not c.choices}
    for values in ({}, turned):
        off = apart(*rig.both(x, x, **values))
        if off > -80:
            yield f"equal channels come out {off:.0f} dB apart"


# TRLC-LINKS: REQ-SND-828
def own_inputs(rig, left, right):
    """Each output belongs to its own input."""
    a, b = rig.both(left, right)
    c, d = rig.both(right, left)
    if max(apart(a, d), apart(b, c)) > -80:
        yield "swapping the inputs does not just swap the outputs"
    alone, other = rig.both(left, [0.0] * len(left))
    if measuring.power(other) > measuring.power(alone) - 80:
        yield "the left input is heard on the right"


# TRLC-LINKS: REQ-SND-828
def channels(rig):
    """What a sound with two outputs does with them."""
    left, right = (measuring.sine(f, v) for f, v in ((330, -8), (1500, -20)))
    if rig.sound.outputs == 2:
        yield from same_process(rig, left)
    if rig.sound.inputs == 2:
        yield from own_inputs(rig, left, right)


# TRLC-LINKS: REQ-SND-829
def mix(rig):
    """Mix fades between the sound and the direct signal: 0 % is the input, 50 % is half of both."""
    control = rig.controls.get("Mix")
    if control is None or control.hi != 100:
        return
    x = measuring.sine(1000, -20)
    dry, half, wet = (rig.play(x, Mix=v)[measuring.FS // 2 :] for v in (0, 50, 100))
    # The offset filter at the output turns the phase of a low tone a little.
    if apart(dry, x[measuring.FS // 2 :]) > -30:
        yield f"Mix 0 % is {apart(dry, x[measuring.FS // 2 :]):.0f} dB from the direct signal"
    if apart(half, [(a + b) / 2 for a, b in zip(dry, wet, strict=True)]) > -60:
        yield "Mix 50 % is not half of the sound and half of the direct signal"
