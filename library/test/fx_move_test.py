#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
"""Every time, modulation, pitch, filter and utility effect: no click when a control moves, and the
input unchanged at Mix 0 and Level 0.

  python3 library/test/fx_move_test.py [SOUND ...]"""
import sys

import sounds
from fx_rig import FS, RAMP, main
from fx_signal import rms, tone

FAMILIES = ["modulation", "delay", "reverb", "pitch", "filter", "utility"]
BLOCK = 32
STEEPER = 4.0  # a click bends the wave more sharply than the sound itself does; a sweep may too
FLOOR = 0.0015  # second difference of a click that nobody hears, at 0.1 peak level
ROUGH = ("bit_crusher",)  # its middle settings bend the wave more than both ends: they count as steady too


# TRLC-LINKS: REQ-SND-831
def bend(channels, start, end):
    """Largest second difference between two times in seconds."""
    span = range(round(start * FS), round(end * FS))
    return max(abs(x[i] - 2 * x[i - 1] + x[i - 2]) for x in channels for i in span)


# TRLC-LINKS: REQ-SND-831
def ramp(control, at, ends):
    """The moves of one control between two values as the engine makes them: a knob over 20 ms, a switch
    or a menu at once."""
    steps = 1 if control.switch or control.choices else RAMP
    a, b = ends
    return [(round(at * FS) + BLOCK * k, {control.label: a + (b - a) * (k + 1) / steps})
            for k in range(steps)]


# TRLC-LINKS: REQ-SND-831
def smooth(rig):
    """Each control goes from end to end and back under a steady tone."""
    x = tone([220], 3.2)
    rough = rig.sound.path.stem in ROUGH
    for c in rig.controls.values():
        if c.label == "tempo":
            continue
        moves = ramp(c, 1.2, (c.lo, c.hi)) + ramp(c, 2.2, (c.hi, c.lo))
        y = rig.play(x, moves, **{c.label: c.lo})
        steady = max(FLOOR, *(bend(y, a, b) for a, b in ((0.8, 1.2), (1.8, 2.2), (2.8, 3.2))),
                     *([bend(rig.play(x, **{c.label: (c.lo + c.hi) / 2}), 0.8, 1.2)] if rough else []))
        ratio = max(bend(y, a, b) for a, b in ((1.2, 1.5), (2.2, 2.5))) / steady
        yield ratio < STEEPER, f"{c.label} moves with {ratio:.1f} times the steady bend"


# TRLC-LINKS: REQ-SND-839
def transparent(rig):
    """Mix 0 and Level 0 give back the input."""
    x = tone([110, 1760], 1)
    y = rig.play(x, Mix=0, Level=0)
    off = max(rms([a - b for a, b in zip(side, x, strict=True)], 0.5) for side in y)
    yield off < -90, f"Mix 0 differs from the input by {off:.0f} dBFS"


# TRLC-LINKS: REQ-SND-839
def unmixed(rig):
    """A sound that is excused from `transparent` really lacks one of the two knobs."""
    yield not {"Mix", "Level"} <= rig.controls.keys(), "has no Mix with a Level that could give back the input"


# TRLC-LINKS: REQ-SND-831, REQ-SND-839
def names():
    """All effects of these families, as "category/sound"."""
    return [f"{f}/{p.stem}" for f in FAMILIES for p in sorted((sounds.LIB / f).iterdir()) if p.suffix in (".dsp", ".c")]


TABLE = {name: [smooth, transparent] for name in names()}
for kind, unmixed_ones in {
    "modulation": "auto_pan bias_tremolo harmonic_tremolo optical_tremolo pattern_tremolo pitch_vibrato rotary_speaker",
    "delay": "stutter",
    "pitch": "analog_octaver capo chord_shifter dual_shifter feedback_sustainer octave_stack scale_harmony twelve_string",
    "filter": "sweep_knob",
    "utility": "band_splitter gain_pan input_blend side_delay stereo_maker stereo_tool tone_generator",
}.items():
    for sound in unmixed_ones.split():
        TABLE[f"{kind}/{sound}"] = [smooth, unmixed]
TABLE["modulation/tape_flanger"] = [smooth]  # its direct sound is a tape machine too, up to 4 ms late: fx_mod_test.py

if __name__ == "__main__":
    sys.exit(main(TABLE, sys.argv[1:]))
