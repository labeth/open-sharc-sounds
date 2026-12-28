# SPDX-License-Identifier: GPL-3.0-or-later
# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
"""Whether the equalisers do what their knobs say: at the frequency, by the gain, with the width.

Each table entry is (control values, against which values, [(Hz, expected change in dB)])."""

import math

from rig import response, rms, sine

TOLERANCE = 0.8


# TRLC-LINKS: REQ-SND-826
def width(band, q):
    """Half of the gain in dB is reached at the frequencies that Q names."""
    side = 400 * (math.sqrt(1 + 1 / (4 * q * q)) - 1 / (2 * q))
    return {f"{band} Freq": 400, f"{band} Gain": 12, f"{band} Q": q}, {}, [(side, 6), (400, 12)]


# TRLC-LINKS: REQ-SND-826
def bells():
    for band, f, g in (
        (b, f, g)
        for b, fs in (("Mid 1", (150, 1200)), ("Mid 2", (600, 5000)))
        for f in fs
        for g in (-12, 12)
    ):
        yield (
            {f"{band} Freq": f, f"{band} Gain": g},
            {},
            [(f, g), (f / 8, 0), (min(f * 8, 20000), 0)],
        )


# TRLC-LINKS: REQ-SND-826
def parametric():
    yield from bells()
    yield from (width(band, q) for band in ("Mid 1", "Mid 2") for q in (0.7, 4))
    for f in (100, 400):
        yield {"Low Freq": f, "Low Gain": 12}, {}, [(f / 8, 12), (f, 6), (f * 8, 0)]
        yield {"Low Cut": f}, {}, [(f, -3), (f / 4, -24.1), (f * 8, 0)]
    for f in (1500, 5000):
        yield {"High Freq": f, "High Gain": 12}, {}, [(f / 8, 0), (f, 6), (min(20000, f * 6), 12)]
        yield {"High Cut": f}, {}, [(f, -3), (f / 8, 0)]


# TRLC-LINKS: REQ-SND-826
def cuts():
    wide = {"Low Cut": 20, "High Cut": 18000}
    for slope, falls in (("12 dB", 24.1), ("24 dB", 48.2)):
        for f in (100, 800):
            yield (
                {**wide, "Low Cut": f, "Slope": slope},
                {**wide, "Slope": slope},
                [(f, -3), (f / 4, -falls)],
            )
        yield (
            {**wide, "High Cut": 2000, "Slope": slope},
            {**wide, "Slope": slope},
            [(2000, -3), (250, 0)],
        )
    # Q rises from 0.541 to four times that, times the 1.307 of the second section.
    yield (
        {**wide, "Low Cut": 300, "Resonance": 10},
        {**wide, "Low Cut": 300},
        [(300, 12), (3000, 0)],
    )


# TRLC-LINKS: REQ-SND-826
def tilt():
    for pivot in (300, 2000):
        for t in (-10, 6):
            yield (
                {"Tilt": t, "Pivot": pivot},
                {},
                [(pivot, 0), (pivot / 12, -t), (min(20000, pivot * 12), t)],
            )


# TRLC-LINKS: REQ-SND-826
def console():
    middles = {"300 Hz": 300, "600 Hz": 600, "1.2 kHz": 1200, "2.4 kHz": 2400, "4.2 kHz": 4200, "6.5 kHz": 6500}
    for choice, f in middles.items():
        yield {"Middle": 12, "Mid Freq": choice}, {"Mid Freq": choice}, [(f, 12), (f / 12, 0)]
    for choice, f in (("40 Hz", 40), ("80 Hz", 80), ("160 Hz", 160), ("320 Hz", 320)):
        yield {"Low": 12, "Low Freq": choice}, {"Low Freq": choice}, [(f, 6), (f * 10, 0)]
    for choice, f in (("35 Hz", 35), ("75 Hz", 75), ("140 Hz", 140), ("250 Hz", 250)):
        yield {"High-Pass": choice}, {}, [(f, -3), (f / 2, -18.1), (f * 8, 0)]
    yield {"High": 12}, {}, [(500, 0), (9000, 9.3)]


# TRLC-LINKS: REQ-SND-826
def side(gain, q):
    """dB of a bell an octave under its centre."""
    a = 10 ** (gain / 20)
    k = 1 / (q * math.sqrt(a))
    return 20 * math.log10(abs((0.75 + 0.5j * k * a) / (0.75 + 0.5j * k)))


# TRLC-LINKS: REQ-SND-826
def passive():
    zero = {"Low Boost": 0, "Low Cut": 0, "High Boost": 0, "Drive": 0}
    for choice, f in (("3 kHz", 3000), ("4 kHz", 4000), ("5 kHz", 5000), ("8 kHz", 8000), ("12 kHz", 12000)):
        yield (
            {**zero, "High Boost": 10, "High Freq": choice, "Bandwidth": 0},
            zero,
            [(f, 15), (f / 12, 0)],
        )
    # The side of a bell of gain a and quality q at half its frequency; Bandwidth goes from 2.2 to 0.4.
    yield (
        {**zero, "High Boost": 10, "High Freq": "5 kHz", "Bandwidth": 10},
        zero,
        [(5000, 9), (2500, side(9, 0.4))],
    )
    yield {**zero, "High Boost": 10, "High Freq": "5 kHz", "Bandwidth": 0}, zero, [(2500, side(15, 2.2))]
    for choice, f in (("30 Hz", 85), ("60 Hz", 170), ("100 Hz", 280), ("150 Hz", 420)):
        yield {**zero, "Low Boost": 10, "Low Freq": choice}, zero, [(f * 2.11, 6.5), (f / 6, 12.6)]
    yield {**zero, "High Cut": 10}, zero, [(500, 0), (10000, -2.9)]


TABLES = {f.__name__: f for f in (parametric, cuts, tilt, console, passive)}


# TRLC-LINKS: REQ-SND-826
def table(rig):
    """The response at the named frequencies."""
    for values, against, points in TABLES[rig.sound.path.stem]():
        freqs = [f for f, _ in points]
        got = zip(response(rig, freqs, **values), response(rig, freqs, **against), strict=True)
        for (f, want), (a, b) in zip(points, got, strict=True):
            allowed = max(TOLERANCE, 0.08 * abs(want))
            yield (
                abs(a - b - want) <= allowed,
                f"{values} at {f:.0f} Hz: {a - b:.1f} dB, expected {want:g}",
            )


# TRLC-LINKS: REQ-SND-826
def dynamic(rig):
    """The two bands of the dynamic equaliser follow their frequency and their threshold."""
    cases = [
        (band, f, level, want)
        for band, f in (("Low", 100), ("Low", 600), ("High", 1500), ("High", 8000))
        for level, want in ((-55, 0), (-30, 6), (-5, 12))
    ]
    for band, f, level, want in cases:
        values = {
            "Low Gain": 0,
            "High Gain": 0,
            f"{band} Gain": 12,
            f"{band} Freq": f,
            f"{band} Thresh": -30,
        }
        got = rms(rig.play(sine(f, level), **values)) - rms(sine(f, level))
        yield (
            abs(got - want) < 1.2,
            f"{band} Freq {f} Hz at {level} dBFS: {got:.1f} dB, expected {want}",
        )


# TRLC-LINKS: REQ-SND-826
def errors(rig):
    name = rig.sound.path.stem
    test = dynamic if name == "dynamic" else table if name in TABLES else None
    return [text for holds, text in test(rig) if not holds] if test else []
