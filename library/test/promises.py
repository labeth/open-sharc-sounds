# SPDX-License-Identifier: GPL-3.0-or-later
# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
"""What every control promises: the direction, and the number where it shows one.

A control is held by a promise below, by a rule for its label (controls.py), by its menu (menus.py), or by a
test that another table here names. A control that nothing holds is an error, so a new one needs a promise.

A promise is a function of (rig, label) that yields (holds, what was measured)."""

import math

import controls
from rig import (
    FS,
    at,
    bands_of,
    bloom,
    envelope,
    harmonic,
    harmonics,
    plucks,
    power,
    response,
    rms,
    sine,
)


# TRLC-LINKS: REQ-SND-823
def ends(rig, label, measure):
    """What `measure(**{label: value})` gives at the lowest and at the highest value of a control."""
    control = rig.controls[label]
    return measure(**{label: control.lo}), measure(**{label: control.hi})


# TRLC-LINKS: REQ-SND-823
def rises(measure, least, what):
    """Turning the control up raises the measured value by at least so much; a negative one lowers it."""

    # TRLC-LINKS: REQ-SND-823
    def promise(rig, label):
        low, high = ends(rig, label, lambda **values: measure(rig, **values))
        change = high - low
        holds = change > least if least > 0 else change < least
        yield holds, f"{label} up: {what} from {low:.1f} to {high:.1f}, expected a change over {least:g}"

    return promise


# TRLC-LINKS: REQ-SND-823
def balance(bands, least, **base):
    """One band (low, high) in Hz against another, for a small signal."""

    # TRLC-LINKS: REQ-SND-823
    def measure(rig, **values):
        up, against = bands_of(rig, bands, **base, **values)
        return up - against

    return rises(measure, least, f"{bands[0]} Hz against {bands[1]} Hz, dB")


# TRLC-LINKS: REQ-SND-823
def dirt(least, tone=(200, -30), **base):
    """The harmonics of a tone (Hz, dBFS)."""

    # TRLC-LINKS: REQ-SND-823
    def measure(rig, **values):
        return harmonics(rig.play(sine(*tone), **base, **values), tone[0])

    return rises(measure, least, f"harmonics of {tone[0]} Hz at {tone[1]} dBFS, dB")


# TRLC-LINKS: REQ-SND-823
def reach(least, tone, **base):
    """How far the output rises while a tone (Hz, dBFS, dBFS) goes from the first level to the second."""
    f, *levels = tone

    # TRLC-LINKS: REQ-SND-823
    def measure(rig, **values):
        soft, loud = (rms(rig.play(sine(f, level), **base, **values)) for level in levels)
        return loud - soft

    return rises(measure, least, f"output of {f} Hz from {levels[0]} to {levels[1]} dBFS, dB")


# TRLC-LINKS: REQ-SND-823
def exact(*freqs, **base):
    """A control in dB moves these frequencies by what it shows, within a tenth."""

    # TRLC-LINKS: REQ-SND-823
    def promise(rig, label):
        control = rig.controls[label]
        shown = control.hi - control.lo
        rows = ends(rig, label, lambda **values: response(rig, freqs, size=1e-5, **base, **values))
        for f, low, high in zip(freqs, *rows, strict=True):
            yield abs(high - low - shown) < 0.1 * shown, f"{label} moves {f} Hz by {high - low:.1f} of {shown:g} dB"

    return promise


# TRLC-LINKS: REQ-SND-823
def both(*parts):
    """A control with more than one promise."""

    # TRLC-LINKS: REQ-SND-823
    def promise(rig, label):
        for part in parts:
            yield from part(rig, label)

    return promise


# ---- amplifiers ----
# TRLC-LINKS: REQ-SND-823
def master(rig, label):
    """More level into the power stage: it gives in to a hard note, at the loudness the output had."""
    gain = rig.sound.controls[0].label
    low, high = ends(rig, label, lambda **v: harmonics(rig.play(sine(200, -20), **{gain: 2}, **v), 200))
    yield high > low + 5, f"{label} up: harmonics from {low:.0f} to {high:.0f} dB"


# TRLC-LINKS: REQ-SND-823
def sag(rig, label):
    """The supply falls under a loud note: its first 6 ms stand out over the rest."""
    loud = {"Master": 10} if "Master" in rig.controls else {}
    low, high = ends(rig, label, lambda **v: bloom(rig, **loud, **v))
    yield high > low + 0.7, f"{label} up: the pick stands out by {low:.1f} and {high:.1f} dB"


