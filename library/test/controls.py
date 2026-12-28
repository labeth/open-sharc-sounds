# SPDX-License-Identifier: GPL-3.0-or-later
# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
"""Whether a control does what its label says, at the default setting and in every preset.

A rule names the labels it is for and what turning the control from its lowest to its highest value
must do to the response: `up` rises against `against`, by at least `least` dB."""

import math
import re
from dataclasses import dataclass

import character

LOW, MIDDLE, HIGH = (40, 125), (400, 800), (3150, 8000)


@dataclass
class Rule:
    labels: tuple
    up: tuple
    against: tuple
    least: float


RULES = (
    Rule(
        (
            "Bass",
            "Low",
            "Low End",
            "Body",
            "Low Gain",
            "Low Boost",
            "Deep",
            "Depth",
            "Resonance",
            "Low Voice",
        ),
        LOW,
        HIGH,
        1.5,
    ),
    Rule(
        (
            "Treble",
            "High",
            "Tone",
            "Presence",
            "Bright",
            "High Boost",
            "High Gain",
            "HF Drive",
            "Horn",
            "Boost",
            "Tilt",
        ),
        HIGH,
        LOW,
        3,
    ),
    Rule(("Middle", "Mid", "Mids"), MIDDLE, LOW, 2),
    Rule(("Middle", "Mid"), MIDDLE, HIGH, 1),
    Rule(("Contour", "Scoop"), LOW, MIDDLE, 8),
    Rule(("Filter", "Position", "Angle", "Cut"), LOW, HIGH, 2),
    Rule(("High Cut",), HIGH, LOW, 1),
    Rule(("Low Cut",), HIGH, LOW, 7),
    Rule(("Tight",), HIGH, LOW, 4),
)
# (sound, label): the label means something else there; (sound, label, preset): the setting leaves the
# control nothing to do. What each does instead is in promises.py or units_eq.py.
OTHER = {
    ("passive", "High Cut"),  # a shelf in steps, above these bands
    ("dynamic", "Low Gain"),
    ("dynamic", "High Gain"),  # act on loud signals only
    ("console", "Middle"),
    ("sweepmetal", "Mid"),  # bells at a frequency of their own
    ("treblebooster", "Boost"),  # the gain of the whole sound
    ("cleanboost", "Boost"),
    ("bassgrowl", "Boost"),
    ("buzz", "High"),  # a resonance at 1 kHz
    ("blend", "Bass", "Mid Push"),
    ("blend", "Bass", "Full Clip"),  # shapes the clean path only
    ("notch", "Mids", "Thin and Mean"),  # no dip to fill with Tone at the end
    ("basslarge", "Middle", "Pick Attack"),  # Mid Freq is above the band of the rule
    ("cleanlarge", "Bright", "Pushed Combo"),  # the capacitor is bypassed at full gain
    ("cuts", "Resonance"),  # a peak at the corner: units_eq.py
    ("ircab", "Low Cut", "Half Direct"),  # half of the signal goes past the filters
    ("passive", "High Boost", "Silk"),
}  # a broad bell at 12 kHz
# The least change a player hears, in units of character.TOLERANCE: 1 dB in a third octave, 0.7 dB of
# level, 1.5 dB of a harmonic, 6 ms and a tenth of a time.
HEARD = 1


# TRLC-LINKS: REQ-SND-823
def ends(sound, table, label):
    """Each setting with the control at its lowest and at its highest value."""
    at = [c.label for c in sound.controls].index(label)
    control = sound.controls[at]
    for name, values in table:
        for value in (control.lo, control.hi):
            yield name, [value if i == at else v for i, v in enumerate(values)]


# TRLC-LINKS: REQ-SND-823
def turned(sound, table, label):
    """(setting, response at the lowest value, at the highest value) of a control."""
    got = [
        character.Voice(r)
        for r in character.measure(sound, list(ends(sound, table, label)), "bands")
    ]
    return list(zip([name for name, _ in table], got[::2], got[1::2], strict=True))


# TRLC-LINKS: REQ-SND-823
def follows(rule, low, high):
    """dB that `up` gains on `against` when the control goes up."""
    return (high.band(*rule.up) - low.band(*rule.up)) - (
        high.band(*rule.against) - low.band(*rule.against)
    )


# TRLC-LINKS: REQ-SND-823
def expected(sound, label, setting):
    preset = setting.removeprefix("preset:").replace("_", " ")
    return not {(sound.path.stem, label), (sound.path.stem, label, preset)} & OTHER


# TRLC-LINKS: REQ-SND-823
def each(sound, table, chosen):
    """(control, setting, response at the lowest value, at the highest) of the chosen controls."""
    return ((c, *row) for c in sound.controls if chosen(c) for row in turned(sound, table, c.label))


