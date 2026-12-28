#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
"""What each family of guitar sounds must do, measured on every sound of the family.

  python3 library/test/families.py [FILE.dsp ...]     default: all five families

Drives and amplifiers distort more with their first control up, at the same loudness, and clean up
with a softer touch;
cabinets remove the top octave; compressors flatten levels, the limiter holds its ceiling, gates
close on hiss; equalisers reach the gain their controls show. Every sound must also be as recorded
(character.py), be what it claims to be (identity.py, described.py), have controls (controls.py, promises.py,
tooltips.py, units_*.py),
presets and channels (presets.py) that do what they say."""
import concurrent.futures as cf
import math
import sys
import tempfile
from pathlib import Path

import character
import controls
import described
import identity
import level_fit
import networks
import playing
import presets
import promises
import sounds
import tooltips
import units_dynamics
import units_eq
from rig import FS, Rig, at, harmonics, noise, response, rms, sine

COMPRESSORS = ["softknee", "opto", "fet", "squash", "valvecomp", "bass2band"]
GATES = ("gate", "noisefade")
CLEAN = ("acoustic", "bassdi")  # by design
RECTIFYING = ("octave", "gated", "bassfuzz")  # more harmonics as a note fades
OPEN_TOP = ("fullrange",)  # a monitor with a tweeter
FAMILIES = ("drive", "amp", "cab", "dynamics", "eq")


# TRLC-LINKS: REQ-SND-810
def saturating(rig):
    """(quality holds, what it is) for a drive or an amplifier."""
    first = next(iter(rig.controls.values()))
    x = sine(200, -30)
    low, high = (harmonics(rig.play(x, **{first.label: v}), 200) for v in (first.lo, first.hi))
    yield high > low + 3, f"{first.label} up adds harmonics ({low:.0f} to {high:.0f} dB)"
    soft, loud = (harmonics(rig.play(sine(200, v)), 200) for v in (-45, -10))
    if rig.sound.path.stem not in RECTIFYING:
        yield soft < loud, f"a soft touch is cleaner ({soft:.0f} against {loud:.0f} dB)"


# TRLC-LINKS: REQ-SND-810
def clean(rig):
    """The two sounds that are clean by design."""
    got = harmonics(rig.play(sine(200, -30)), 200)
    yield got < -30, f"harmonics of a soft note are at {got:.0f} dB"


# TRLC-LINKS: REQ-SND-810
def starved(rig):
    """A starved stage stops a fading note: the output falls faster than the input."""
    fall = rms(rig.play(sine(200, -60))) - rms(rig.play(sine(200, -70)))
    yield fall > 20, f"the last 10 dB of a note at the input are {fall:.0f} dB at the output"


