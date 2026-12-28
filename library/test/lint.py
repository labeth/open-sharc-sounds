# SPDX-License-Identifier: GPL-3.0-or-later
# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
"""The conventions of docs/sound-modules.md §4: metadata, controls, tempo, channels, presets.

``check(sound)`` returns (errors, notes); ``presets(sound)`` returns (settings, errors)."""
import json
import math
import re

from sounds import INSTRUMENTS

CLASSES = ["drive", "amp", "cab", "dynamics", "eq", "modulation", "delay", "reverb", "pitch",
           "synth", "keys", "drums", "utility", "midi"]
REQUIRED = ["name", "author", "license", "version", "description", "helix_class", "helix_module"]
VOICE = {"freq", "gain", "gate", "bend", "mod", "sustain", "tempo"}
SYNC = ["Off", "1/16T", "1/32.", "1/16", "1/8T", "1/16.", "1/8", "1/4T", "1/8.", "1/4", "1/2T",
        "1/4.", "1/2", "1/1T", "1/2.", "1/1"]


# TRLC-LINKS: REQ-SND-800
def metadata(sound):
    meta = sound.meta
    err = [f"no declare {k}" for k in REQUIRED if not meta.get(k)]
    if sound.cls not in CLASSES:
        err.append(f"helix_class {sound.cls!r} unknown")
    if not re.fullmatch(r"org(\.[a-z0-9_]+){2,}", meta.get("helix_module", "")):
        err.append("helix_module is not org.<...>")
    if not re.fullmatch(r"\d+\.\d+\.\d+", meta.get("version", "")):
        err.append("version is not semver")
    return err


# TRLC-LINKS: REQ-SND-800
def counts(sound):
    err = []
    # The hidden trigger of a drum is an event by its key, not a parameter.
    parameters = [c for c in sound.controls if not ("hidden" in c.meta and "midi" in c.meta)]
    if len(parameters) > 40:
        err.append(f"{len(parameters)} controls (at most 40)")
    if len(sound.meters) > 4:
        err.append(f"{len(sound.meters)} meters (at most 4)")
    labels = [c.label for c in sound.controls] + sound.meters
    repeated = sorted({x for x in labels if labels.count(x) > 1})
    return err + [f"label {x!r} is not unique" for x in repeated]


# TRLC-LINKS: REQ-SND-800
def order(sound):
    """Faust sorts the labels of a group as text: [10] would come before [2]."""
    return [f"{c.label}: order prefix [{k}]: write two digits, [01] to [99]"
            for c in sound.controls for k in c.meta if k.isdigit() and len(k) != 2]


# By unit, the least and the most that the top of a control may show: a time in seconds that goes to 400, or a
# frequency in kHz that goes to 5000, has the wrong unit.
TOPS = {"ms": (3, 20000), "s": (0.5, 60), "Hz": (0.5, 24000), "kHz": (1, 96), "dB": (-60, 60), "%": (1, 200),
        "deg": (10, 360), "cm": (1, 1000), "bpm": (100, 400), "oct": (1, 10)}


# TRLC-LINKS: REQ-SND-800
def unit(c):
    least, most = TOPS.get(c.meta.get("unit"), (-math.inf, math.inf))
    return [] if least <= c.hi <= most else [f"{c.label}: up to {c.hi:g} {c.meta['unit']}, not a range for this unit"]


# TRLC-LINKS: REQ-SND-800
def namesakes(paths):
    """The sounds that share the name of their file with another one: a list without classes shows it twice."""
    names = [p.stem for p in paths]
    return sorted(str(p) for p in paths if names.count(p.stem) > 1)


# TRLC-LINKS: REQ-SND-800
def control(c):
    """Errors of one control: default and menu choices inside the range, and a unit that fits it."""
    err = unit(c)
    if not c.lo <= c.init <= c.hi:
        err.append(f"{c.label}: default outside its range")
    if c.choices == []:
        err.append(f"{c.label}: empty menu")
    outside = [name for name, v in c.choices or [] if not c.lo <= v <= c.hi]
    return err + [f"{c.label}: choice {name!r} outside the range" for name in outside]