# TRLC-LINKS: REQ-SND-823
def bypass(rig, label):
    """A capacitor around the gain control passes treble at low gain, nothing at full gain."""
    bands = (3000, 8000), (200, 500)
    lift = []
    for gain in (1, 10):
        low, high = ends(rig, label, lambda g=gain, **v: bands_of(rig, bands, Gain=g, size=1e-5, **v))
        lift.append((high[0] - high[1]) - (low[0] - low[1]))
    yield lift[0] > 3 > 1 > abs(lift[1]), f"{label} lifts the treble by {lift[0]:.1f} dB at Gain 1, {lift[1]:.1f} at 10"


# TRLC-LINKS: REQ-SND-823
def scooped(rig, label):
    low, high = ends(rig, label, lambda **v: response(rig, (60, 500, 4000), **v))
    a, b, c = (y - x for x, y in zip(low, high, strict=True))
    yield b < min(a, c) - 6 and a > 0.5, f"{label} moves 60, 500 and 4000 Hz by {a:.1f}, {b:.1f} and {c:.1f} dB"


# TRLC-LINKS: REQ-SND-823
def loosened(rig, label):
    """Negative feedback: with less of it the power stage is louder and dirtier."""
    low, high = ends(rig, label, lambda **v: rig.play(sine(200, -30), **v))
    yield rms(high) < rms(low) - 1, f"{label} up: {rms(low):.1f} to {rms(high):.1f} dBFS"
    yield harmonics(high, 200) < harmonics(low, 200) - 3, f"{label} up cleans the tone"


# TRLC-LINKS: REQ-SND-823
def picked(rig, **values):
    """dB of the pick around 2.8 kHz against the tone that follows it at the same place."""
    x = [0.0] * 4800 + sine(2800, -20)
    y = envelope(rig.play(x, **values))
    quiet = envelope(rig.play([v / 100 for v in x], **values))
    return y[-100] - quiet[-100] - 40


# ---- drives ----
# TRLC-LINKS: REQ-SND-823
def dying(rig, **values):
    """dB that the output falls while a note fades by 20 dB."""
    return rms(rig.play(sine(200, -45), **values)) - rms(rig.play(sine(200, -65), **values))


