#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
"""Every time, modulation, pitch, filter and utility effect leaves a played phrase as loud as it was, at its
default and in every preset (loudness.py). An echo or a tail fills the gaps between the notes, so a delay or a
reverb may add up to 3 dB, but it never touches the direct sound.

  python3 library/test/fx_loud_test.py [SOUND ...]"""
import itertools
import math
import random
import sys

import character
import loudness
import numpy as np
from fx_move_test import names
from fx_rig import main
from fx_signal import FS, plucked

EVEN = (-1, 1)  # dB against the phrase
ECHOES = (0, 3)
PEAK = 3  # dB over the peak of the phrase
TOUCH = (-6, 6)  # dB of a soft and a loud touch
TOUCHED = (-2, 2)  # dB that what follows the touch may add or take there
DIRECT = 0.2  # dB
ALONE = 2  # dB more or less for a chord or a low line alone, which a filter meets at one place
OFF_ITS_NOTE = {"filter/comb_filter": 5}  # dB: tuned to one note, soft beside it
LOW = (82.41, 110, 98, 123.47)
# Sounds and presets with another purpose, and what they do to the phrase in dB.
MEANT = {
    "utility/tone_generator": (3, 11),  # makes a sound of its own, at -20 dBFS and over any phrase
    "utility/band_splitter": (-7, 0.5),  # each side plays its band only
    "filter/chord_resonator": (-1, 4),  # strings that ring on after the note
    "modulation/pattern_tremolo Ping Steps": (-2.5, 1),  # silent for half of the time: as loud as before, it would peak
    "modulation/pattern_tremolo Clave Chop": (-3, 1),
    "utility/gain_pan Lead Boost": (5, 7),
    "utility/gain_pan Half Left": (-3, -1),  # one side goes down
    "utility/gain_pan Half Right": (-3, -1),
    "utility/input_blend Only A": (-3, -2),  # one input of two
    "utility/input_blend Only B": (-3, -2),
    "utility/input_blend Side by Side": (-6, -5),
    "reverb/bloom Pad Only": (-2, 3),  # no direct sound: the attacks are gone, and Level is all the way up
    "reverb/reverse_reverb Only Behind": (-2, 3),
    "filter/tracking_filter Whistle Lead": (-1.5, 1),  # one partial is left of a note
}
FOLLOWERS = ("filter/auto_wah", "filter/touch_wah", "filter/tracking_filter", "modulation/touch_flanger",
             "modulation/touch_phaser", "modulation/touch_tremolo", "pitch/follow_synth")
RESTS = (1.3, 3.1, 5.7, 8.9)  # s before a line, for other places of a filter that takes them by chance
SWALLOWS = ("delay/stutter", "delay/swell_delay")  # they play instead of the direct sound, or fade it in
CHORDS = ((82.41, 123.47, 164.81, 207.65, 246.94, 329.63), (110, 164.81, 220, 261.63, 329.63), (196,), (220,),
          (246.94,), (293.66,), (146.83, 220, 293.66, 392))


# TRLC-LINKS: REQ-SND-843
def phrase():
    """Two chords, a line and a chord, a second each, as loud as every sound of the library."""
    x = np.array(list(itertools.chain.from_iterable(plucked(c, 1.0)[:FS] for c in CHORDS)))
    return x * 10 ** ((loudness.TARGET - loudness.loudness(x)) / 20)


# TRLC-LINKS: REQ-SND-843
def change(rig, x, values):
    """dB that a setting adds to the loudness and to the peak of x."""
    y = np.array(rig.play(x.tolist(), **values))
    return loudness.loudness(y) - loudness.loudness(x), 20 * math.log10(np.abs(y).max() / np.abs(x).max())


# TRLC-LINKS: REQ-SND-843
def window(name, preset):
    """The least and the most dB that a preset of "category/sound" may add; preset "" is the default."""
    usual = ECHOES if name.startswith(("delay/", "reverb/")) and name != "delay/stutter" else EVEN
    return MEANT.get(f"{name} {preset}", MEANT.get(name, usual))