# TRLC-LINKS: REQ-SND-800
def hints(c):
    """Notes: what makes a control awkward on the unit."""
    out = []
    if len(c.label) > 12:
        out.append(f"label {c.label!r} is over 12 characters")
    explained = any((c.switch, c.choices, c.trigger, c.label in VOICE, "tooltip" in c.meta))
    return out if explained else [*out, f"{c.label}: no tooltip"]


# TRLC-LINKS: REQ-SND-800
def tempo(sound):
    by = {c.label: c for c in sound.controls if c.label in ("tempo", "Sync")}
    if len(by) == 1:
        return ["tempo and Sync must come together"]
    return synced(by["tempo"], by["Sync"]) if by else []


# TRLC-LINKS: REQ-SND-800
def synced(t, s):
    """Errors in the declarations of the controls tempo and Sync."""
    err = []
    got = (t.kind, t.init, t.lo, t.hi, t.step, t.meta.get("hidden"), t.meta.get("unit"))
    if got != ("nentry", 120.0, 20.0, 300.0, 0.1, "1", "bpm"):
        err.append("tempo is not declared as in section 4")
    if s.choices != [(n, float(i)) for i, n in enumerate(SYNC)] or s.step != 1:
        err.append("Sync menu is not the one of section 4")
    return err


# TRLC-LINKS: REQ-SND-800
def channels(sound):
    if sound.cls not in INSTRUMENTS:
        ok = (sound.inputs, sound.outputs) in ((1, 1), (1, 2), (2, 2))
        return [] if ok else [f"channels {sound.inputs}->{sound.outputs}"]
    err = ["instrument with inputs"] if sound.inputs else []
    if sound.cls != "drums" and not {"freq", "gain", "gate"} <= {c.label for c in sound.controls}:
        err.append("instrument without freq, gain and gate")
    return err


# TRLC-LINKS: REQ-SND-800
def check(sound):
    err = metadata(sound) + counts(sound) + order(sound) + tempo(sound) + channels(sound)
    err += [e for c in sound.controls for e in control(c)]
    return err, [n for c in sound.controls for n in hints(c)]


# TRLC-LINKS: REQ-SND-808
# ENGMODEL-LINKS: IF-SND-MODULE-PRESETS
def sidecar(sound):
    """(the preset list, errors) of name.presets.json."""
    path = sound.path.with_suffix(".presets.json")
    if not path.exists():
        return [], ["no presets file"]
    try:
        j = json.loads(path.read_text())
    except ValueError as e:
        return [], [f"presets: {e}"]
    items, err = j.get("presets", []), []
    if j.get("v") != 1 or j.get("module") != sound.meta.get("helix_module"):
        err.append("presets: wrong v or module")
    if not 3 <= len(items) <= 12:
        err.append(f"presets: {len(items)} (3 to 12)")
    if len({q["name"] for q in items}) != len(items):
        err.append("presets: names not unique")
    return items, err


# TRLC-LINKS: REQ-SND-808
def preset_value(by, label, value):
    """What is wrong with one stored value, or None."""
    c = by.get(label)
    if c is None:
        return f"no control {label!r}"
    if label == "tempo":
        return "tempo is not stored"
    return None if c.lo <= value <= c.hi else f"{label}={value} outside {c.lo:g}..{c.hi:g}"


# TRLC-LINKS: REQ-SND-808
def presets(sound):
    items, err = sidecar(sound)
    by = {c.label: c for c in sound.controls}
    for q in items:
        faults = [preset_value(by, k, v) for k, v in q["params"].items()]
        err += [f"preset {q['name']}: {f}" for f in faults if f]
    return [(q["name"], [float(q["params"].get(c.label, c.init)) for c in sound.controls])
            for q in items], err
