# SPDX-License-Identifier: GPL-3.0-or-later
# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
"""What makes each sound itself, at its default setting and in every preset.

The claims come from the circuit or the loudspeaker a sound is about, not from what it measured. A claim
that a preset is meant to break names that preset. Harmonics: h(touch, n) with touch 0 soft, 1 played,
2 hard. An even harmonic needs an asymmetric stage: below SYMMETRIC there is none."""

SYMMETRIC, EVEN = -90, -48


# TRLC-LINKS: REQ-SND-824
def limits(within):
    """(least, most); a single number is the least."""
    return within if isinstance(within, tuple) else (within, 99)


# TRLC-LINKS: REQ-SND-824
def over(band, against, within):
    """The band (low, high) stands so many dB over the other one."""
    least, most = limits(within)
    return (
        f"{band} Hz over {against} Hz by {least} to {most} dB",
        lambda v: least <= v.band(*band) - v.band(*against) <= most,
    )


# TRLC-LINKS: REQ-SND-824
def peak(place, among):
    """The strongest third octave of `among` is in `place`."""
    return (
        f"strongest from {place[0]} to {place[1]} Hz",
        lambda v: place[0] * 0.89 <= v.peak(*among) <= place[1] * 1.12,
    )


# TRLC-LINKS: REQ-SND-824
def even(least=EVEN, touch=1):
    return (f"second harmonic over {least} dB", lambda v: v.harmonic(touch, 2) > least)


# TRLC-LINKS: REQ-SND-824
def symmetric():
    return ("no even harmonics", lambda v: v.harmonic(1, 2) < SYMMETRIC)


# TRLC-LINKS: REQ-SND-824
def dirt(within, touch=1):
    """The strongest of the harmonics 2 to 6, against the fundamental."""
    return (
        f"strongest harmonic {within[0]} to {within[1]} dB",
        lambda v: within[0] <= v.distortion(touch) <= within[1],
    )


# TRLC-LINKS: REQ-SND-824
def rise(levels, within):
    """How far the output rises while the input goes from one level to the other."""
    return (
        f"{levels[0]} to {levels[1]} dBFS in gives {within[0]} to {within[1]} dB",
        lambda v: within[0] <= v.rise(*levels) <= within[1],
    )


# TRLC-LINKS: REQ-SND-824
def thirds(touch, within):
    """Harmonic 3 against harmonic 2."""
    least, most = limits(within)
    return (
        f"third over second harmonic by {least} to {most} dB",
        lambda v: least <= v.harmonic(touch, 3) - v.harmonic(touch, 2) <= most,
    )