# TRLC-LINKS: REQ-SND-810
def grounded(rig):
    """A bass fuzz keeps the fundamental of a low note as the strongest component."""
    y = rig.play(sine(60, -10))[FS // 2:]
    over = 20 * math.log10(at(y, 60) / max(at(y, 60 * k) for k in range(2, 9)))
    yield over > 6, f"a low note stays {over:.0f} dB over its harmonics"


# TRLC-LINKS: REQ-SND-806
def even(path):
    """(quality holds, what it is): the loudness of a chord over the range of the gain."""
    text = path.read_text()
    curve = level_fit.CURVE.search(text)
    if curve:
        got = level_fit.levels(path, level_fit.place(text, curve[1]))
        yield max(got) - min(got) < 3, f"{curve[1]} moves the level by {max(got) - min(got):.1f} dB"


# TRLC-LINKS: REQ-SND-811
def tilt(g):
    """Bass against middle of a two-point response."""
    return g[0] - g[1]


# TRLC-LINKS: REQ-SND-811
def cabinet(rig):
    g = response(rig, [100, 200, 400, 800, 1500, 2500, 10000, 14000])
    top = max(g[:6]) - max(g[6:])
    if rig.sound.path.stem not in OPEN_TOP:
        yield top > 15, f"the top octave is {top:.0f} dB down"
    # The measurement microphone hears the same room without the proximity effect.
    ribbon, plain, ribbon_far, plain_far = (
        response(rig, [80, 1000], Mic=m, Distance=d) for d in (2, 60) for m in (1, 5))
    lift = (tilt(ribbon) - tilt(plain)) - (tilt(ribbon_far) - tilt(plain_far))
    yield lift > 3, f"a ribbon microphone gains {lift:.0f} dB of bass up close"


# TRLC-LINKS: REQ-SND-819
def compressor(rig):
    quiet, loud = (rms(rig.play(sine(500, v))) for v in (-30, -10))
    yield loud - quiet < 14, f"20 dB in, {loud - quiet:.1f} dB out"


# TRLC-LINKS: REQ-SND-819
def limiter(rig):
    bursts = [v * (i % 4800 < 2400) for i, v in enumerate(noise(0))]
    peak = 20 * math.log10(max(map(abs, rig.play(bursts, Drive=12, Ceiling=-6))))
    yield peak < -5.95, f"noise bursts peak at {peak:.2f} dBFS under a ceiling of -6"


# TRLC-LINKS: REQ-SND-818
def gate(rig):
    hiss, note = noise(-75), sine(300, -12)
    cut, change = (rms(x) - rms(rig.play(x)) for x in (hiss, note))
    yield cut > 12, f"hiss at -75 dBFS falls by {cut:.0f} dB"
    yield abs(change) < 1, f"a note at -12 dBFS changes by {change:.1f} dB"


# TRLC-LINKS: REQ-SND-820
def dynamic(rig):
    """Each band acts on a loud tone at its centre and leaves a quiet one alone."""
    for band, f in (("Low", 160), ("High", 3000)):
        gain = f"{band} Gain"
        for level, want in ((-60, 0), (-6, 12)):
            on, off = (rms(rig.play(sine(f, level), **{gain: v})) for v in (12, 0))
            yield abs(on - off - want) < 2, f"{gain} 12 dB at {level} dBFS: {on - off:.1f} dB"


# TRLC-LINKS: REQ-SND-820
def equaliser(rig):
    freqs = [25 * 2 ** (k / 3) for k in range(29)]
    gains = [c for c in rig.controls.values()
             if c.meta.get("unit") == "dB" and c.lo < 0 < c.hi and c.label != "Level"]
    zero = {c.label: 0 for c in gains}
    flat = response(rig, freqs, **zero)
    for c in gains:
        up = response(rig, freqs, **{**zero, c.label: c.hi})
        lift = max(a - b for a, b in zip(up, flat, strict=True))
        yield abs(lift - c.hi) < 0.25 * c.hi, f"{c.label} at {c.hi:g} dB lifts {lift:.1f} dB"


# TRLC-LINKS: REQ-SND-818
def closing(rig):
    """The gate inside a high-gain sound closes on hiss under its threshold and lets notes pass."""
    hiss, note = noise(-60), sine(300, -20)
    high, low = rig.controls["Gate"].hi, rig.controls["Gate"].lo
    cut, change = (rms(rig.play(x, Gate=low)) - rms(rig.play(x, Gate=high)) for x in (hiss, note))
    yield cut > 40, f"the gate lowers hiss by {cut:.0f} dB"
    yield abs(change) < 0.5, f"the gate changes a note by {change:.1f} dB"


# TRLC-LINKS: REQ-SND-824
def slewing(rig):
    """The amplifier in the first stage has less bandwidth the more it amplifies."""
    dull, open_ = (response(rig, [300, 8000], size=1e-4, Distortion=v) for v in (8, 0))
    fall = (open_[1] - open_[0]) - (dull[1] - dull[0])
    yield 7 < fall < 12, f"8 kHz falls by {fall:.0f} dB as the gain rises"


# TRLC-LINKS: REQ-SND-824
def reserve(rig, voicing):
    """dB of a tone far under the clipping stages against one far over them."""
    soft, loud = (at(rig.play(sine(500, x), Sustain=0, Voicing=voicing)[FS // 2:], 500)
                  for x in (-65, 0))
    return 20 * math.log10(soft / loud)


# TRLC-LINKS: REQ-SND-824
def voicings(rig):
    """The component sets of the four-stage fuzz have the gains of their two clipping stages."""
    for v, gain in (("Full", 5.2), ("Heavy", -3.9), ("Op-Amp", 8.2), ("Mid Fill", 0)):
        got = reserve(rig, v) - reserve(rig, "Round")
        yield abs(got - gain) < 1, f"Voicing {v} has {got:.1f} dB more gain than Round, expected {gain}"


# TRLC-LINKS: REQ-SND-824
def rails(rig):
    """A transistor power stage stays clean up to its supply and clips hard there."""
    loud = {"Gain": 2, "Bass": 10, "Middle": 10, "Treble": 10}
    low, high = (harmonics(rig.play(sine(200, -4), Master=v, **loud), 200) for v in (1, 10))
    yield low < -30 and high > low + 12, f"Master 1 and 10: harmonics at {low:.0f} and {high:.0f} dB"


# TRLC-LINKS: REQ-SND-826
def notched(rig):
    """The feedback notch is at the frequency it shows."""
    for f in (100, 400):
        on, off = (response(rig, [f / 2, f, 2 * f], Notch=v, **{"Notch Freq": f}) for v in (10, 0))
        low, at_f, high = (a - b for a, b in zip(on, off, strict=True))
        yield at_f < -21 and min(low, high) > -3, f"Notch at {f} Hz: {at_f:.0f} dB"


# What a sound outside the general distortion checks must do instead.
EXTRA = {
    "acoustic": [notched],
    "bassfuzz": [grounded],
    "gated": [starved],
    "octave": [playing.octave],
    "percussive": [closing, playing.gated],
    "slew": [slewing],
    "sustain": [voicings],
    "tight": [closing, playing.gated],
    "transistor": [rails],
    "valvedrive": [playing.blocked],
}


# Equalisers without a boost in dB: units_eq.py compares what they do with the calculated response.
CALCULATED = ("cuts", "passive", "tilt")


# TRLC-LINKS: REQ-SND-800
def family(path):
    """The check of a sound, None if its family has none for it."""
    by_name = dict.fromkeys(COMPRESSORS, compressor) | dict.fromkeys(GATES, gate)
    by_name |= dict.fromkeys(CLEAN, clean)
    # A rectifier has the same harmonics at every gain, so "hollow" is not measured as the other drives are.
    by_name |= {"limiter": limiter, "dynamic": dynamic, "hollow": playing.octave}
    by_class = {"drive": saturating, "amp": saturating, "cab": cabinet, "eq": equaliser}
    if path.suffix != ".dsp" or path.stem in CALCULATED:
        return None  # the item of a C module decides: test_library.py
    return by_name.get(path.stem) or by_class.get(path.parent.name)


# TRLC-LINKS: REQ-SND-822
def itself(rig):
    """Whether the sound is still what it is meant to be, and its controls and presets are right."""
    sound = rig.sound
    table = character.opened(sound, character.rows(sound))
    rows = character.measure(sound, table)
    voices = [character.Voice(r) for r in rows]
    units = units_eq if sound.path.parent.name == "eq" else units_dynamics
    tests = {"as recorded": character.compare(sound, rows),
             "its identity": identity.errors(sound, voices),
             "its controls": controls.errors(sound, table),
             "its promises": promises.errors(rig),
             "its description": described.errors(rig),
             "its tooltips": tooltips.errors(rig),
             "its units": units.errors(rig),
             "its presets are as loud": presets.loudness(sound.path, voices),
             "its tone network": networks.errors(rig),
             "its presets are apart": presets.distinct(rig, table, voices),
             "its presets are what they are called": presets.named(sound.path, voices),
             "its Mix": presets.mix(rig),
             "its channels": presets.channels(rig),
             "as it is played": playing.errors(rig)}
    for what, errors in tests.items():
        found = list(errors)
        yield not found, "; ".join([what, *found])


# TRLC-LINKS: REQ-SND-823
def outcome(test, rig):
    """The rows of a test. One that compared nothing, or met a missing control or a figure that is none, fails."""
    name = getattr(test, "__qualname__", "test").split(".")[0]
    try:
        return list(test(rig)) or [(False, f"{name}: compared nothing")]
    except (ArithmeticError, LookupError, ValueError) as e:
        return [(False, f"{name}: {type(e).__name__}: {e}")]


# TRLC-LINKS: REQ-SND-800
def examine(path):
    """[(ok, text)] of one sound."""
    if path.parent.name not in FAMILIES:
        return []
    tests = [t for t in (family(path), *EXTRA.get(path.stem, ()), itself) if t]
    with tempfile.TemporaryDirectory(prefix="snd-") as work:
        rig = Rig(path, Path(work))
        rows = [row for t in tests for row in outcome(t, rig)]
    if path.suffix == ".dsp":
        rows += even(path)
    return [(ok, f"{rig.name}: {text}") for ok, text in rows]


# TRLC-LINKS: REQ-SND-800
def main(argv):
    paths = [Path(p).resolve() for p in argv]
    paths = paths or [p for f in FAMILIES for p in sorted((sounds.LIB / f).glob("*.dsp"))]
    with cf.ThreadPoolExecutor(2) as pool:
        rows = [row for part in pool.map(examine, paths) for row in part]
    for ok, text in rows:
        print("ok  " if ok else "FAIL", text)
    bad = sum(not ok for ok, _ in rows)
    print(f"{len(rows)} qualities, {bad} failing")
    return int(bad > 0 or not rows)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
