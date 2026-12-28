# SPDX-License-Identifier: GPL-3.0-or-later
# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
"""What the rigs promise, measured: that every switch and the pedal do something, and what each rig is for.

Every sentence of a rig that says what is heard has a promise here that quotes it, or stands in ELSEWHERE with who
judges it. What only an ear can judge is in the table of library/CATALOGUE-guitar.md."""
import math

import loudness
import numpy as np
import rigs
from rig_checks import (
    bounced,
    echoes,
    least,
    more,
    most,
    pulsing,
    rising,
    second_voice,
    steps_back,
    turned,
)
from rig_measures import (
    air,
    boom,
    boomy,
    bottom,
    bright,
    centre,
    climb,
    deep,
    ending,
    full,
    harshness,
    late,
    loss,
    lows,
    middle,
    moving,
    octave,
    quick,
    rest,
    ringing,
    rough,
    rough_low,
    sharp,
    shrill,
    spread,
    stopping,
    swinging,
    tail,
    third,
    touch,
    under,
    weight,
    width,
)
from rig_player import FS, Player, distance, let_go

FELT, SWEPT = 1, 2  # dB that a switch and the pedal have to change
JUMP = 6  # LU that the pedal may make it louder than the loudest snapshot is meant to be


CLEAR, NEARLY = -30, -20  # dB of harmonics, 3 and 10 %: clean, nearly clean
FIERCE = -10  # dB of harmonics, 30 %: a fuzz
FAR = -20  # dB of the second after a chord against the chord: far away