# TRLC-LINKS: REQ-SND-843
def even(rig):
    """The default and every preset leave the loudness, and no peak jumps out."""
    path = rig.sound.path
    name, x = f"{path.parent.name}/{path.stem}", phrase()
    for setting, row in character.rows(rig.sound):
        preset = "" if setting == "default" else setting.removeprefix("preset:").replace("_", " ")
        values = {c.label: v for c, v in zip(rig.sound.controls, row, strict=True)}
        least, most = window(name, preset)
        louder, peak = change(rig, x, values)
        yield least <= louder <= most, f"{preset or 'the default'} adds {louder:+.1f} dB ({least} to {most})"
        yield peak <= max(PEAK, most), f"{preset or 'the default'} adds {peak:+.1f} dB to the peak"


# TRLC-LINKS: REQ-SND-843
def strummed(rig):
    """At its default a sound treats a chord alone and a line on the low strings alone much as it treats the phrase."""
    path = rig.sound.path
    name = f"{path.parent.name}/{path.stem}"
    least, most = window(name, "")
    room = OFF_ITS_NOTE.get(name, ALONE)
    for played, x in (("a strummed chord", plucked(CHORDS[0], 2.5)), ("a low line", [v for f in LOW for v in plucked((f,), 0.6)])):
        louder, _ = change(rig, np.array(x), {})
        yield least - room <= louder <= most + room, f"{played} comes out {louder:+.1f} dB ({least - room} to {most + room})"


# TRLC-LINKS: REQ-SND-843
def touched(rig):
    """What follows the playing stays even for a soft and for a loud touch."""
    least, most = TOUCHED
    for touch in TOUCH:
        louder, _ = change(rig, phrase() * 10 ** (touch / 20), {})
        yield least <= louder <= most, f"a touch of {touch:+d} dB comes out {louder:+.1f} dB ({least} to {most})"


# TRLC-LINKS: REQ-SND-843
def keeps_direct(rig):
    """The direct sound stays as loud, and echoes and tail together are no louder than it. In noise the part of the
    output that moves with the input is the direct sound."""
    noise = random.Random(1)
    x = np.array([0.1 * noise.uniform(-1, 1) for _ in range(6 * FS)])
    direct = np.array(rig.play(x.tolist())) @ x / (x @ x)
    off = max(abs(20 * math.log10(max(g, 1e-9))) for g in direct)
    yield off < DIRECT, f"the direct sound moves by {off:.2f} dB"
    x = phrase()
    added = np.array(rig.play(x.tolist())) - np.outer(direct, x)
    under = loudness.loudness(added) - loudness.loudness(x)
    yield under <= 0, f"echoes and tail are {under:+.1f} dB against the direct sound"


# TRLC-LINKS: REQ-SND-843
def any_draw(rig):
    """What a sound draws by chance goes on while nothing is played: a low line is as loud after any rest."""
    line = [v for f in LOW for v in plucked((f,), 0.6)]
    least, most = window(f"{rig.sound.path.parent.name}/{rig.sound.path.stem}", "")
    for rest in RESTS:
        louder, _ = change(rig, np.array([0.0] * int(rest * FS) + line), {})
        yield least - ALONE <= louder <= most + ALONE, f"a low line after {rest} s comes out {louder:+.1f} dB ({least - ALONE} to {most + ALONE})"


TABLE = {name: [even, strummed] for name in names()}
TABLE["filter/random_filter"].append(any_draw)
TABLE["utility/tone_generator"] = [even]  # it does not hear what is played
for sound in FOLLOWERS:
    TABLE[sound].append(touched)
for sound, checks in TABLE.items():
    if sound.startswith(("delay/", "reverb/")) and sound not in SWALLOWS:
        checks.append(keeps_direct)

if __name__ == "__main__":
    sys.exit(main(TABLE, sys.argv[1:]))
