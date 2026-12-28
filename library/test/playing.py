# SPDX-License-Identifier: GPL-3.0-or-later
# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
"""What a player hears while playing: notes instead of impulses, the controls where they fold the most, and
the parts inside a sound.

Every check yields (holds, what was measured)."""

import math

import measures
import menus
from rig import FS, at, bands_of, envelope, harmonic, plucks, power, response, sine

# ---- aliasing ----
# Controls that add gain or treble: all of them up is the worst case for folded overtones.
HOT = (
    "Drive", "Drive A", "Drive B", "Gain", "Volume", "Fuzz", "Distortion", "Sustain", "Attack", "Boost", "Squash",
    "Grind", "OD Level", "Master", "Treble", "Tone", "Tone A", "Tone B", "High", "Presence", "Bright", "Bright Cap",
)  # fmt: skip
# dB of everything between the harmonics under 12 kHz, against the note. The hiss and hum of a real amplifier
# with its gain up are 50 to 55 dB under the note, and a cabinet lets nothing through above 12 kHz.
FOLDED = -55


# TRLC-LINKS: REQ-SND-891
def hot(rig):
    values = {name: rig.controls[name].hi for name in HOT if name in rig.controls}
    gate = rig.controls.get("Gate")
    return values | ({"Gate": gate.lo} if gate and gate.meta.get("unit") == "dB" else {})


# TRLC-LINKS: REQ-SND-891
def folding(rig):
    got = rig.measured("folds", hot(rig))[0]
    for notes in ("one", "two"):
        yield (
            got[notes] < FOLDED,
            f"{notes} high note(s) with all gain and treble: {got[notes]:.0f} dB between the harmonics",
        )


# ---- tone controls behind distortion ----
# Hz of the band a control is for, and the least it must move while a guitar plays: a step a player hears at once.
TONES = {
    "Bass": ((60, 160), 2),
    "Middle": ((400, 1000), 2),
    "Treble": ((2500, 8000), 4),
    "Presence": ((2500, 8000), 2),
}


# In front of the gain, as their tooltips say: they change how a note distorts.
BEFORE = {("focused", "Bass"), ("smoothlead", "Bass")}


# TRLC-LINKS: REQ-SND-896
def played(rig, *settings):
    return [measures.Played(row) for row in rig.measured("played", *settings)]


# TRLC-LINKS: REQ-SND-896
def turning(rig):
    """The tone controls of an amplifier change the balance of what is played, not only a test impulse."""
    for name, (band, least) in TONES.items():
        control = rig.controls.get(name)
        if control and control.lo == 0 and (rig.sound.path.stem, name) not in BEFORE:
            low, high = played(rig, {name: control.lo}, {name: control.hi})
            got = high.share(*band) - low.share(*band)
            yield got > least, f"{name} from 0 to 10 moves {band} Hz by {got:.1f} dB while playing"


# TRLC-LINKS: REQ-SND-897
def biased(rig):
    """A colder output stage has more edge at every step of the control."""
    dirt = []
    for v in (0, 5, 10):
        y = rig.play(sine(220, -45), Gain=0, Bias=v)
        dirt.append(max(harmonic(y, 220, k) for k in (3, 5, 7)))
    steps = [b - a for a, b in zip(dirt, dirt[1:], strict=False)]
    yield min(steps) > 3, "Bias 0, 5, 10: odd harmonics at " + ", ".join(f"{v:.0f}" for v in dirt) + " dB"


# ---- every sound ----
# ms until a sound answers; one that looks ahead and one that fades in take longer.
ANSWER, AHEAD = 1.5, {"limiter": 6, "swell": 60}
BURST = 6  # dB over the levels before and after
# dB that a cabinet may rise again after a dip over 5 kHz. The boxes that were heard as hollow had 6.5 to 16,
# the most uneven of those that were found natural has 4.4: the limit lies between.
HOLE = 6