# {rig: [(words of its text, check, what breaks it)]}: the sounds that a promise rests on taken out, their
# controls set to one value in all snapshots, or a sound added behind the last one.
PROMISES = {
    "acoustic": [
        ("without a boom", most(boom, "Strum", 27), {"off": ["eq/dynamic"]}),
        ("boom and harshness only when they appear", more(harshness, (("Strum", "eq/dynamic"), "Strum"), 3), {"off": ["eq/dynamic"]}),
        ("Holds back boom and harshness", most(shrill, "Strum", 3), {"off": ["eq/dynamic"], "set": {"amp/acoustic": {"De-Quack": 0, "Treble": 12}}}),
        ("Closer", more(tail, ("Strum", "Fingers"), 3), {"off": ["reverb/chamber"]}),
        ("warmer", more(bright, ("Strum", "Fingers"), 2), {"set": {"amp/acoustic": {"Treble": 0, "Body": 6}}}),
        ("more middle", more(middle, ("Solo", "Strum"), 2), {"set": {"amp/acoustic": {"Middle": 0}}}),
        ("Thinner", more(lows, ("Strum", "Band"), 3), {"off": ["amp/acoustic"]}),
        ("dry to a room", turned(tail, 6), {"off": ["reverb/chamber"]})],
    "arpeggio": [
        ("fills the gaps", echoes("Arpeggio", 0.375, 0.75, 1.125), {"off": ["delay/rhythm_taps"]}),
        ("dance on in the echo", echoes("Arpeggio", 0.375, 0.75, 1.125), {"off": ["delay/rhythm_taps"]}),
        ("less echo", more(tail, ("Arpeggio", "Strum"), 3), {"set": {"delay/rhythm_taps": {"Mix": 28}}}),
        ("starts to break up", more(rough, ("Drive", "Arpeggio"), 6), {"set": {"amp/chime": {"Gain": 4}}}),
        ("ring evenly", more(spread, (("Arpeggio", "dynamics/opto"), "Arpeggio"), 2), {"set": {"dynamics/opto": {"Reduction": 0}}}),
        ("How much echo", turned(tail, 6), {"off": ["delay/rhythm_taps"]})],
    "ballad": [
        ("clean sound", most(rough, "Verse", CLEAR), {"set": {"amp/loudclean": {"Gain": 10}}}),
        ("Wide", least(width, "Verse", -15), {"off": ["modulation/still_chorus", "reverb/hall"]}),
        ("Larger", more(tail, ("Chorus", "Verse"), 3), {"off": ["delay/digital_delay", "reverb/hall"]}),
        ("steps back while you play", steps_back("Chorus", "delay/digital_delay", 3), {"set": {"delay/digital_delay": {"Duck": 0}}}),
        ("clean line", most(rough, "Solo", CLEAR), {"set": {"amp/loudclean": {"Gain": 10}}}),
        ("Makes the guitar wide", more(width, ("Verse", ("Verse", "modulation/still_chorus")), 3), {"off": ["modulation/still_chorus"]}),
        ("near to far away", turned(tail, 6), {"off": ["reverb/hall"]})],
    "bassfuzz": [
        ("clean bass still under it", more(rough, ("Wall", "Fuzz"), 3), {"set": {"drive/bassfuzz": {"Clean": 0}}}),
        ("firm bottom", more(bottom, ("Fuzz", "Growl"), -2), {"set": {"drive/bassfuzz": {"Scoop": 0, "Tone": 10}, "eq/cuts": {"Low Cut": 300}}}),
        ("amplifier alone", more(rough, ("Fuzz", "Growl"), 6), {"off": ["drive/bassfuzz"]}),
        ("All fuzz", more(rough, ("Wall", "Fuzz"), 3), {"set": {"drive/bassfuzz": {"Clean": 8}}}),
        ("takes the fizz off", more(bright, (("Fuzz", "eq/cuts"), "Fuzz"), 3), {"set": {"eq/cuts": {"High Cut": 18000}}}),
        ("clean bass to all fuzz", turned(rough, 3), {"off": ["drive/bassfuzz"]})],
    "bassrock": [
        ("keeps the low end", more(bottom, ("Pick", "Clean"), -2), {"set": {"drive/bassdrive": {"Low Level": -12}}}),
        ("Rough on top", more(rough, ("Pick", "Clean"), 6), {"off": ["drive/bassdrive"], "set": {"amp/basslarge": {"Gain": 3}}}),
        ("stack alone", most(rough, "Clean", CLEAR), {"set": {"amp/basslarge": {"Gain": 9}}}),
        ("more middle", more(middle, ("Solo", "Pick"), 2), {"set": {"amp/basslarge": {"Middle": 5}}}),
        ("How rough", turned(rough, 6), {"off": ["drive/bassdrive"]})],
    "bassround": [
        ("Clean, warm", most(rough, "Fingers", CLEAR), {"set": {"amp/basslarge": {"Gain": 9}}}),
        ("equally loud", most(spread, "Fingers", 9), {"off": ["dynamics/softknee"]}),
        ("Makes the notes even", most(spread, "Fingers", 9), {"off": ["dynamics/softknee"]}),
        ("Darker", more(bright, ("Fingers", "Soft"), 2), {"set": {"amp/basslarge": {"Treble": 5}}}),
        ("little rough", more(rough, ("Push", "Fingers"), 6), {"set": {"amp/basslarge": {"Gain": 2}}}),
        ("clean to rough", turned(rough, 6), {"off": ["amp/basslarge"]})],
    "bassslap": [
        ("Bright, tight", more(bright, ("Slap", "Fingers"), 2), {"off": ["amp/bassmodern"]}),
        ("Deep thumb", more(deep, ("Slap", "Fingers"), 3), {"off": ["amp/bassmodern"]}),
        ("bright pull", more(bright, ("Slap", "Fingers"), 2), {"off": ["amp/bassmodern"]}),
        ("middle comes back", more(middle, ("Fingers", "Slap"), 2), {"off": ["amp/bassmodern"]}),
        ("more middle", more(middle, ("Solo", "Slap"), 2), {"off": ["amp/bassmodern"]}),
        ("at the same level", more(spread, (("Slap", "dynamics/bass2band"), "Slap"), 2), {"off": ["dynamics/bass2band"]}),
        ("bright horn", turned(air, 3), {"off": ["cab/b410"]})],
    "classicrock": [
        ("Crunchy", more(rough, ("Crunch", "Clean"), 6), {"off": ["amp/rawlarge"]}),
        ("rough edge", more(rough, ("Crunch", "Clean"), 6), {"off": ["amp/rawlarge"]}),
        ("turned down", more(rough, ("Crunch", "Clean"), 6), {"set": {"amp/rawlarge": {"Gain": 5.5}}}),
        ("Boosted", more(rough, ("Lead", "Crunch"), 3), {"off": ["drive/treblebooster"]}),
        ("longer notes", more(loss, (("Lead", "drive/treblebooster"), "Lead"), 1), {"off": ["drive/treblebooster"]}),
        ("clean to crunch", turned(rough, 6), {"off": ["amp/rawlarge"]})],
    "country": [
        ("short echo behind every note", echoes("Picking", 0.242), {"off": ["delay/tape_echo"]}),
        ("stay even", most(spread, "Picking", 7), {"off": ["dynamics/fet"]}),
        ("equally loud", most(spread, "Picking", 7), {"off": ["dynamics/fet"]}),
        ("without the short echo", more(quick, ("Picking", "Chords"), 2), {"off": ["delay/tape_echo"]}),
        ("Pushed", more(rough, ("Solo", "Picking"), 3), {"off": ["drive/cleanboost"]}),
        ("Pushes the amplifier", more(rough, ("Solo", "Picking"), 3), {"off": ["drive/cleanboost"]}),
        ("How much of the short echo", turned(quick, 6), {"off": ["delay/tape_echo"]})],
    "deathsaw": [
        ("chain saw", least(rough, "Saw", FIERCE), {"off": ["drive/buzz"]}),
        ("full saw", least(rough, "Saw", FIERCE), {"off": ["drive/buzz"]}),
        ("More low end", more(lows, ("Slow", "Saw"), 2), {"off": ["eq/graphic10"]}),
        ("middle comes forward", more(middle, ("Solo", "Saw"), 2), {"off": ["eq/graphic10"]}),
        ("Closes when you stop", most(ending, "Saw", 150), {"off": ["dynamics/gate"]}),
        ("How sharp", turned(sharp, 3), {"off": ["drive/buzz"]})],
    "doom": [
        ("heavy", least(rough, "Riff", FIERCE), {"off": ["drive/hollow"]}),
        ("last for bars", more(loss, ("Quiet", "Riff"), 4), {"off": ["drive/hollow"]}),
        ("amplifier alone", more(rough, ("Riff", "Quiet"), 6), {"off": ["drive/hollow"], "set": {"amp/barking": {"Gain": 2}}}),
        ("More room", more(tail, ("Drone", "Riff"), 3), {"off": ["reverb/room"]}),
        ("octave above", turned(octave, 6), {"off": ["drive/hollow"]})],
    "funk": [
        ("guitar in a room", more(tail, ("Rhythm", ("Rhythm", "reverb/room")), 3), {"off": ["reverb/room"]}),
        ("clean", most(rough, "Rhythm", CLEAR), {"set": {"amp/cleanlarge": {"Gain": 10}}}),
        ("even", most(spread, "Rhythm", 7), {"off": ["dynamics/fet"]}),
        ("Evens out", most(spread, "Rhythm", 7), {"off": ["dynamics/fet"]}),
        # Dry is how much is left, not when it ends: that time also counts the hum that a compressor lifts in the rest.
        ("Dry", most(tail, "Rhythm", -40), {"set": {"reverb/room": {"Decay": 2, "Mix": 40}}}),
        ("Wider", more(width, ("Chorus", "Rhythm"), 3), {"off": ["modulation/classic_chorus", "reverb/room"]}),
        ("Fuller", more(full, ("Solo", "Rhythm"), 1), {"off": ["amp/cleanlarge"]}),
        ("Makes the sound wide", more(width, ("Chorus", ("Chorus", "modulation/classic_chorus")), 3), {"off": ["modulation/classic_chorus"]}),
        ("dry to a room", turned(tail, 6), {"off": ["reverb/room"]})],
    "fuzzwall": [
        ("Huge", least(rough, "Wall", FIERCE), {"off": ["drive/sustain"]}),
        ("held chords", more(loss, ("Clean", "Wall"), 6), {"off": ["drive/sustain"]}),
        ("slow sweep", more(moving, ("Jet", "Wall"), 3), {"off": ["modulation/tape_flanger"]}),
        ("quiet verse", most(rough, "Clean", CLEAR), {"set": {"amp/loudclean": {"Gain": 10, "Master": 10}}}),
        ("middle comes forward", more(middle, ("Solo", "Wall"), 2), {"off": ["drive/sustain"]}),
        ("dark to cutting", turned(bright, 6), {"off": ["drive/sustain"]})],
    "garage": [
        ("dying fuzz", more(rough, ("Noise", "Rough"), 6), {"off": ["drive/gated"]}),
        ("stop dead", most(stopping, "Noise", 150), {"off": ["drive/gated", "dynamics/gate"]}),
        ("amplifier alone", more(rough, ("Noise", "Rough"), 6), {"off": ["drive/gated"]}),
        ("rings to one that dies at once", more(ringing, ("heel", "toe"), 500), {"off": ["drive/gated"]})],
    "harmony": [
        ("in the key of A minor", second_voice, {"off": ["pitch/scale_harmony"]}),
        ("one note at a time becomes two", second_voice, {"set": {"pitch/scale_harmony": {"Level 1": 0}}}),
        ("without the second voice", second_voice, {"off": ["pitch/scale_harmony"]}),
        ("Fades the second guitar in", turned(third, 15), {"off": ["pitch/scale_harmony"]})],
    "jazz": [
        ("guitar in a room", more(tail, ("Chords", ("Chords", "reverb/chamber")), 3), {"off": ["reverb/chamber"]}),
        ("Warm and dark", most(bright, "Chords", -12), {"off": ["cab/g115field"]}),
        ("Round", most(bright, "Chords", -12), {"off": ["cab/g115field"]}),
        ("more open", more(bright, ("Melody", "Chords"), 1), {"set": {"eq/tilt": {"Tilt": -2.5}}}),
        ("Darker", more(bright, ("Chords", "Ballad"), 2), {"set": {"eq/tilt": {"Tilt": -2.5}}}),
        ("larger room", more(tail, ("Ballad", "Chords"), 3), {"off": ["reverb/chamber"]}),
        ("Takes the edge off", more(bright, (("Chords", "eq/tilt"), "Chords"), 2), {"off": ["eq/tilt"]}),
        ("closed to an open tone", turned(bright, 4), {"off": ["eq/tilt"]})],
    "loudblues": [
        ("near its limit", least(touch, "Rhythm", 10), {"off": ["amp/touch"]}),
        ("Thick", more(rough, ("Lead", "Clean"), 6), {"off": ["drive/middle", "amp/touch"]}),
        ("rough edge", more(rough, ("Rhythm", "Clean"), 6), {"set": {"amp/touch": {"Gain": 1.5}}}),
        ("Nearly clean", most(rough, "Clean", NEARLY), {"set": {"amp/touch": {"Gain": 10}}}),
        ("over its limit", more(rough, ("Lead", ("Lead", "drive/middle")), 3), {"off": ["drive/middle"]}),
        ("clean to rough", turned(rough, 6), {"off": ["amp/touch"]})],
    "modern": [
        ("Percussive", most(ending, "Rhythm", 150), {"off": ["dynamics/gate"]}),
        ("Dry and hard", most(rest, "Rhythm", -40), {"off": ["dynamics/gate"]}),
        ("in a hall", more(tail, ("Lead", "Rhythm"), 6), {"off": ["reverb/hall", "delay/digital_delay"]}),
        ("Clean, wide", most(rough, "Ambient", CLEAR), {"set": {"amp/loudclean": {"Gain": 10, "Master": 10}}}),
        ("wide", least(width, "Ambient", -15), {"off": ["reverb/hall"]}),
        ("far away", more(tail, ("Ambient", "Lead"), 3), {"off": ["reverb/hall"]}),
        ("Closes when you stop", most(ending, "Rhythm", 150), {"off": ["dynamics/gate"]}),
        ("Tightens", more(boomy, (("Rhythm", "drive/tight"), "Rhythm"), 2), {"off": ["drive/tight"]}),
        ("dry to a large hall", turned(tail, 6), {"off": ["reverb/hall"]})],
    "octavefuzz": [
        ("ghost an octave higher", more(octave, ("Octave", "Fuzz"), 6), {"off": ["drive/octave"]}),
        ("ghost sings along", more(octave, ("Octave", "Fuzz"), 6), {"off": ["drive/octave"]}),
        ("same fuzz", more(rough, ("Fuzz", "Rhythm"), 6), {"off": ["drive/octave"]}),
        ("without the fuzz", more(rough, ("Fuzz", "Rhythm"), 6), {"off": ["drive/octave"]}),
        ("Fades the ghost in", turned(octave, 6), {"off": ["drive/octave"]})],
    "organ": [
        ("turning speaker", pulsing("Fast", 6.7, off=["pitch/chord_shifter"]), {"off": ["modulation/rotary_speaker"]}),
        ("turns slowly", pulsing("Slow", 0.8, off=["pitch/chord_shifter"]), {"set": {"modulation/rotary_speaker": {"Rotor": "Fast"}}}),
        ("speeds up", pulsing("Fast", 6.7, off=["pitch/chord_shifter"]), {"set": {"modulation/rotary_speaker": {"Rotor": "Slow"}}}),
        ("Your guitar", more(under, ("Slow", "Guitar"), 15), {"off": ["pitch/chord_shifter"]}),
        ("high pipes", turned(octave, 6), {"off": ["pitch/chord_shifter"]})],
    "postrock": [
        ("From a whisper to a storm", more(rough, ("Storm", "Whisper"), 6), {"off": ["drive/valvedrive"], "set": {"amp/opencrunch": {"Gain": 4}}}),
        ("Clean", most(rough, "Whisper", CLEAR), {"set": {"amp/opencrunch": {"Gain": 7}}}),
        ("far away", least(tail, "Whisper", FAR), {"off": ["reverb/cathedral", "delay/dual_delay"]}),
        ("Rougher", more(rough, ("Pulse", "Whisper"), 6), {"set": {"amp/opencrunch": {"Gain": 4}}}),
        ("echo carries the rhythm", echoes("Pulse", 1, 2), {"off": ["delay/dual_delay"]}),
        ("Everything on", more(rough, ("Storm", "Pulse"), 6), {"off": ["drive/valvedrive"], "set": {"amp/opencrunch": {"Gain": 4}}}),
        ("echo build up", turned(late, 6), {"off": ["delay/dual_delay"]})],
    "punk": [
        # Dry as in funk: with this much gain the hum in the rest counts as sound that has not ended. Nothing in
        # this rig rings on, so what breaks the promise is a room behind it.
        ("dry", most(tail, "Full", -40), {"add": ["reverb/room"]}),
        ("Half as rough", more(rough, ("Full", "Verse"), 4), {"off": ["amp/barking"]}),
        ("More gain, and louder", more(rough, ("Solo", "Full"), 2), {"off": ["drive/stackbox"]}),
        ("More gain.", more(rough, ("Solo", "Full"), 2), {"off": ["drive/stackbox"]}),
        ("clean to rough", turned(rough, 6), {"off": ["amp/barking"]})],
    "reggae": [
        ("an echo to throw", more(tail, ("Dub", "Skank"), 6), {"off": ["delay/tape_echo"]}),
        ("Dry and short", more(tail, ("Dub", "Skank"), 6), {"off": ["delay/tape_echo"]}),
        ("Keeps the strokes even", most(spread, "Skank", 9), {"off": ["dynamics/opto"]}),
        ("run away in the echo", echoes("Dub", 0.75, 1.5), {"off": ["delay/tape_echo"]}),
        ("into the echo", more(tail, ("Dub", "Skank"), 6), {"off": ["delay/tape_echo"]}),
        ("Lets the echo run away", turned(late, 6), {"off": ["delay/tape_echo"]})],
    "rockabilly": [
        ("One quick echo", bounced, {"off": ["delay/tape_echo"]}),
        ("one echo", bounced, {"set": {"delay/tape_echo": {"Feedback": 60}}}),
        ("a little less of it", more(quick, ("Bounce", "Chords"), 1), {"set": {"delay/tape_echo": {"Mix": 38}}}),
        ("Pushed", more(rough, ("Solo", "Bounce"), 3), {"off": ["drive/cleanboost"]}),
        ("Pushes the amplifier", more(rough, ("Solo", "Bounce"), 3), {"off": ["drive/cleanboost"]}),
        ("How much echo", turned(quick, 6), {"off": ["delay/tape_echo"]})],
    "seventies": [
        ("Heavy", more(rough, ("Riff", "Verse"), 6), {"off": ["amp/rawlarge"]}),
        ("Heavy low strings", more(rough_low, ("Riff", "Verse"), 6), {"off": ["amp/rawlarge"]}),
        ("Softer", more(rough, ("Riff", "Verse"), 6), {"off": ["amp/rawlarge"]}),
        ("Pushed", more(rough, ("Solo", ("Solo", "drive/cleanboost")), 2), {"off": ["drive/cleanboost"]}),
        ("further away", more(tail, ("Solo", "Riff"), 3), {"off": ["reverb/plate"]}),
        ("Pushes the amplifier", more(rough, ("Solo", ("Solo", "drive/cleanboost")), 2), {"off": ["drive/cleanboost"]}),
        ("dry to far away", turned(tail, 6), {"off": ["reverb/plate"]})],
    "sixtiesfuzz": [
        ("swirls", more(moving, ("Swirl", "Fuzz"), 3), {"off": ["modulation/four_stage_phaser"]}),
        ("Thick", more(loss, ("Clean", "Fuzz"), 5), {"off": ["drive/roundfuzz"]}),
        ("slow swirl", more(moving, ("Swirl", "Fuzz"), 3), {"off": ["modulation/four_stage_phaser"]}),
        ("shape with the pedal", turned(centre, 0.7), {"off": ["filter/pedal_wah"]}),
        ("amplifier alone, with the swirl", most(rough, "Clean", CLEAR), {"set": {"amp/loudclean": {"Gain": 10}}})],
    "slide": [
        ("even notes", most(spread, "Lead", 6), {"off": ["dynamics/squash", "drive/middle", "amp/touch"]}),
        ("Long", more(loss, (("Lead", "dynamics/squash"), "Lead"), 3), {"off": ["dynamics/squash"]}),
        ("hold as long as you want", more(loss, (("Lead", "dynamics/squash"), "Lead"), 3), {"off": ["dynamics/squash"]}),
        ("Holds the notes", more(loss, (("Lead", "dynamics/squash"), "Lead"), 3), {"off": ["dynamics/squash"]}),
        ("with an edge", more(rough, ("Rhythm", "Clean"), 6), {"set": {"amp/touch": {"Gain": 1.5}}}),
        ("Quiet and even", most(spread, "Clean", 7), {"off": ["dynamics/squash"]}),
        ("Rougher", more(rough, ("Lead", ("Lead", "drive/middle")), 3), {"off": ["drive/middle"]}),
        ("How rough", turned(rough, 6), {"off": ["amp/touch"]})],
    "slowblues": [
        ("answers your touch", least(touch, "Lead", 10), {"off": ["amp/rawsmall", "drive/middle"]}),
        ("Singing", more(loss, ("Rhythm", "Lead"), 2), {"off": ["drive/middle"], "set": {"amp/rawsmall": {"Volume": 3.5}}}),
        ("Soft chords", more(rough, ("Lead", "Rhythm"), 6), {"off": ["drive/middle"], "set": {"amp/rawsmall": {"Volume": 3.5}}}),
        ("More of everything", more(rough, ("Climax", "Lead"), 2), {"set": {"drive/middle": {"Drive": 3.5}}}),
        ("More of everything for the last verse", more(tail, ("Climax", "Lead"), 2), {"set": {"delay/tape_echo": {"Mix": 18}}}),
        ("hold longer", more(loss, (("Lead", "drive/middle"), "Lead"), 1), {"off": ["drive/middle"]}),
        ("clean to singing", turned(rough, 6), {"off": ["amp/rawsmall"]})],
    "smallcombo": [
        ("breaks up when you dig in", least(touch, "Edge", 10), {"off": ["amp/chimesmall"]}),
        ("Clean when you play softly", least(touch, "Edge", 10), {"off": ["amp/chimesmall"]}),
        ("Turned down", more(rough, ("Edge", "Clean"), 6), {"off": ["amp/chimesmall"]}),
        ("Pushed", more(rough, ("Lead", "Edge"), 3), {"off": ["drive/cleanboost"]}),
        ("into its rough range", more(rough, ("Lead", "Edge"), 3), {"off": ["drive/cleanboost"]}),
        ("clean to rough", turned(rough, 6), {"off": ["amp/chimesmall"]})],
    "smoothsolo": [
        ("endless", more(loss, ("Clean", "Lead"), 6), {"off": ["drive/middle"], "set": {"amp/smoothlead": {"Gain": 1.5, "OD Level": 1}}}),
        ("sing and hold", more(loss, ("Clean", "Lead"), 6), {"off": ["drive/middle"], "set": {"amp/smoothlead": {"Gain": 1.5, "OD Level": 1}}}),
        ("half the gain", more(rough, ("Lead", "Rhythm"), 3), {"off": ["drive/middle"], "set": {"amp/smoothlead": {"Gain": 4, "OD Level": 4}}}),
        ("Clean, in a hall", most(rough, "Clean", CLEAR), {"set": {"amp/smoothlead": {"Gain": 6, "OD Level": 5}}}),
        ("in a hall", more(tail, ("Clean", ("Clean", "reverb/hall")), 3), {"off": ["reverb/hall"]}),
        ("Even longer notes", more(loss, (("Lead", "drive/middle"), "Lead"), 1), {"off": ["drive/middle"]}),
        ("How much echo", turned(tail, 6), {"off": ["delay/digital_delay"]})],
    "surf": [
        ("Wet spring", more(tail, ("Lead", ("Lead", "reverb/spring")), 12), {"off": ["reverb/spring"]}),
        ("pulse in time", pulsing("Tremolo", 5.0), {"off": ["modulation/optical_tremolo"]}),
        ("Drier", more(tail, ("Lead", "Rhythm"), 3), {"off": ["reverb/spring"]}),
        ("How deep the pulse goes", turned(swinging, 6), {"off": ["modulation/optical_tremolo"]})],
    "swells": [
        ("without a beginning", rising, {"off": ["dynamics/swell"]}),
        ("fades in", rising, {"off": ["dynamics/swell"]}),
        ("Takes away the start", rising, {"off": ["dynamics/swell"]}),
        ("same cloud", least(tail, "Bells", FAR), {"off": ["reverb/shimmer", "delay/smear_delay"]}),
        ("small cloud", more(tail, ("Bells", "Dry"), 3), {"off": ["delay/smear_delay"], "set": {"reverb/shimmer": {"Mix": 16}}}),
        ("climbs an octave", turned(climb, 6), {"off": ["reverb/shimmer"]})],
    "synthbass": [
        ("follows your bass", more(under, ("Sub", "Bass"), 15), {"off": ["pitch/follow_synth"]}),
        ("buzzing", more(rough, ("Synth", "Bass"), 6), {"off": ["pitch/follow_synth"]}),
        ("Half synthesiser", more(rough, ("Both", "Bass"), 6), {"off": ["pitch/follow_synth"]}),
        ("Your bass alone", more(under, ("Sub", "Bass"), 15), {"off": ["pitch/follow_synth"]}),
        ("octave lower", more(under, ("Sub", "Synth"), 15), {"set": {"pitch/follow_synth": {"Octave": 0}}}),
        ("Warmth and weight", more(lows, ("Bass", ("Bass", "drive/bassdi")), 1), {"off": ["drive/bassdi"]}),
        # The synthesiser answers notes and no noise, so its weight is measured in one.
        ("Warmth and weight", more(weight, ("Synth", ("Synth", "drive/bassdi")), 1), {"off": ["drive/bassdi"]}),
        ("Opens the filter", turned(rough, 6), {"off": ["pitch/follow_synth"]})],
    "tapping": [
        ("Very clean", most(rough, "Tap", CLEAR), {"set": {"amp/loudclean": {"Gain": 10}}}),
        ("at one level", most(spread, "Tap", 5), {"off": ["dynamics/softknee"]}),
        ("Makes both hands even", most(spread, "Tap", 5), {"off": ["dynamics/softknee"]}),
        ("larger space", more(tail, ("Wide", "Tap"), 3), {"off": ["reverb/hall"]}),
        ("Makes the guitar wide", more(width, ("Tap", ("Tap", "modulation/still_chorus")), 3), {"off": ["modulation/still_chorus"]}),
        ("How much echo", turned(tail, 6), {"off": ["delay/digital_delay"]})],
    "thrash": [
        ("stop when your hand does", most(ending, "Rhythm", 150), {"off": ["dynamics/gate"]}),
        ("silence between them", most(rest, "Rhythm", -40), {"off": ["dynamics/gate"]}),
        ("with an echo", more(tail, ("Lead", "Rhythm"), 6), {"off": ["delay/digital_delay"]}),
        ("quiet start", most(rough, "Clean", CLEAR), {"set": {"amp/focused": {"Gain": 9}}}),
        ("Closes when you stop", most(ending, "Rhythm", 150), {"off": ["dynamics/gate"]}),
        ("Tightens", more(deep, (("Rhythm", "drive/tight"), "Rhythm"), 2), {"off": ["drive/tight"]}),
        ("How much echo", turned(tail, 6), {"off": ["delay/digital_delay"]})],
    "wahlead": [
        ("talks under your foot", turned(centre, 0.7), {"off": ["filter/pedal_wah"]}),
        ("pedal shapes every note", turned(centre, 0.7), {"off": ["filter/pedal_wah"]}),
        ("less gain", more(rough, ("Lead", "Rhythm"), 3), {"off": ["drive/middle"], "set": {"amp/vocal": {"Gain": 4.5}}}),
        ("Muted strings", most(rough, "Scratch", NEARLY), {"set": {"amp/vocal": {"Gain": 9}}}),
        ("Longer notes", more(loss, (("Lead", "drive/middle"), "Lead"), 1), {"off": ["drive/middle"]})],
}

