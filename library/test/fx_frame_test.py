#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
"""The controls that many time, modulation, pitch, filter and utility effects share do what they show:
Level by its dB, Mix 0 the direct sound, Sync the same as its time or rate by hand, Tone a cut at its frequency; and every choice of a
menu has the name of what it does.

  python3 library/test/fx_frame_test.py [SOUND ...]"""
import re
import sys

from fx_checks import apart_by, loss
from fx_move_test import names
from fx_rig import main
from fx_signal import burst, plucked, silence

CHORD = (110, 164.81, 220)
TEMPOS = (120, 85)
# The names of a menu in the order of the numbers from which the other tests call its choices
WAVES, KINDS = ("Sine", "Triangle", "Square"), ("Low Pass", "Band Pass", "High Pass")
SCALE_STEPS = {-7: "Oct down", -5: "6th down", -4: "5th down", -3: "4th down", -2: "3rd down", 0: "Unison", 2: "3rd up",
               3: "4th up", 4: "5th up", 5: "6th up", 7: "Oct up"}
MENUS = {
    ("auto_pan", "Wave"): (*WAVES, "Random"),
    ("pattern_tremolo", "Pattern"): ("Eighths", "Gallop", "Off-beat", "Tresillo", "Clave", "Dotted", "Sixteens", "Broken"),
    ("rotary_speaker", "Rotor"): ("Slow", "Fast", "Brake"),
    ("scanner_vibrato", "Mode"): ("Vibrato 1", "Chorus 1", "Vibrato 2", "Chorus 2", "Vibrato 3", "Chorus 3"),
    ("stage_phaser", "Stages"): ("2", "4", "6", "8", "10", "12"),
    ("stage_phaser", "Wave"): WAVES,
    ("still_chorus", "Mode"): ("1", "2", "3", "4"),
    ("touch_tremolo", "Wave"): WAVES,
    ("dual_delay", "Right"): ("1/4", "1/3", "3/8", "1/2", "2/3", "3/4", "1/1", "Golden"),
    ("filter_delay", "Type"): KINDS,
    ("glass_grains", "Pitch"): ("-1 Oct", "Unison", "Fifth", "+1 Oct", "+2 Oct"),
    ("pulse_delay", "Pulses"): {n: str(n) for n in (1, 2, 3, 4, 6, 8)},
    ("rhythm_taps", "Pattern"): ("Even", "Swing", "Dotted", "Tresillo", "Rush", "Slow Down"),
    ("stutter", "Auto"): ("Off", "1 of 2", "1 of 4", "1 of 8"),
    ("three_head_echo", "Heads"): {1: "1", 2: "2", 4: "3", 3: "1+2", 6: "2+3", 5: "1+3", 7: "All"},
    ("feedback_sustainer", "Harmonic"): {1: "Note", 2: "Octave", 3: "Twelfth", 4: "2 Octaves", 5: "Third above"},
    ("follow_synth", "Octave"): {-2: "-2", -1: "-1", 0: "0", 1: "+1"},
    ("scale_harmony", "Key"): ("C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"),
    ("scale_harmony", "Scale"): ("Major", "Minor", "Dorian", "Mixolydian", "Harm Minor", "Phrygian", "Lydian"),
    ("scale_harmony", "Voice 1"): SCALE_STEPS,
    ("scale_harmony", "Voice 2"): SCALE_STEPS,
    ("step_shifter", "Pattern"): ("Octaves", "Fifths", "Major", "Minor", "Suspended", "Fall", "Random"),
    ("auto_wah", "Wave"): WAVES,
    ("chord_resonator", "Chord"): ("Fifths", "Major", "Minor", "Sus", "Major 7", "Minor 7", "Octaves"),
    ("filter_bank", "Pattern"): ("Climb", "Pairs", "Halves", "Checker", "Random"),
    ("random_filter", "Type"): KINDS,
    ("step_filter", "Pattern"): ("Up", "Down", "Zigzag", "Pulse", "Accent", "Scatter"),
    ("touch_wah", "Type"): KINDS,
    ("tracking_filter", "Type"): KINDS,
    ("twin_filter", "Motion"): ("Together", "Breathing", "Random"),
    ("tone_generator", "Wave"): ("Sine", "Triangle", "Saw", "White Noise", "Pink Noise", "Sweep"),
}
TRACKING = ("Notes", "Chords")
TIMED = ("Time", "Slice")
# What takes the direct sound away where Mix does not, so that the effect is heard alone
ALONE = {"scanner_vibrato": {"Mode": 4}, "dual_shifter": {"Direct": 0}, "pitch_pedal": {"Pedal": 100, "Toe": 12}}
RATED = ("Speed", "Rate")
SAME = -60  # dB of a difference that is only rounding


# TRLC-LINKS: REQ-SND-845
def level(rig):
    """Level moves everything by exactly what it shows, up and down."""
    x = plucked(CHORD, 1.0)
    plain = rig.play(x, Level=0)
    for shown in (-12, 6):
        factor = 10 ** (shown / 20)
        off = apart_by(rig.play(x, Level=shown), [[factor * v for v in side] for side in plain])
        yield off < SAME, f"Level {shown} differs from {shown} dB by {off:.0f} dB"


# TRLC-LINKS: REQ-SND-845
def seconds(name, tempo):
    """How long a note is: "1/8." is dotted, "1/8T" one of three in the time of two."""
    whole = 240 / tempo / int(name.removeprefix("1/").rstrip("T."))
    return whole * {"T": 2 / 3, ".": 1.5}.get(name[-1], 1)