# TRLC-LINKS: REQ-SND-891
def prompt(rig):
    """A note comes out at once: latency is felt under the fingers."""
    y = rig.play([0.0] * FS + sine(1000, -12)[: FS // 10])[FS:]
    top = max(map(abs, y))
    at_ms = next((i for i, v in enumerate(y) if abs(v) > top / 10), len(y)) / 48
    yield at_ms <= AHEAD.get(rig.sound.path.stem, ANSWER), f"answers after {at_ms:.1f} ms"


# TRLC-LINKS: REQ-SND-890
def calm(rig):
    """A fast full turn of any control (20 ms, as the engine ramps it) makes no burst over both its ends."""
    x, up, down = sine(330, -34) * 2, FS * 5 // 10 // 32 * 32, FS * 12 // 10 // 32 * 32
    for c in rig.sound.controls:
        if c.choices or c.switch or "resource" in c.meta:
            continue
        ends = [(up, c.lo, c.hi), (down, c.hi, c.lo)]
        moves = [(start + 32 * k, {c.label: a + (b - a) * (k + 1) / 30}) for start, a, b in ends for k in range(30)]
        y = rig.moved(x, moves, **{c.label: c.lo})
        level = [power(y[i : i + 480]) for i in range(0, len(y) - 479, 480)]
        for turn in (up // 480, down // 480):
            rise = max(level[turn : turn + 45]) - max(level[turn - 5], level[turn + 60])
            yield rise < BURST, f"a fast turn of {c.label} makes a burst of {rise:+.0f} dB"


# ---- parts inside a sound ----
# TRLC-LINKS: REQ-SND-810
def octave(rig):
    """At the default the octave leads on plucked notes over the whole neck."""
    for f in (110, 165, 220, 330, 440, 660):
        y = rig.play(plucks((f,), 0.5, -12))[FS // 10 : FS * 7 // 20]
        lift = 20 * math.log10(at(y, 2 * f) / at(y, f))
        yield lift > 0, f"the octave of {f} Hz is {lift:.0f} dB over the note"


# TRLC-LINKS: REQ-SND-810
def blocked(rig):
    """After a hard pick the biased-off valve lets a soft note recover slowly."""
    soft, hard = sine(110, -40), sine(110, -6)[: FS // 5]
    y = rig.play(soft[: FS // 2] + hard + soft)[FS * 7 // 10 :]
    cell = FS // 55
    level = [power(y[i * cell : (i + 1) * cell]) for i in range(40)]
    end = level[-1]
    dip = max(abs(v - end) for v in level[1:4])
    yield dip > 3, f"a soft note after a hard one is {dip:.1f} dB off"
    late = max(abs(v - end) for v in level[17:])
    yield late < 1, f"300 ms later it is {late:.1f} dB off"


# TRLC-LINKS: REQ-SND-818
def gated(rig):
    """The gate inside a sound: opens at once, closes fast, and keeps a gap between opening and closing."""
    f, th = 1000, -40
    quiet, loud = sine(f, -75), sine(f, -20)
    y = envelope(rig.play(quiet[: FS // 4] + loud[: FS // 4], Gate=th))
    opened = next(i for i, v in enumerate(y[250:]) if v > y[-1] - 3)
    yield opened <= 2, f"opens {opened} ms after the pick"
    y = envelope(rig.play(loud[: FS // 4] + sine(f, -60)[: FS // 2], Gate=th))
    closed = next((i for i, v in enumerate(y[250:]) if v < y[200] - 40), 999)
    yield 40 <= closed <= 250, f"closes {closed} ms after the note"
    # Under the threshold by less than the gap: open if it was open, closed if it was closed.
    between = sine(f, th - 3)
    held = envelope(rig.play(loud[: FS // 4] + between, Gate=th))[-1]
    shut = envelope(rig.play(quiet[: FS // 4] + between, Gate=th))[-1]
    yield held > shut + 30, f"3 dB under the threshold: {held:.0f} dB once open, {shut:.0f} dB once closed"


# ---- cabinets ----
BRIGHT, BASS_BOXES, SMALL = ("fullrange",), ("b115", "b118", "b212", "b410", "b810"), ("radio",)


# TRLC-LINKS: REQ-SND-893
def approach(rig):
    """The closer the microphone, the more bass against the middle, from 30 cm down to 1."""
    tilt = []
    for d in (1, 2, 4, 10, 30):
        low, middle = bands_of(rig, ((70, 160), (400, 2500)), Mic="Dynamic", Distance=d)
        tilt.append(low - middle)
    ordered = all(b < a + 0.3 for a, b in zip(tilt, tilt[1:], strict=False))
    yield ordered, "bass at 1, 2, 4, 10, 30 cm: " + ", ".join(f"{v:.1f}" for v in tilt) + " dB"
    yield tilt[0] - tilt[-1] > 3, f"from 30 to 1 cm the bass gains {tilt[0] - tilt[-1]:.1f} dB"


# TRLC-LINKS: REQ-SND-892
def top(rig):
    """The top of a guitar speaker falls steeply but does not vanish."""
    if rig.sound.path.stem in BRIGHT + BASS_BOXES + SMALL:
        return
    middle, edge, high = bands_of(rig, ((500, 3150), (4500, 7000), (9000, 11200)))
    yield edge - middle > -12, f"4.5 to 7 kHz is at {edge - middle:.0f} dB"
    yield -35 < high - middle < -10, f"10 kHz is at {high - middle:.0f} dB"


# TRLC-LINKS: REQ-SND-892
def holes(rig):
    """No narrow hole over 5 kHz: a cone that breaks up is uneven there, but one deep notch sounds hollow."""
    freqs = [5000 * 2 ** (i / 48) for i in range(-2, 63)]
    power_of = [10 ** (v / 10) for v in response(rig, freqs)]
    got = [10 * math.log10(sum(power_of[i : i + 5]) / 5) for i in range(0, len(freqs) - 4, 4)]  # 1/12 octaves
    rise = max(b - min(got[: k + 1]) for k, b in enumerate(got))
    yield rise < HOLE, f"over 5 kHz the response rises again by {rise:.1f} dB"


# TRLC-LINKS: REQ-SND-892
def flat(rig):
    """The full-range monitor is flat."""
    got = response(rig, [100 * 2 ** (i / 6) for i in range(37)])
    middle = sorted(got)[len(got) // 2]
    worst = max((g - middle for g in got), key=abs)
    yield abs(worst) < 3, f"100 Hz to 6.4 kHz stays within {abs(worst):.1f} dB"


# TRLC-LINKS: REQ-SND-891, REQ-SND-892, REQ-SND-893, REQ-SND-896, REQ-SND-897
def tests(rig):
    path = rig.sound.path
    if path.suffix != ".dsp":
        return []
    chosen = {"drive": [folding], "amp": [folding, turning], "cab": [approach, top, holes]}.get(path.parent.name, [])
    if "Bias" in rig.controls and path.parent.name == "amp":
        chosen = [*chosen, biased]
    if path.stem == "fullrange":
        chosen = [top, holes, flat]
    return [*chosen, menus.every, prompt, calm]


# TRLC-LINKS: REQ-SND-891
def errors(rig):
    return [text for test in tests(rig) for holds, text in test(rig) if not holds]