# Sentences that no promise quotes, by who judges them: test_rigs.py compares the loudness of the snapshots.
ELSEWHERE = {
    "an ear": {"acoustic": ["sound like the guitar"], "garage": ["Splatting"], "surf": ["Dripping"]},
    "what to play with it": {
        "arpeggio": ["louder single line"], "harmony": ["Chords; the second voice is off"], "postrock": ["A line above"],
        "punk": ["Down strokes"], "reggae": ["Muted single notes"], "tapping": ["same sound for strumming"],
        "wahlead": ["same without the wah"]},
}


# TRLC-LINKS: REQ-SND-095
def switches(player, x):
    """Switches after which nothing is heard."""
    for s in player.rig["switches"]:
        if s["do"] != "block":
            continue
        shot = player.with_it(s["sound"])
        change = distance(player.hear(x, shot), player.hear(x, shot, off=[s["sound"]]))
        if not change >= FELT:
            yield f"the switch of {s['sound']} changes {change:.1f} dB"


# TRLC-LINKS: REQ-SND-095
def pedal(player, x):
    """A pedal that does nothing, clips or jumps."""
    ends = [player.pedalled(x, end) for end in ("heel", "toe")]
    change = distance(*ends)
    if not change >= SWEPT:
        yield f"the pedal changes {change:.1f} dB"
    most = loudness.TARGET + JUMP + max(s.get("louder", 0) for s in player.rig["snapshots"])
    for name, y in zip(("heel", "toe"), ends, strict=True):
        lufs, peak = loudness.loudness(y if len(y) == 2 else y[0]), 20 * math.log10(np.abs(y).max())
        if not (lufs <= most and peak <= rigs.PEAK):
            yield f"at the {name} of the pedal it plays at {lufs:.1f} LUFS, peak {peak:+.1f} dBFS"