# TRLC-LINKS: REQ-SND-823
def octave(rig, **values):
    """dB of the octave of a plucked note over the note."""
    y = rig.play(plucks((220,), 0.5, -12), **values)[FS // 10 : FS * 7 // 20]
    return 20 * math.log10(at(y, 440) / at(y, 220))


# TRLC-LINKS: REQ-SND-823
def second(rig, **values):
    """dB of the second harmonic of a soft note."""
    return harmonic(rig.play(sine(200, -40), **values), 200, 2)


# TRLC-LINKS: REQ-SND-823
def choked(rig, label):
    """The collector voltage: low leaves the wave no room on one side, high stops a fading note."""
    even = [second(rig, **{label: v}) for v in (0, 5)]
    yield even[0] > even[1] + 3, f"{label} 0 and 5: second harmonic {even[0]:.0f} and {even[1]:.0f} dB"
    fall = [dying(rig, **{label: v}) for v in (0, 5, 10)]
    text = ", ".join(f"{v:.0f}" for v in fall)
    yield fall[2] > max(fall[:2]) + 10, f"{label} 0, 5, 10: a fading note falls by {text} dB"


# TRLC-LINKS: REQ-SND-823
def first(rig, _):
    """Tone A is inside the first stage, where the clean signal passes beside it; Tone B is behind everything."""
    cold = {"Drive A": 0, "Drive B": 0}
    moved = []
    for label in ("Tone A", "Tone B"):
        low, high = ends(rig, label, lambda **v: response(rig, (8000,), size=1e-5, **cold, **v))
        moved.append(high[0] - low[0])
    yield moved[1] > moved[0] + 3, f"8 kHz: Tone A moves it by {moved[0]:.1f}, Tone B by {moved[1]:.1f} dB"


# TRLC-LINKS: REQ-SND-823
def joined(rig, _):
    """The driven band adds to the clean one where they meet, and does not take from it."""
    for f in (150, 400):
        clean, both_of = (response(rig, (f,), size=1e-5, Drive=0, Blend=v, Crossover=f)[0] for v in (0, 2))
        yield both_of > clean + 0.5, f"Crossover {f} Hz: a little Blend changes the level there by {both_of - clean:+.1f} dB"


# TRLC-LINKS: REQ-SND-823
def third(f, level, **base):
    """dB of the third harmonic: the mark of a core that saturates."""
    return lambda rig, **values: harmonic(rig.play(sine(f, level), **base, **values), f, 3)


# TRLC-LINKS: REQ-SND-823
def spluttering(rig, **values):
    """dB that a soft note is short of its level just after a hard one."""
    soft, hard = sine(110, -40), sine(110, -6)[: FS // 5]
    y = rig.play(soft[: FS // 2] + hard + soft, **values)[FS * 7 // 10 :]
    cell = FS // 55
    return power(y[-10 * cell :]) - power(y[cell : 3 * cell])


# TRLC-LINKS: REQ-SND-823
def tuned(rig, label):
    """The middle control works at the frequency that is shown."""
    for f in (300, 1000, 3000):
        around = (f / 2, f, f * 2)
        up, down = (response(rig, around, Mid=v, size=1e-5, **{label: f}) for v in (15, -15))
        a, b, c = (x - y for x, y in zip(up, down, strict=True))
        text = f"{label} {f} Hz: Mid moves it by {b:.0f}, its sides by {a:.0f} and {c:.0f} dB"
        yield abs(b - 30) < 3 and b > max(a, c) + 6, text


# ---- cabinets ----
# TRLC-LINKS: REQ-SND-823
def pushed(rig, label):
    """The cone gives in at its excursion limit: loud bass is held back and gets harmonics."""
    f = 400 if rig.sound.path.stem == "radio" else 100  # the lowest that a small loudspeaker plays
    yield from reach(-1.5, (f, -40, -6))(rig, label)
    yield from dirt(6, (f, -12))(rig, label)


# ---- dynamics and equalisers ----
# TRLC-LINKS: REQ-SND-823
def narrowed(rig, label):
    """A narrow band leaves a tone beside it alone."""
    beside = {"Frequency": 3500, "Amount": 10, "Sensitivity": 10}
    low, high = ends(rig, label, lambda **v: rms(rig.play(sine(2000, -15), **beside, **v)))
    yield high > low + 4, f"{label} up: a tone at 2 kHz beside 3.5 kHz goes from {low:.1f} to {high:.1f} dBFS"


# TRLC-LINKS: REQ-SND-823
def alone(rig, label):
    off, on = ends(rig, label, lambda **v: response(rig, (100, 3500), size=1e-5, Amount=0, Frequency=3500, **v))
    yield max(map(abs, off)) < 0.5, f"without {label} the sound passes"
    yield on[0] < -20 and abs(on[1]) < 1, f"{label}: 100 Hz at {on[0]:.0f} dB, the band at {on[1]:.1f}"


# TRLC-LINKS: REQ-SND-823
def recovering(rig, label):
    """Both bands come back later with a longer release."""
    values = {"Low Freq": 200, "High Freq": 3000}
    values |= dict.fromkeys(("Low Gain", "High Gain"), -15) | dict.fromkeys(("Low Thresh", "High Thresh"), -40)
    for f in (200, 3000):
        x = sine(f, -10)[: FS // 2] + sine(f, -50) * 5
        low, high = ends(rig, label, lambda x=x, **v: envelope(rig.play(x, **values, **v))[520:])
        late = [next(i for i, v in enumerate(y) if v > y[-1] - 3) for y in (low, high)]
        yield late[1] > 5 * max(4, late[0]), f"{label} up: {f} Hz is back after {late[0]} and {late[1]} ms"


# TRLC-LINKS: REQ-SND-823
def swollen(rig, label):
    """The output level of a sound that an impulse does not open."""
    low, high = ends(rig, label, lambda **v: rms(rig.play(sine(300, -40), Rise=20, **v)))
    shown = rig.controls[label].hi - rig.controls[label].lo
    yield abs(high - low - shown) < 0.3, f"{label} moves a held tone by {high - low:.1f} of {shown:g} dB"


MIDDLE, TREBLE = (300, 800), (3150, 8000)
# By label, or by (sound, label) where the label means something of its own.
PROMISES = {
    "Cone Push": pushed,
    "Open Back": balance(((60, 110), (500, 2000)), -2),
    "Master": master,
    "Sag": sag,
    "Normal Ch": balance(((100, 400), TREBLE), 1.5, size=1e-5),
    ("acoustic", "De-Quack"): rises(picked, -3, "a loud tone at 2.8 kHz against a soft one, dB"),
    ("attack", "Starve"): rises(dying, 15, "fall of a fading note, dB"),
    ("barking", "Bright Cap"): bypass,
    ("bassdi", "Drive"): dirt(10),
    ("bassdi", "Blend"): dirt(40),
    ("bassdi", "Bass"): exact(25),
    ("bassdi", "Treble"): exact(14000),
    ("bassdrive", "Crossover"): both(dirt(-15, (200, -30), Blend=10), joined),
    ("bassdrive", "Blend"): dirt(40, (400, -30)),
    ("bassdrive", "Low Level"): exact(40, Blend=0),
    ("bassfuzz", "Clean"): dirt(-6, (60, -10)),
    ("bassgrowl", "Boost"): dirt(10),
    ("basslarge", "Deep Scoop"): scooped,
    ("bassmodern", "Low Mid"): exact(300),
    ("bassmodern", "High Mid"): exact(1200),
    ("bassmodern", "Compress"): reach(-6, (200, -50, -15)),
    ("buzz", "High"): balance(((950, 1400), (250, 500)), 15, size=1e-5),
    ("cheap", "Transformer"): rises(third(82, -12, Volume=0), 6, "third harmonic of 82 Hz, dB"),
    ("cleanboost", "Bass"): exact(25),
    ("cleanboost", "Treble"): exact(14000),
    ("cleanboost", "Boost"): exact(100, 1000, 6000),
    ("dual", "Tone A"): both(balance((TREBLE, (200, 800)), 4, size=1e-5), first),
    ("dual", "Drive B"): dirt(10),
    ("dual", "Tone B"): balance((TREBLE, (200, 800)), 4, size=1e-5),
    ("gated", "Gate"): rises(dying, 15, "fall of a fading note, dB"),
    ("gated", "Squash"): reach(-6, (200, -50, -20), Gate=0),
    ("hollow", "Fuzz"): reach(-6, (200, -60, -20)),
    ("hollow", "Octave"): rises(octave, 10, "octave over the note, dB"),
    ("inverter", "Supply"): dirt(-6, (200, -30), Drive=5),
    ("ironpre", "Iron"): rises(third(41, -12, Drive=0), 6, "third harmonic of 41 Hz, dB"),
    ("ironpre", "Air"): exact(20000),
    ("octave", "Octave"): rises(octave, 10, "octave over the note, dB"),
    ("sweepmetal", "Low"): exact(25),
    ("sweepmetal", "Mid"): exact(700),
    ("sweepmetal", "High"): exact(19000),
    ("sweepmetal", "Mid Freq"): tuned,
    ("percussive", "Grind"): balance(((1100, 2300), (200, 400)), 4, size=1e-5, Gate=-80),
    ("rawsmall", "Feedback"): loosened,
    ("roundfuzz", "Bias"): choked,
    ("roundfuzz", "Input Trim"): both(dirt(10, (200, -30)), balance((TREBLE, (300, 800)), 3, size=1e-5)),
    ("smoothlead", "OD Level"): dirt(4, (200, -40), Gain=2),
    ("transistor", "Distortion"): dirt(20),
    ("transistor", "Master"): dirt(12, (200, -4), Gain=2, Bass=10, Middle=10, Treble=10),
    ("treblebooster", "Range"): balance(((80, 200), (2000, 5000)), 15),
    ("treblebooster", "Heat"): rises(second, 6, "second harmonic, dB"),
    ("valvedrive", "Bias"): rises(spluttering, 3, "loss of a soft note after a hard one, dB"),
    ("deharsh", "Width"): narrowed,
    ("deharsh", "Listen"): alone,
    ("dynamic", "Release"): recovering,
    ("fet", "Input"): reach(-6, (1000, -40, -10)),
    ("opto", "Gain"): exact(100, 1000, 6000),
    ("valvecomp", "Input"): reach(-6, (1000, -40, -10)),
    ("swell", "Level"): swollen,
    ("console", "Drive"): dirt(20, (100, -10)),
    ("passive", "Drive"): dirt(20, (100, -10)),
}
# Controls whose numbers units_dynamics.py and units_eq.py measure.
UNITS = {
    "bass2band": ("Crossover", "Low Amount", "High Amount", "Balance", "Release"),
    "deharsh": ("Frequency", "Amount", "Sensitivity", "Release"),
    "fet": ("Attack", "Release"),
    "gate": ("Threshold", "Release", "Range", "Attack", "Hold", "Hysteresis", "Key Low Cut"),
    "limiter": ("Drive", "Ceiling", "Release"),
    "noisefade": ("Threshold", "Reduction", "Filter", "Release"),
    "opto": ("Reduction", "Emphasis", "Warmth"),
    "squash": ("Sustain", "Attack", "Tone"),
    "softknee": ("Threshold", "Ratio", "Attack", "Release", "Make-Up", "Knee", "SC Low Cut"),
    "swell": ("Rise", "Sensitivity", "Curve"),
    "transient": ("Attack", "Sustain", "Length"),
    "valvecomp": ("Threshold",),
    "console": ("Low", "Middle", "High"),
    "cuts": ("Low Cut", "High Cut", "Resonance"),
    "dynamic": ("Low Freq", "Low Gain", "Low Thresh", "High Freq", "High Gain", "High Thresh"),
    "parametric": (
        "Low Gain", "Low Freq", "Mid 1 Gain", "Mid 1 Freq", "Mid 2 Gain", "Mid 2 Freq", "High Gain", "High Freq",
        "Mid 1 Q", "Mid 2 Q", "Low Cut", "High Cut",
    ),
    "passive": ("Low Boost", "Low Cut", "High Boost", "Bandwidth", "High Cut"),
    "tilt": ("Tilt", "Pivot"),
}  # fmt: skip
# (class, label) or (sound, label) that a test of families.py, playing.py, presets.py or test_library.py is for.
FAMILY = {
    ("amp", "Bias"),
    ("cab", "Distance"),
    ("acoustic", "Notch"),
    ("acoustic", "Notch Freq"),
    ("tight", "Gate"),
    ("percussive", "Gate"),
    ("ircab", "Response"),
    ("ircab", "Length"),
    ("capture", "Model"),
    ("capture", "Input"),
}
GAINLESS = ("bassdi", "hollow", "acoustic")  # families.saturating leaves their first control out


# TRLC-LINKS: REQ-SND-823
def ruled(path, control):
    """A rule of controls.py is for the label, and means this sound too."""
    return bool(controls.rules_of(control)) and (path.stem, control.label) not in controls.OTHER


# TRLC-LINKS: REQ-SND-823
def generic(path, control):
    """A test that every sound goes through looks at controls like this one."""
    label = control.label
    if control.choices or label == "Mix" or controls.shown(control):  # menus.py, presets.mix, controls.bell
        return True
    return label == "Level" and path.stem != "swell"  # controls.level


# TRLC-LINKS: REQ-SND-823
def named(path, control):
    """A test of the family or of the units names the control."""
    cls, stem, label = path.parent.name, path.stem, control.label
    units = UNITS.get(stem, ()) if cls in ("dynamics", "eq") else ()
    return label in units or bool({(cls, label), (stem, label)} & FAMILY)


# TRLC-LINKS: REQ-SND-823
def gain(sound, control):
    """The first control of a drive or an amplifier: families.saturating, for all but three."""
    path = sound.path
    return control is sound.controls[0] and path.parent.name in ("drive", "amp") and path.stem not in GAINLESS


# TRLC-LINKS: REQ-SND-823
def promise_of(path, label):
    """The promise of a control, by its sound or by its label alone."""
    return PROMISES.get((path.stem, label)) or PROMISES.get(label)


# TRLC-LINKS: REQ-SND-823
def kept(rig, control):
    """What is wrong with one control."""
    path, label = rig.sound.path, control.label
    promise = promise_of(path, label)
    if promise:
        return [text for holds, text in promise(rig, label) if not holds]
    held = [test(path, control) for test in (ruled, generic, named)] + [gain(rig.sound, control)]
    return [] if any(held) else [f"no test holds {label} to what it says"]


# TRLC-LINKS: REQ-SND-823
def errors(rig):
    return [text for control in rig.sound.controls for text in kept(rig, control)]
