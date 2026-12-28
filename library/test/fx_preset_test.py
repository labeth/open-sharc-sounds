#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
"""Every time, modulation, pitch, filter and utility effect: no control that changes nothing, and no
side that cancels the other. How loud the presets are: fx_loud_test.py.

  python3 library/test/fx_preset_test.py [SOUND ...]"""
import math
import sys

import character
import controls
from fx_move_test import names
from fx_rig import main
from fx_signal import Spectrum, burst, middle, plucked, rms

CHORD = (82.41, 123.47, 164.81, 207.65, 246.94, 329.63)
# Controls that act on what the one second of this measurement does not have (two different sides, a pause,
# a later turn of a control, another key), and the test that turns each and says what must change.
ELSEWHERE = {
    "fx_tone_test.py": {("gain_pan", "Mono"), ("side_delay", "Mono In"), ("stereo_tool", "Width"),
                        ("stereo_tool", "Bass Mono"), ("chord_resonator", "Chord"), ("sweep_knob", "Glide")},
    "fx_time_test.py": {("digital_delay", "Width"), ("digital_delay", "Sens"), ("digital_delay", "Release"),
                        ("hold_delay", "Overdub"), ("pulse_delay", "Pulses"), ("stutter", "Auto")},
    "fx_reverb_test.py": {("freeze_reverb", "Pad Level"), ("freeze_reverb", "Pad Tone"), ("freeze_reverb", "Feed"),
                          ("hall", "Sens"), ("hall", "Release")},
    "fx_pitch_test.py": {("pitch_pedal", "Toe"), ("pitch_pedal", "Glide"), ("scale_harmony", "Key"),
                         ("scale_harmony", "Scale")},
}
OCTAVES = (125, 250, 500, 1000, 2000, 4000)
SILENT = 1e-9  # -90 dBFS
TIMING = {"Sync", "tempo"}  # fx_frame_test.py, for every sound that has them


# TRLC-LINKS: REQ-SND-847
def excused(sound, label):
    """Whether another test turns this control."""
    return label in TIMING or any((sound, label) in some for some in ELSEWHERE.values())


# TRLC-LINKS: REQ-SND-847
def alive(rig):
    """Every control makes a difference that can be heard, in the default setting or in a preset."""
    dead = [e.removesuffix(" makes no difference") for e in controls.dead(rig.sound, character.rows(rig.sound))]
    faults = [label for label in dead if not excused(rig.sound.path.stem, label)]
    yield not faults, "dead controls: " + (", ".join(faults) or "none")


# TRLC-LINKS: REQ-SND-844
def folded(rig, x, **values):
    """How many dB the mean of both sides lies below them, of what an effect adds to x under these settings."""
    alone = {label: v for label, v in (("Mix", 100), ("Direct", 0)) if label in rig.controls}
    y = rig.play(x, **{**values, **alone})
    left, right, mean = (10 ** (rms(side, 0.5) / 10) + SILENT for side in (*y, middle(y)))
    return 10 * math.log10(0.5 * (left + right) / mean)


# TRLC-LINKS: REQ-SND-844
def worst_octave(rig, **values):
    """(dB, Hz): the octave of noise that loses most, and how much."""
    y = rig.play(burst(3, 0, 0.1), **{**values, "Mix": 100})
    left, right, mean = (Spectrum(side, 0.5) for side in (*y, middle(y)))
    lost = []
    for f in OCTAVES:
        a, b, m = (10 ** (s.band(f / 1.41, f * 1.41) / 10) + SILENT for s in (left, right, mean))
        lost.append((10 * math.log10(0.5 * (a + b) / m), f))
    return max(lost)


# TRLC-LINKS: REQ-SND-844
def mono(rig):
    """What the effect adds is not lost when the sides are added up, as they are before an amplifier: the mean
    keeps at least half of the sides' level, of a strummed chord and of noise, in the default setting and in
    every preset. 6 dB is the loss of two unlike halves; more means that they cancel. A few steady tones would
    tell more of their places among the echoes than of the sound: two sides without any relation lose 3 dB,
    but one tone of them anything. The two sides of a room are without relation in every octave too."""
    if rig.sound.outputs < 2:
        return
    room = rig.sound.path.parent.name == "reverb"
    for name, row in character.rows(rig.sound):
        values = {c.label: v for c, v in zip(rig.sound.controls, row, strict=True)}
        chord, noise = (folded(rig, x, **values) for x in (plucked(CHORD, 3), burst(2, 0, 0.1)))
        yield max(chord, noise) < 6, f"{name}: the mean of both sides {chord:.1f} dB (chord), {noise:.1f} dB (noise) below them"
        if room:
            loss, octave = worst_octave(rig, **values)
            yield loss < 6, f"{name}: and {loss:.1f} dB in the octave of {octave} Hz"


TABLE = {name: [alive, mono] for name in names()}

if __name__ == "__main__":
    sys.exit(main(TABLE, sys.argv[1:]))