# TRLC-LINKS: REQ-SND-095
def sentences(rig):
    """What a rig says about itself, its snapshots, and its switches and the pedal beyond their names."""
    feet = [s["about"] for s in (*rig["switches"], rig["pedal"]) if s.get("do", "block") == "block"]
    return [rig["about"], *(s["about"] for s in rig["snapshots"]), *(s for s in feet if not s.startswith("The "))]


# TRLC-LINKS: REQ-SND-095
def unsaid(name, rig):
    """Sentences that nothing tests, and words that a promise quotes and the rig does not say."""
    said = [s.lower() for s in sentences(rig)]
    quotes = [words.lower() for words, _, _ in PROMISES[name]] + [w.lower() for k in ELSEWHERE.values() for w in k.get(name, ())]
    yield from (f"nothing tests {s!r}" for s in said if not any(q in s for q in quotes))
    yield from (f"does not say {q!r}" for q in quotes if not any(q in s for s in said))


# TRLC-LINKS: REQ-SND-095
def kept_without(name, rig, library):
    """The promises that hold even when what they rest on is taken away: they say nothing."""
    return [words for words, promise, taken in PROMISES[name] if not list(promise(Player(rig, library, taken)))]


# TRLC-LINKS: REQ-SND-095
def broken(name, rig, library):
    """What a rig promises and does not do."""
    player = Player(rig, library)
    x = let_go(np.array(library.phrases[rig["plays"]])[: 2 * FS], 3)  # an echo and a hall need the time
    yield from (*switches(player, x), *pedal(player, x))
    for words, promise, _ in PROMISES[name]:
        yield from (f"{words!r}: {fault}" for fault in promise(player))