CLAIMS = {
    # drives
    "attack": [
        (over((800, 2000), (50, 125), 3), {"Low Attack"}),
        (even(-30), ()),
        (rise((-20, 0), (-2, 4)), ()),
        (over((630, 1000), (2000, 2500), 1.5), ()),
    ],
    "bassdi": [(over((3150, 5000), (400, 800), 3), {"Round Soul"}), (even(-60), ())],
    "bassdrive": [(over((630, 1600), (40, 80), 3), {"Under the Radar"}), (even(), ())],
    "bassfuzz": [
        (over((80, 200), (5000, 8000), 20), ()),
        (over((80, 125), (25, 32), 6), ()),
        (dirt((-22, -8)), {"Hint of Hair"}),
    ],
    "buzz": [
        (peak((800, 1250), (400, 4000)), ()),
        (over((80, 100), (300, 400), -2), {"Low Tuned", "Controlled Buzz"}),
        (rise((-20, 0), (-2, 2)), ()),
        (even(-60), ()),
        (over((1000, 1250), (300, 400), 9), {"Controlled Buzz", "Rounded Buzz"}),
    ],
    "cleanboost": [
        (dirt((-200, -50)), {"Solo Lift", "Bright Push", "Fat Push"}),
        (rise((-60, -30), (29.5, 30.5)), ()),
    ],
    "clear": [
        (over((400, 1000), (80, 125), (-2, 6)), ()),
        (rise((-50, -30), (14, 21)), {"Stacked Gain"}),
    ],
    "dual": [(over((500, 1000), (40, 80), 9), ()), (symmetric(), ())],
    "gated": [(thirds(1, 10), ()), (rise((-20, 0), (-2, 3)), ())],
    "blend": [
        (symmetric(), ()),
        (over((500, 1250), (40, 80), 4), {"Clean Boost"}),
        (rise((-40, 0), (20, 41)), {"Full Clip", "Mid Push"}),
    ],
    "middle": [
        (dirt((-70, -30), 0), ()),
        (rise((-10, 0), (2.5, 6)), ()),
        (over((500, 1000), (50, 100), 8), {"Full Range"}),
        (symmetric(), ()),
        (over((630, 1000), (4000, 6300), 1), {"Amp Tightener"}),
        # The capacitor across the gain resistor cuts the treble only where the gain is high.
        (over((800, 1250), (10000, 12500), 12.5), {"default", "Blues Edge", "Amp Tightener"}),
    ],
    "hollow": [
        (over((100, 200), (800, 1000), 8), {"Thick Growl", "Ring Octave"}),
        (even(-30, 0), ()),
        (over((100, 200), (2000, 4000), 40), ()),
        (over((160, 250), (25, 50), -11), ()),
    ],
    "inverter": [
        (thirds(1, 15), {"Clean Grit"}),
        (even(-60, 2), ()),
        (over((100, 800), (5000, 8000), 3), ()),
        (over((400, 1000), (40, 50), 6), ()),
    ],
    "ironpre": [
        (even(-70), ()), (dirt((-90, -18)), ()), (over((100, 5000), (25, 32), 0), ()),
        (over((63, 80), (400, 1000), 1), ()),
    ],
    "notch": [
        (even(-60), ()),
        (over((800, 2500), (40, 63), 3), {"Warm Drive"}),
        (rise((-20, 0), (-1, 6)), ()),
    ],
    "octave": [
        (over((100, 800), (5000, 10000), 4), ()),
        (even(13), {"Half and Half", "Plain Fuzz"}),
    ],
    "sweepmetal": [
        (symmetric(), ()),
        (peak((630, 1250), (400, 2000)), {"Scooped Thrash", "Low Growl"}),
        (over((100, 125), (25, 32), 15.5), {"Low Growl"}),
        (over((100, 125), (315, 400), -4), {"Tight Rhythm"}),
        (over((3150, 4000), (10000, 12500), 14), ()),
        (rise((-20, 0), (-2, 2)), ()),
    ],
    "roundfuzz": [
        (even(-30), ()),
        (over((200, 1000), (4000, 6300), (-2, 8)), ()),
        (rise((-20, 0), (-2, 6)), ()),
        (over((800, 1250), (10000, 12500), 9), {"Silicon Sting"}),
    ],
    "slew": [
        (over((1000, 1600), (80, 125), 5), ()),
        (rise((-20, 0), (-1, 0.5)), {"Low Gain Drive"}),
    ],
    "stackbox": [(even(-60), ()), (over((100, 125), (250, 400), -1), {"Mid Lead"})],
    "sustain": [
        (symmetric(), ()),
        (rise((-20, 0), (-1, 3)), ()),
        (over((160, 315), (6300, 8000), 3), {"Cuts the Mix"}),
    ],
    "tight": [
        (over((800, 2000), (40, 63), 8), {"Loose Doom"}),
        (rise((-20, 0), (-2, 2)), ()),
        (even(-45), ()),
        (over((1000, 2000), (10000, 12500), 12), ()),
    ],
    "treblebooster": [
        (over((2000, 4000), (80, 160), 12), {"Full Range"}),
        (even(-45), {"Classic Treble"}),
    ],
    "valvedrive": [
        (even(-45), {"Clean Warmth"}),
        # the bias of its second stage, as its name says
        (even(-24), {"Clean Warmth", "Cold Splutter", "Warm Valve", "default"}),
        (rise((-60, -40), (17, 21)), ()),
        (over((800, 1250), (10000, 10000), 15), ()),
        (over((100, 125), (32, 40), 5), ()),
        (over((250, 400), (1000, 1250), 2.5), ()),
    ],
    "vintage": [(symmetric(), ()), (over((400, 2000), (32, 40), 3), {"Soft Grit"})],
    # amplifiers
    "acoustic": [
        (dirt((-200, -60)), ()),
        (rise((-60, 0), (58, 61)), ()),
        (over((80, 160), (25, 32), 7), ()),
    ],
    "loose": [
        (over((80, 125), (400, 630), 1), {"Tight with Boost"}),
        (rise((-20, 0), (-1, 2)), ()),
        (even(-30), ()),
    ],
    "basssmall": [(over((100, 1000), (6300, 10000), 6), {"Clear Fingers"}), (even(-60), ())],
    "bassgrowl": [(thirds(2, 8), {"Contoured Slap"}), (even(-75), ())],
    "bassmodern": [(dirt((-90, -35)), {"Modern Rock"}), (even(-75), ())],
    "basslarge": [
        (even(-60), {"Deep Reggae"}),
        (even(-30), {"default", "Deep Reggae", "Pick Attack"}),
        (over((63, 250), (8000, 12500), 7), {"Pick Attack"}),
        (over((400, 1000), (8000, 8000), 6), {"Deep Reggae", "Pick Attack"}),
        (over((32, 50), (400, 1000), -4), {"Driven Growl"}),
    ],
    "smoothlead": [
        (over((2500, 4000), (200, 500), 4), {"Vocal Mids"}),
        (over((100, 2000), (25, 40), 7), ()),
        (even(-60), {"Fusion Clean", "Dynamic Edge"}),
    ],
    "opencrunch": [
        (over((2000, 4000), (400, 630), 2), {"Rolled-Off Clean"}),
        (rise((-20, 0), (-1, 9)), {"Rolled-Off Clean"}),
        (even(-40), {"Rolled-Off Clean"}),
    ],
    "barking": [
        (over((2000, 4000), (400, 630), 3), ()),
        (rise((-20, 0), (-1, 4)), ()),
        (even(-45), ()),
        (over((125, 200), (40, 50), 7.2), ()),
    ],
    "focused": [(over((1600, 3150), (40, 63), 8), {"Scooped Curve"}), (even(-40), {"Flat Crunch"})],
    "cheap": [
        (over((200, 1000), (40, 63), 12), ()),
        (even(-30), ()),
        (over((200, 1000), (400, 800), (-2, 2)), ()),
    ],
    "chime": [
        (over((2000, 4000), (400, 630), 6), ()),
        (even(-50), {"Jangle"}),
        (over((1600, 4000), (40, 63), 6), ()),
    ],
    "chimesmall": [
        (over((1000, 2500), (40, 63), 5), ()),
        (even(-40), {"Sparkle Clean"}),
        (over((125, 250), (25, 32), 25.4), ()),
        (over((2500, 2500), (200, 500), 4), ()),
        (over((2000, 3150), (12500, 16000), 15.6), ()),
    ],
    "cleanlarge": [
        (over((80, 125), (315, 500), 3), ()),
        (over((3150, 5000), (315, 500), 9), {"Warm Jazz"}),
        (dirt((-90, -30)), {"Pushed Combo"}),
    ],
    "thick": [
        (over((100, 250), (40, 50), 3), ()),
        (even(-30), {"Warm Clean"}),
        (over((125, 500), (6300, 10000), -3), ()),
    ],
    "precise": [
        (rise((-20, 0), (-1, 2)), {"Dry Crunch"}),
        (even(-35), ()),
        (over((200, 500), (40, 50), 8), ()),
    ],
    "loudclean": [
        (over((3150, 5000), (315, 500), 5), ()),
        (rise((-60, -30), (28, 31)), {"Pushed Hard"}),
        (even(-70), ()),
    ],
    "vocal": [
        (rise((-20, 0), (-1, 2)), {"Light Crunch"}),
        (even(-32), {"Light Crunch"}),
        (over((2000, 4000), (400, 630), 2), ()),
    ],
    "transistor": [
        (symmetric(), ()),
        (over((80, 125), (315, 500), (-4, 4)), {"Flat Pedal Platform"}),
        (rise((-60, -30), (29, 31)), {"Cold Distortion"}),
    ],
    "percussive": [
        (rise((-20, 0), (-1, 2)), {"Open Chords"}),
        (over((800, 2000), (40, 63), 10), ()),
        (over((2000, 3150), (400, 630), 0), ()),
    ],
    "transistormetal": [
        (over((80, 125), (400, 630), 3), {"Filled Middle"}),
        (over((2000, 3150), (400, 630), 6), {"Filled Middle"}),
        (rise((-20, 0), (-1, 3)), ()),
    ],
    "touch": [
        (even(-35), {"Rolled Back"}),
        (rise((-20, 0), (-1, 7)), {"Rolled Back"}),
        (over((3150, 5000), (400, 800), 1), ()),
    ],
    "rawlarge": [
        (over((80, 160), (315, 630), 1), ()),
        (even(-40), {"Warm and Clean"}),
        (over((100, 160), (25, 25), 19.5), ()),
        (over((200, 250), (630, 1000), 5.5), ()),
        (over((2500, 4000), (16000, 16000), 2), ()),
    ],
    "rawsmall": [
        (over((63, 80), (25, 32), 11), ()),
        (even(-32), ()),
        (over((125, 500), (30, 40), 5), ()),
        (over((630, 1000), (160, 315), 0.6), ()),
        (over((100, 160), (25, 25), 18.8), ()),
    ],
    "capture": [(over((100, 800), (1000, 5000), (-8, 8)), ()), (dirt((-200, -120)), ())],
    # cabinets: where the box and the cone put their peaks, and where the top ends
    "b115": [(peak((50, 100), (25, 400)), ()), (over((500, 1600), (5000, 6300), 12), ())],
    "b118": [(peak((40, 80), (25, 400)), ()), (over((63, 160), (2500, 3150), 9), ())],
    "b212": [(peak((63, 125), (25, 400)), ()), (over((800, 1600), (5000, 6300), 8), ())],
    "b410": [(over((8000, 10000), (12500, 16000), 3), ()), (peak((80, 125), (25, 400)), ())],
    "b810": [
        (peak((80, 125), (25, 400)), ()),
        (over((1600, 2500), (315, 630), 4), ()),
        (over((80, 125), (32, 40), 12), ()),
    ],
    "fullrange": [
        (over((63, 250), (1000, 4000), (-8, 9)), ()),
        (over((6300, 10000), (1000, 4000), (-10, 4)), ()),
    ],
    "g110small": [(peak((160, 250), (25, 400)), ()), (over((160, 250), (80, 100), 7), ())],
    "g112alnico": [
        (peak((3150, 5000), (1000, 8000)), ()),
        (over((125, 250), (50, 63), 7), ()),
    ],
    "g112open": [(peak((2500, 5000), (1000, 8000)), ()), (over((125, 250), (50, 63), 8), ())],
    "g112nasal": [(over((125, 250), (80, 100), 5), ()), (over((1000, 2000), (6300, 8000), 8), ())],
    "g115field": [(over((100, 200), (40, 50), 9), ()), (over((100, 250), (630, 1600), 5), ())],
    "g18pocket": [(peak((160, 315), (25, 500)), ()), (over((160, 315), (63, 80), 12), ())],
    "g212alnico": [
        (peak((2500, 5000), (1600, 8000)), ()),
        (over((100, 200), (50, 63), 4), ()),
    ],
    "g212closed": [(peak((80, 125), (25, 400)), ()), (peak((1600, 4000), (1000, 8000)), ())],
    "g212stiff": [
        (over((8000, 10000), (12500, 16000), 12), ()),
        (over((100, 200), (50, 63), 4), ()),
    ],
    "g410open": [(peak((2000, 4000), (1000, 8000)), ()), (over((100, 200), (400, 630), 3), ())],
    "g412woody": [(peak((80, 125), (25, 400)), ()), (over((1000, 1600), (400, 500), 3.5), ())],
    "g412lead": [
        (over((100, 160), (40, 50), 11), ()),
        (over((800, 1600), (400, 500), 3), ()),
        (over((800, 1600), (5000, 6300), 6), ()),
    ],
    "g412over": [(peak((80, 100), (25, 400)), ()), (over((1600, 2500), (500, 1000), 5), ())],
    "g412clear": [(peak((80, 125), (25, 400)), ()), (over((2000, 4000), (630, 1000), 5), ())],
    "g412forward": [
        (peak((2000, 3150), (1000, 8000)), ()),
        (over((2000, 2500), (800, 1000), 7), ()),
    ],
    "radio": [(over((500, 2500), (125, 160), 12), ()), (over((500, 2500), (8000, 10000), 8), ())],
    "ircab": [
        (over((100, 160), (25, 32), 5), {"Half Direct"}),
        (over((500, 2500), (12500, 16000), 5), {"Half Direct"}),
    ],
}


# TRLC-LINKS: REQ-SND-824
def errors(sound, voices):
    """The claims that do not hold; a sound of these classes without one is an error."""
    claims = CLAIMS.get(sound.path.stem)
    if sound.path.parent.name == "cab" and sound.path.suffix == ".dsp":
        voices = voices[:1]  # the presets place the microphone; the box and the cone stay the same
    if sound.path.parent.name not in ("drive", "amp", "cab"):
        return []
    if not claims:
        return ["has no identity in identity.py"]
    return [
        f"{v.name}: not {text}"
        for (text, holds), but in claims
        for v in voices
        if v.preset not in but and not holds(v)
    ]