# TRLC-LINKS: REQ-SND-823
def rules_of(control):
    return [] if control.choices else [r for r in RULES if control.label in r.labels]


# TRLC-LINKS: REQ-SND-823
def broken(rule, low, high):
    """What is wrong if turning a control up does too little for its rule."""
    got = follows(rule, low, high)
    return (
        []
        if got >= rule.least
        else [
            f"{rule.up[0]} to {rule.up[1]} Hz by {got:.1f} dB against {rule.against[0]} to "
            f"{rule.against[1]} Hz"
        ]
    )


# TRLC-LINKS: REQ-SND-823
def tone(sound, table):
    """Errors of the tone controls."""
    for control, name, low, high in each(sound, table, rules_of):
        faults = [e for rule in rules_of(control) for e in broken(rule, low, high)]
        if faults and expected(sound, control.label, name):
            yield f"{name}: {control.label} moves " + ", ".join(faults)


# TRLC-LINKS: REQ-SND-823
def level(sound, table):
    """The output level control moves everything by exactly what it shows."""
    if sound.path.stem == "swell":
        return  # an impulse is over before the swell opens; the dead control test has it
    for control, name, low, high in each(sound, table, lambda c: c.label == "Level"):
        moves = [high.band(f) - low.band(f) for f in (100, 1000, 6300)]
        if any(abs(m - (control.hi - control.lo)) > 0.3 for m in moves):
            yield f"{name}: Level moves 100, 1000 and 6300 Hz by {moves} dB"


# TRLC-LINKS: REQ-SND-823
def shown(control):
    """The frequency that is the label of an equaliser band, None for other controls."""
    found = re.fullmatch(r"([\d.]+) (k?)Hz", control.label)
    return float(found[1]) * (1000 if found[2] else 1) if found else None


# TRLC-LINKS: REQ-SND-823
def bell(sound, table):
    """The bands of an equaliser that are labelled with a frequency peak there."""
    for control, name, low, high in each(sound, table, shown):
        lift = [b - a for a, b in zip(low.row["bands"], high.row["bands"], strict=True)]
        got = 25 * 2 ** (lift.index(max(lift)) / 3)
        if abs(math.log2(got / shown(control))) > 0.35:
            yield f"{name}: the {control.label} band peaks at {got:.0f} Hz"


# TRLC-LINKS: REQ-SND-823
def later(a, b):
    """The change of a time in units of the smallest one that is heard."""
    return abs(a - b) / (character.TIME_MS + 0.1 * abs(a))


# TRLC-LINKS: REQ-SND-823
def difference(a, b):
    """The largest change between two measurements, in units of what character.py lets pass."""
    parts = [
        character.largest(key, a, b) / limit
        for key, limit in character.TOLERANCE.items()
        if key in a
    ]
    return max(parts + list(map(later, a.get("timing", []), b.get("timing", []))))


# TRLC-LINKS: REQ-SND-823
def values(control):
    if control.choices:
        return [v for _, v in control.choices]
    return [control.lo, (control.lo + control.hi) / 2, control.hi]


# TRLC-LINKS: REQ-SND-823
def sweep(sound, base, i):
    """Settings that differ from `base` in control i only."""
    return [
        ("x", [v if k == i else x for k, x in enumerate(base)]) for v in values(sound.controls[i])
    ]


# TRLC-LINKS: REQ-SND-823
def heard(control, got):
    """Whether the measurements of a sweep differ enough: any two of a knob, all choices of a menu."""
    pairs = (difference(a, b) for k, a in enumerate(got) for b in got[k + 1 :])
    return (all if control.choices else any)(p >= HEARD for p in pairs)


# TRLC-LINKS: REQ-SND-823
def dead(sound, table):
    """Controls whose values make no difference in any setting, and menus with equal choices."""
    for i, control in enumerate(sound.controls):
        tries = (
            character.measure(sound, sweep(sound, base, i), what)
            for what in ("bands", "character")
            for _, base in table
        )
        if (sound.path.stem, control.label) not in SILENT and not any(
            heard(control, got) for got in tries
        ):
            yield f"{control.label} makes no difference"


# Controls that need a signal, another setting or an item that the measurements do not have, and where
# each is tested instead.
SILENT = {
    ("capture", "Model"),
    ("capture", "Input"),
    ("ircab", "Length"),  # test_library.py
    ("acoustic", "Notch Freq"),  # families.py
    ("gate", "Attack"),
    ("gate", "Release"),
    ("gate", "Hold"),
    ("gate", "Hysteresis"),
    ("deharsh", "Release"),
}  # units_dynamics.py


# TRLC-LINKS: REQ-SND-823
def errors(sound, table):
    return [e for test in (tone, level, bell, dead) for e in test(sound, table)]
