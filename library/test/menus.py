# SPDX-License-Identifier: GPL-3.0-or-later
# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
"""Every entry of every menu by its name: what a player expects of it. Every check yields (holds, what was
measured)."""

from rig import FS, bands_of, bloom, harmonic, peak, power, response, sine

MICS = ("Dynamic", "Ribbon", "Condenser", "Large Dyn", "Broadcast", "Measurement")


# TRLC-LINKS: REQ-SND-897
def microphones(rig):
    """Each microphone by name, by what its kind is known for against the measurement one."""
    bands = (70, 160), (380, 460), (2500, 3500), (4500, 6000), (9000, 11000)
    got = {m: bands_of(rig, bands, Mic=m, Distance=10) for m in MICS}
    low, box, bite, edge, air = ({m: got[m][k] - got["Measurement"][k] for m in MICS} for k in range(5))
    warm = {m: low[m] - box[m] for m in MICS if m != "Large Dyn"}
    scoop = {m: box[m] - (low[m] + bite[m]) / 2 for m in MICS}
    yield air["Ribbon"] < air["Condenser"] - 4, "a condenser has more air than a ribbon"
    yield max(warm, key=warm.get) == "Ribbon", "a ribbon has the most bass up close"
    yield max(MICS, key=lambda m: edge[m] - bite[m]) == "Dynamic", "a dynamic one has the most edge at 5 kHz"
    yield min(scoop, key=scoop.get) == "Large Dyn", "a large one scoops 420 Hz"
    yield bite["Broadcast"] > box["Broadcast"] + 0.5, "a broadcast one lifts 3 kHz"