# TRLC-LINKS: REQ-SND-845
def dry(rig):
    """Mix 0 is the direct sound and nothing else, each side for itself."""
    if rig.sound.path.stem == "tape_flanger":
        return  # its direct sound waits for the other machine: fx_turn_test.py
    x = silence(0.1) + plucked(CHORD, 1.0), silence(0.1) + plucked(CHORD[:2], 1.0)
    off = apart_by(x, rig.play(x, **{**ALONE.get(rig.sound.path.stem, {}), "Mix": 0}))
    yield off < SAME, f"Mix 0 differs from the direct sound by {off:.0f} dB"


# TRLC-LINKS: REQ-SND-845
def shown(knob, time):
    """What a knob shows for a time in seconds, as one of milliseconds or of hertz."""
    return 1000 * time if knob.label in TIMED else 1 / time


# TRLC-LINKS: REQ-SND-845
def by_hand(rig):
    """[(note length, its number, tempo, {knob: its value})] wherever the knob reaches the time or rate."""
    knob = next(rig.controls[n] for n in TIMED + RATED if n in rig.controls)
    notes = [choice for choice in rig.controls["Sync"].choices if choice[0] != "Off"]
    rows = [(name, number, tempo, shown(knob, seconds(name, tempo))) for tempo in TEMPOS for name, number in notes]
    return [(*row, {knob.label: value}) for *row, value in rows if knob.lo <= value <= knob.hi]


# TRLC-LINKS: REQ-SND-845
def synced(rig):
    """Every note length at a tempo is the same as its time, or its rate, on the knob."""
    x = plucked(CHORD, 0.5) + silence(1.0)
    worst = max((apart_by(rig.play(x, tempo=tempo, Sync=number), rig.play(x, tempo=tempo, Sync=0, **value)), name, tempo)
                for name, number, tempo, value in by_hand(rig))
    yield worst[0] < SAME, "Sync {1} at {2} differs from the knob by {0:.0f} dB".format(*worst)


# TRLC-LINKS: REQ-SND-845
def named(rig):
    """Every choice of every menu has its name; what each number does is tested with the effect itself."""
    for label, control in rig.controls.items():
        if control.choices and label != "Sync":
            want = TRACKING if label == "Tracking" else MENUS[rig.sound.path.stem, label]
            want = want if isinstance(want, dict) else dict(enumerate(want))
            got = {int(number): name for name, number in control.choices}
            yield got == want, f"{label} offers {got}"


# TRLC-LINKS: REQ-SND-845
def tone(rig):
    """Tone is the corner of a cut: little is lost far below it, some at it, much two octaves above."""
    x = burst(1.5, 0, 0.1)
    if rig.sound.path.stem == "still_chorus":
        return  # it always lets the direct sound through: fx_knob_test.py takes that off
    wet = {**({"Mix": 100} if "Mix" in rig.controls else {}), **ALONE.get(rig.sound.path.stem, {})}
    lost = loss(rig, x, ({"Tone": 16, **wet}, {"Tone": 2, **wet}))
    yield lost(500) < 1.5, f"Tone 2 takes {lost(500):.1f} dB off 500 Hz"
    yield 1.5 < lost(2000) < 9, f"{lost(2000):.1f} dB off 2 kHz"
    yield lost(8000) > 9, f"{lost(8000):.1f} dB off 8 kHz"


# TRLC-LINKS: REQ-SND-847
def offered(rig):
    """Every control that the source of a sound places reaches the player: Faust drops one that does nothing."""
    text = rig.sound.path.read_text()
    placed = set(re.findall(r'"\[(\d+)\]', text) + re.findall(r"\b\w+(?:K|Menu)\((\d+)", text))
    lost = placed - {key for item in rig.controls.values() for key in item.meta}
    yield not lost, f"controls at the places {sorted(lost) or 'none'} do nothing"


# TRLC-LINKS: REQ-SND-845
def checks(controls):
    """The checks for a sound with these controls ({label: highest value})."""
    return [named, offered] + [check for check, has in ((level, "Level" in controls), (dry, "Mix" in controls),
                                     (synced, "Sync" in controls),
                                     (tone, controls.get("Tone") == 16)) if has]


# TRLC-LINKS: REQ-SND-083
def centred(rig):
    """These sounds treat both sides alike: what comes in the middle stays there, also into an amplifier."""
    left, right = rig.play(burst(1, 0, 0.1), **({"Mix": 100} if "Mix" in rig.controls else {}))
    yield left == right or apart_by([left], [right]) < -60, "a sound in the middle stays in the middle"


# TRLC-LINKS: REQ-SND-845
def shared(rig):
    """All of them that the sound has controls for."""
    for check in checks({c.label: c.hi for c in rig.controls.values()}):
        yield from check(rig)


TABLE = {name: [shared] for name in names()}
for kind, sounds in {
    "modulation": "bias_tremolo bit_crusher four_stage_phaser frequency_shifter harmonic_tremolo optical_tremolo "
                  "pattern_tremolo pitch_vibrato ring_modulator scanner_vibrato touch_flanger touch_phaser touch_tremolo",
    "delay": "bucket_delay digital_delay filter_delay hold_delay lofi_delay pitch_delay reverse_delay stutter "
             "swell_delay tape_echo",
    "pitch": "analog_octaver capo chord_shifter feedback_sustainer follow_synth pitch_pedal octave_stack step_shifter",
    "filter": "auto_wah comb_filter ladder_filter pedal_wah random_filter step_filter sweep_knob touch_wah "
              "tracking_filter twin_filter vowel_filter",
    "utility": "gain_pan input_blend stereo_tool tone_generator",
}.items():
    for sound in sounds.split():
        TABLE[f"{kind}/{sound}"].append(centred)

if __name__ == "__main__":
    sys.exit(main(TABLE, sys.argv[1:]))
