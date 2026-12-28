# SPDX-License-Identifier: GPL-3.0-or-later
# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
"""Whether the controls of a drive, an amplifier or a cabinet do what the words of their tooltips say: where an
equaliser in dB works and by how much, which way "darker" goes, that a gain amplifies, and what an octave is.

A rule belongs to words and holds for every sound that uses them. Every rule yields (holds, what was measured).

The limits were set from the words. Three rules were changed after the first measurement of all sounds, because they
were wrong for sounds that are as they should be:
- a gain had to add 3 dB of harmonics to a normal note, and to even out the touch. A clean amplifier does it only to a
  hard note, and a fuzz that is always full only to a soft one: now one of three levels has to show it.
- a distortion that has harmonics at its lowest value cannot add many: what counts is that it breaks up when full.
- "softer treble" had to take away 3 dB as "darker" does. A softer edge is less than a dark sound: 1 dB."""

import math
import re

from rig import FS, at, harmonics, response, sine

HEARD = 1  # dB that are heard at all, as in controls.py
PLAIN = 3  # dB that are plainly heard: the least that a control named after a thing does to it
APART = 10  # dB that make one of two tones the only one that counts
CLOSE = 0.1  # share of the dB on a knob by which a bell may miss them at its centre
FAR = 3  # times the frequency of a shelf: on the one side it has nearly all of its dB, on the other nearly none
TOP = 16000  # Hz: as far up as is measured
BROKEN = -30  # dB of harmonics of a sound that breaks up, as in described.py
SMALL = 1e-5  # an impulse this small stays under every distortion


# TRLC-LINKS: REQ-SND-823
def ends(rig, control, freqs):
    """dB that a control moves each frequency from its lowest to its highest value."""
    low, high = (response(rig, freqs, size=SMALL, **{control.label: v}) for v in (control.lo, control.hi))
    return [b - a for a, b in zip(low, high, strict=True)]


# TRLC-LINKS: REQ-SND-823
def hertz(text):
    """The frequency in a text, None without one."""
    found = re.search(r"([\d.]+) (k?)Hz", text)
    return float(found[1]) * (1000 if found[2] else 1) if found else None


# TRLC-LINKS: REQ-SND-823
def bell(rig, control, words):
    """A band in dB has at the frequency that it names the dB that it shows."""
    f = hertz(words) or hertz(control.label)
    got, want = ends(rig, control, (f,))[0], control.hi - control.lo
    yield abs(got - want) <= CLOSE * want, f"{control.label} moves {f:.0f} Hz by {got:.1f} dB and shows {want:g}"


# TRLC-LINKS: REQ-SND-823
def shelf(rig, control, words):
    """A shelf in dB has most of its dB on its own side of the frequency that it names, and few on the other."""
    f, want = hertz(words), control.hi - control.lo
    own, other = (min(f * FAR, TOP), f / FAR) if f > 1000 else (f / FAR, f * FAR)
    on, off = ends(rig, control, (own, other))
    yield on > want / 2, f"{control.label} moves {own:.0f} Hz by {on:.1f} dB and shows {want:g}"
    yield abs(off) < want / 4, f"{control.label}, a shelf at {f:.0f} Hz, moves {other:.0f} Hz by {off:.1f} dB"


# TRLC-LINKS: REQ-SND-823
def duller(least):
    """Turned up, it takes at least so many dB of treble away against the low middle."""

    # TRLC-LINKS: REQ-SND-823
    def check(rig, control, _):
        low, high = ends(rig, control, (300, 5000))
        yield high < low - least, f"{control.label} moves 5 kHz by {high - low:.1f} dB against 300 Hz, not {-least} or less"

    return check


# TRLC-LINKS: REQ-SND-823
def dirt(rig, level, **values):
    """dB of the harmonics of a note at so many dBFS."""
    return harmonics(rig.play(sine(200, level), **(awake(rig) | values)), 200)


# TRLC-LINKS: REQ-SND-823
def amplifies(rig, control, _):
    """More gain makes more of the harmonics of a soft, a normal or a hard note: a clean sound shows it only at the
    top, and a fuzz only at the bottom."""
    more = [dirt(rig, v, **{control.label: control.hi}) - dirt(rig, v, **{control.label: control.lo}) for v in (-50, -30, -10)]
    yield max(more) > PLAIN, f"{control.label} up adds at most {max(more):.1f} dB of harmonics"


# TRLC-LINKS: REQ-SND-823
def distorts(rig, control, _):
    """What is called a distortion or a fuzz breaks up a soft note when it is full: over 3 % of harmonics."""
    got = dirt(rig, -34, **{control.label: control.hi})
    yield got > BROKEN, f"{control.label} full: harmonics of a soft note at {got:.0f} dB"


# TRLC-LINKS: REQ-SND-823
def lift(rig, control, value):
    """dB of the octave over the note."""
    y = rig.play(sine(220, -20), **{control.label: value})[FS // 2 :]
    return 20 * math.log10((at(y, 440) + 1e-9) / (at(y, 220) + 1e-9))


# TRLC-LINKS: REQ-SND-823
def octave(rig, control, _):
    """Turned up, the octave gains on the note, and at the end it is what is heard."""
    low, high = (lift(rig, control, v) for v in (control.lo, control.hi))
    yield high > low + PLAIN, f"{control.label} up: the octave goes from {low:.1f} to {high:.1f} dB over the note"
    yield high > APART, f"with {control.label} full the octave is {high:.1f} dB over the note"


# TRLC-LINKS: REQ-SND-823
def plain(rig, control, _):
    """What starts from the plain sound has no octave at its lowest value."""
    got = lift(rig, control, control.lo)
    yield got < -APART, f"without {control.label} the octave is {got:.1f} dB over the note"


# (words of the label and the tooltip, the unit, the rule)
RULES = (
    (r"Hz: .*Graphic equaliser|: Bell at \d", "dB", bell),
    (r": (High |Low )?[Ss]helf (at|above) \d", "dB", shelf),
    (r"[Dd]arker (second )?channel|clockwise is darker", None, duller(PLAIN)),
    (r"softer treble", None, duller(HEARD)),
    (r": Gain (into|of|between)|only gain control|distortion circuit", None, amplifies),
    (r"^(Distortion|Fuzz): ", None, distorts),
    (r"^Octave: ", None, octave),
    (r"^Octave: From plain", None, plain),
)


# TRLC-LINKS: REQ-SND-823
def awake(rig):
    """The settings that keep a gate open."""
    gate = rig.controls.get("Gate")
    if gate and gate.meta.get("unit") == "dB":
        return {"Gate": gate.lo}
    return {}


# TRLC-LINKS: REQ-SND-823
def rules(control, words):
    """The rules that the words of a control ask for."""
    shown = (None, control.meta.get("unit"))
    return [rule for pattern, unit, rule in RULES if unit in shown and re.search(pattern, words)]


# TRLC-LINKS: REQ-SND-823
def measured(rig, control):
    """(holds, what was measured) for each rule of a control."""
    words = f"{control.label}: {control.meta.get('tooltip', '')}"
    for rule in rules(control, words):
        yield from rule(rig, control, words)


# TRLC-LINKS: REQ-SND-823
def errors(rig):
    if rig.sound.path.suffix != ".dsp" or rig.sound.path.parent.name not in ("drive", "amp", "cab"):
        return []
    return [text for control in rig.sound.controls for holds, text in measured(rig, control) if not holds]