# TRLC-LINKS: REQ-SND-897
def loudness(rig, level, **values):
    return power(rig.play(sine(220, level), **values)[FS // 2 :])


# TRLC-LINKS: REQ-SND-897
def second(rig, level, **values):
    """dB of the second harmonic."""
    return harmonic(rig.play(sine(220, level), **values), 220, 2)


# TRLC-LINKS: REQ-SND-897
def headroom(rig):
    low, high = (peak(rig.play(sine(220, 0), Boost=24, Headroom=v)[FS // 2 :]) for v in ("9 V", "18 V"))
    yield 5 < high - low < 7, f"18 V clips {high - low:.1f} dB over 9 V"


# TRLC-LINKS: REQ-SND-897
def clipping(rig):
    smooth, uneven = (second(rig, -20, Clipping=v) for v in ("Smooth", "Uneven"))
    yield uneven > smooth + 30, f"second harmonic: Smooth {smooth:.0f}, Uneven {uneven:.0f} dB"
    kept = [loudness(rig, -6, Clipping=v) for v in ("Smooth", "Uneven", "Open")]
    yield (
        kept[2] > kept[0] + 3 and kept[2] > kept[1] + 1,
        "Open is the loudest: " + ", ".join(f"{v:.1f}" for v in kept) + " dB",
    )


# TRLC-LINKS: REQ-SND-897
def hollowed(rig):
    dip = {}
    for v in ("Hollow", "Full"):
        a, b, c = response(rig, [300, 1000, 3300], Tone=v, Fuzz=0, size=1e-5)
        dip[v] = b - (a + c) / 2
    yield (
        dip["Hollow"] < dip["Full"] - 12,
        f"1 kHz against its sides: Hollow {dip['Hollow']:.0f}, Full {dip['Full']:.0f} dB",
    )


# TRLC-LINKS: REQ-SND-897
def transistors(rig):
    gain, bright = {}, {}
    for v in ("Germanium", "Silicon"):
        low, high = response(rig, [500, 9000], Transistor=v, size=1e-5)
        gain[v], bright[v] = low, high - low
    more = gain["Silicon"] - gain["Germanium"]
    yield 4 < more < 7, f"Silicon has {more:.1f} dB more gain"
    yield bright["Silicon"] > bright["Germanium"] + 2, "Silicon is brighter"


# TRLC-LINKS: REQ-SND-897
def diodes(rig):
    if "Light" in dict(rig.controls["Diodes"].choices):
        open_up = [loudness(rig, -6, Diodes=v) - loudness(rig, -50, Diodes=v) for v in ("Silicon", "Light")]
        yield open_up[1] > open_up[0] + 5, f"Light has {open_up[1] - open_up[0]:.1f} dB more range than Silicon"
        got = [second(rig, -20, Diodes=v) for v in ("Silicon", "Light", "Uneven")]
        yield (
            got[2] > max(got[:2]) + 20,
            "only Uneven has a second harmonic: " + ", ".join(f"{v:.0f}" for v in got) + " dB",
        )
    else:
        # Their limits are 0.35 and 0.6: a loud note keeps 4.7 dB more against a soft one.
        kept = [loudness(rig, 0, Diodes=v) - loudness(rig, -60, Diodes=v) for v in ("Germanium", "Silicon")]
        yield 3 < kept[1] - kept[0] < 6, f"Silicon clips {kept[1] - kept[0]:.1f} dB later than Germanium"


# TRLC-LINKS: REQ-SND-897
def ordered(rig):
    """The last stage sets the level, and B has the higher limit and the full bass."""
    a, b = (loudness(rig, -20, Order=v, **{"Drive A": 0, "Drive B": 10}) for v in ("A into B", "B into A"))
    yield 4 < a - b < 10, f"with all gain in B, A into B is {a - b:.1f} dB louder than B into A"


# TRLC-LINKS: REQ-SND-897
def middles(rig):
    for name, f in (("180 Hz", 180), ("360 Hz", 360), ("720 Hz", 720), ("1.4 kHz", 1440), ("2.9 kHz", 2880)):
        values = {"Gain": 0, "Mid Freq": name}
        up, down = (response(rig, [f / 3, f, f * 3], size=1e-4, Middle=v, **values) for v in (10, 0))
        a, b, c = (x - y for x, y in zip(up, down, strict=True))
        yield b > max(a, c) + 6, f"Mid Freq {name} moves {f} Hz by {b:.0f} dB, its sides by {a:.0f} and {c:.0f}"


# TRLC-LINKS: REQ-SND-897
def supplies(rig):
    """How far the first 6 ms of a loud note stand over the rest."""
    soft, stiff = (bloom(rig, Supply=v, Master=10) for v in ("Soft", "Stiff"))
    yield soft > stiff + 1, f"the pick stands out by {soft:.1f} dB with Soft, {stiff:.1f} with Stiff"


# TRLC-LINKS: REQ-SND-897
def modes(rig):
    lead, crunch = (response(rig, [800], Mode=v, size=1e-6)[0] for v in ("Lead", "Crunch"))
    yield 8 < lead - crunch < 13, f"Lead has {lead - crunch:.1f} dB more gain than Crunch"


MENUS = {
    ("cleanboost", "Headroom"): headroom,
    ("clear", "Clipping"): clipping,
    ("dual", "Order"): ordered,
    ("hollow", "Tone"): hollowed,
    ("roundfuzz", "Transistor"): transistors,
    ("slew", "Diodes"): diodes,
    ("vintage", "Diodes"): diodes,
    ("basslarge", "Mid Freq"): middles,
    ("loose", "Supply"): supplies,
    ("precise", "Mode"): modes,
}
# Menus whose entries another test takes by their names.
ELSEWHERE = {
    ("sustain", "Voicing"), ("fet", "Ratio"), ("opto", "Mode"), ("valvecomp", "Time"), ("console", "Mid Freq"),
    ("console", "Low Freq"), ("console", "High-Pass"), ("cuts", "Slope"), ("passive", "Low Freq"),
    ("passive", "High Freq"),
}  # fmt: skip


# TRLC-LINKS: REQ-SND-897
def every(rig):
    """Every entry of every menu does what its name says."""
    name = rig.sound.path.stem
    for c in rig.sound.controls:
        if not c.choices or (name, c.label) in ELSEWHERE:
            continue
        test = microphones if c.label == "Mic" else MENUS.get((name, c.label))
        if test is None:
            yield False, f"no test takes the entries of {c.label} by their names"
        else:
            yield from ((ok, f"{c.label}: {text}") for ok, text in test(rig))
