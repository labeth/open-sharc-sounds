# SPDX-License-Identifier: GPL-3.0-or-later
# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
"""What the description and the tooltips of a drive, an amplifier or a cabinet say beyond its response, its
harmonics and the direction of its controls: how it answers the touch and the pick, on which side of the distortion a
control lies, and how it differs from the sound it is compared with.

The limits come from the words, before anything was measured. Every check yields (holds, what was measured)."""

import math
import re
import tempfile
from pathlib import Path

import playing
import sounds
from rig import FS, Rig, at, bands_of, bloom, harmonic, harmonics, plucks, response, rms, sine

TIGHT = 20  # ms: what is over by then is heard as part of the attack, and not as a note of the box
MOVED, KEPT = 3, 1  # dB: least that a control in front of the distortion differs, most that one behind it does


# TRLC-LINKS: REQ-SND-142
def awake(rig):
    """The settings that keep a gate open."""
    gate = rig.controls.get("Gate")
    return {"Gate": gate.lo} if gate and gate.meta.get("unit") == "dB" else {}


# ---- controls ----
# TRLC-LINKS: REQ-SND-142
def shown(rig):
    """Every control that the source of a sound writes is there: Faust drops one that nothing uses."""
    text, shared = rig.sound.path.read_text(), (sounds.LIB / "lib/guitar.lib").read_text()
    for part in ("cabinet", r"\w+Knob"):
        for name in set(re.findall(rf"\b({part})\(", text)):
            text += re.search(rf"^{name}\(.*?^(?=\S.*=|//|$)", shared, re.MULTILINE | re.DOTALL)[0]
    labels = re.findall(r'(?:slider|nentry|checkbox|button)\("\[[^\]]+\]([^\["]+)\[', text)
    missing = sorted(set(labels) - set(rig.controls))
    yield bool(labels) and not missing, f"without a control: {', '.join(missing)}"


# TRLC-LINKS: REQ-SND-142
def second_order(rig):
    """Low Cut and High Cut of a cabinet take 24 dB off what is two octaves beyond them: 12 dB per octave."""
    for label, open_at, shut_at, f in (("Low Cut", 20, 400, 100), ("High Cut", 20000, 2000, 8000)):
        whole, cut = (response(rig, (f,), size=1e-5, **{label: v})[0] for v in (open_at, shut_at))
        yield 20 < whole - cut < 28, f"{label} at {shut_at} Hz takes {whole - cut:.1f} dB off {f} Hz, not 24"


# TRLC-LINKS: REQ-SND-142
def gains(rig, label, tone):
    """dB that a control moves the frequency of a tone (Hz, dBFS) when it is played, and when it is the third harmonic
    of what is played."""
    (f, level), control, got = tone, rig.controls[label], []
    for played, part in ((f, 1), (f / 3, 3)):
        low, high = (at(rig.play(sine(played, level), **(awake(rig) | {label: v}))[FS // 2 :], part * played)
                     for v in (control.lo, control.hi))
        got.append(20 * math.log10((high + 1e-9) / (low + 1e-9)))
    return got


# TRLC-LINKS: REQ-SND-142
def behind(label, f):
    """A control behind the distortion treats a frequency alike, whether it was played or came from the distortion."""

    # TRLC-LINKS: REQ-SND-142
    def check(rig):
        played, made = gains(rig, label, (f, -20))
        yield abs(played - made) < KEPT, (
            f"{label} is behind the distortion: it moves {f} Hz by {played:.1f} dB, as a third harmonic by {made:.1f}")
        yield abs(played) > MOVED, f"{label} moves {f} Hz by {played:.1f} dB"

    return check


# TRLC-LINKS: REQ-SND-142
def before(label, f):
    """A control in front of the distortion changes what is distorted, so it treats the two differently."""

    # TRLC-LINKS: REQ-SND-142
    def check(rig):
        played, made = gains(rig, label, (f, -40))
        yield abs(played - made) > MOVED, (
            f"{label} is before the distortion: it moves {f} Hz by {played:.1f} dB, as a third harmonic by {made:.1f}")

    return check


# TRLC-LINKS: REQ-SND-142
def apart(low, high):
    """Active tone controls: the bass (label, Hz) leaves the treble alone, and the other way round."""

    # TRLC-LINKS: REQ-SND-142
    def check(rig):
        for (label, _), (_, f) in ((low, high), (high, low)):
            a, b = (response(rig, (f,), size=1e-6, **{label: v})[0] for v in (0, 10))
            yield abs(b - a) < KEPT, f"{label} moves {f} Hz by {b - a:.1f} dB"

    return check


# TRLC-LINKS: REQ-SND-142
def first_squeezed(rig):
    """A compressor in front of the equaliser does not hear what the equaliser does. The notes are soft enough for the
    output stage, which would squeeze the raised bass itself."""
    got = [rise(rig, (60, -50, -30), Bass=v, Compress=10) for v in (-15, 15)]
    yield abs(got[0] - got[1]) < KEPT, f"30 dB more bass come out as {got[0]:.1f} and {got[1]:.1f} dB with Bass down and up"


# ---- touch ----
# TRLC-LINKS: REQ-SND-142
def dirt(rig, tone, **values):
    """dB of the harmonics of a tone (Hz, dBFS)."""
    f, level = tone
    return harmonics(rig.play(sine(f, level), **(awake(rig) | values)), f)


# TRLC-LINKS: REQ-SND-142
def rise(rig, tone, **values):
    """dB the output rises while a tone (Hz, dBFS, dBFS) goes from one level to the other."""
    f, *levels = tone
    soft, loud = (rms(rig.play(sine(f, v), **(awake(rig) | values))) for v in levels)
    return loud - soft


# TRLC-LINKS: REQ-SND-142
def compressed(most):
    """From a soft to a normal touch, 20 dB, the output rises less."""

    # TRLC-LINKS: REQ-SND-142
    def check(rig):
        got = rise(rig, (220, -34, -14))
        yield got < most, f"20 dB of touch come out as {got:.1f} dB, not under {most}"

    return check


# TRLC-LINKS: REQ-SND-142
def lasting(rig):
    """Long sustain: while a string fades by 20 dB the sound loses less than a third of it."""
    lost = rise(rig, (220, -40, -20))
    yield lost < 6, f"a note that fades by 20 dB loses {lost:.1f} dB"


# TRLC-LINKS: REQ-SND-142
def cleaning_up(least):
    """The guitar volume turned down, 20 dB, takes this many dB off the harmonics."""

    # TRLC-LINKS: REQ-SND-142
    def check(rig):
        loud, soft = (dirt(rig, (200, v)) for v in (-14, -34))
        yield loud - soft > least, f"harmonics at {loud:.0f} dB, {soft:.0f} with the guitar turned down"

    return check


# TRLC-LINKS: REQ-SND-142
def clean_when_loud(**values):
    """A hard touch with the volume up and little gain stays under 1 % of harmonics."""

    # TRLC-LINKS: REQ-SND-142
    def check(rig):
        got = dirt(rig, (200, -14), **values)
        yield got < -40, f"harmonics of a hard note with {values}: {got:.0f} dB"

    return check


# TRLC-LINKS: REQ-SND-142
def early(rig):
    """It breaks up with a soft touch and little volume: over 3 % of harmonics."""
    got = dirt(rig, (200, -34), Volume=3)
    yield got > -30, f"harmonics of a soft note at Volume 3: {got:.0f} dB"


# TRLC-LINKS: REQ-SND-142
def giving(rig):
    """The supply gives in under a hard chord: the pick is heard over what follows."""
    got = bloom(rig, **awake(rig))
    yield got > 1, f"the pick stands out by {got:.1f} dB"


# TRLC-LINKS: REQ-SND-142
def stiff(rig):
    """The supply holds: a note is as loud as its pick."""
    got = bloom(rig, **awake(rig))
    yield abs(got) < 0.7, f"the pick stands out by {got:.1f} dB"


# TRLC-LINKS: REQ-SND-142
def by_power(rig):
    """The power stage makes much of the distortion: with Master down most of it is gone."""
    down, as_is = dirt(rig, (200, -30), Master=2), dirt(rig, (200, -30))
    yield as_is > down + 6, f"harmonics at {as_is:.0f} dB, {down:.0f} with Master at 2"


# TRLC-LINKS: REQ-SND-142
def soft_rails(rig):
    """A soft limit bends a small wave already; a hard one leaves it alone."""
    got = harmonic(rig.play(sine(200, -50), Drive=0), 200, 3)
    yield got > -80, f"third harmonic of a very soft note: {got:.0f} dB"


# TRLC-LINKS: REQ-SND-142
def single_ended(rig):
    """The two limits of one output valve differ, so a soft and a hard touch both have a second harmonic."""
    for level in (-30, -10):
        got = harmonic(rig.play(sine(200, level)), 200, 2)
        yield got > -40, f"second harmonic at {level} dBFS: {got:.0f} dB"


# ---- parts of a drive ----
# TRLC-LINKS: REQ-SND-142
def split(rig):
    """The lows stay clean and are held level; what is over the crossover is driven."""
    low, high = dirt(rig, (60, -20)), dirt(rig, (1000, -20))
    yield low < -26 and high > low + 10, f"harmonics of 60 Hz at {low:.0f}, of 1 kHz at {high:.0f} dB"
    got = rise(rig, (60, -20, 0), Blend=0)
    yield got < 17, f"20 dB more bass come out as {got:.1f} dB"


# TRLC-LINKS: REQ-SND-142
def uncoloured(rig):
    """Without drive and with the tone controls open the response is flat."""
    got = response(rig, (100, 200, 400, 800, 1600, 3200, 5000), size=1e-5, Drive=0, Bass=10, Treble=10)
    yield max(got) - min(got) < 3, f"100 Hz to 5 kHz within {max(got) - min(got):.1f} dB"


# TRLC-LINKS: REQ-SND-142
def faded(rig):
    """One control goes from the clean path to the clipped one."""
    clean, driven = (dirt(rig, (200, -20), Drive=v) for v in (0, 10))
    yield clean < -60 and driven > -25, f"harmonics at {clean:.0f} dB with Drive 0, {driven:.0f} with 10"


# TRLC-LINKS: REQ-SND-142
def dipped(f, **values):
    """A dip of the tone control around f Hz, between two sides that pass."""

    # TRLC-LINKS: REQ-SND-142
    def check(rig):
        a, b, c = response(rig, (f / 4, f, f * 4), size=1e-5, **values)
        yield b < min(a, c) - 2, f"{f} Hz lies {min(a, c) - b:.1f} dB under its sides"

    return check


# TRLC-LINKS: REQ-SND-142
def peaks(*freqs):
    """The resonances stand over what is an octave away on both sides."""

    # TRLC-LINKS: REQ-SND-142
    def check(rig):
        for f in freqs:
            a, b, c = response(rig, (f / 2, f, f * 2), size=1e-5)
            yield b > max(a, c) + 3, f"{f} Hz stands {b - max(a, c):.1f} dB over its sides"

    return check


# TRLC-LINKS: REQ-SND-142
def thinning(rig):
    """The more gain, the less bass goes through it."""
    lost = [a - b for a, b in (bands_of(rig, ((70, 120), (800, 1600)), size=1e-5, Distortion=v) for v in (0, 10))]
    yield lost[1] < lost[0] - 8, f"bass against middle: {lost[0]:.1f} dB without gain, {lost[1]:.1f} with all of it"


# TRLC-LINKS: REQ-SND-142
def ringing_high(rig):
    """The octave is stronger high on the neck than on the open strings."""
    lift = []
    for f in (110, 660):
        y = rig.play(plucks((f,), 0.5, -12))[FS // 10 : FS * 7 // 20]
        lift.append(20 * math.log10(at(y, 2 * f) / at(y, f)))
    yield lift[1] > lift[0] + 3, f"the octave of 110 Hz is {lift[0]:.0f} dB over the note, that of 660 Hz {lift[1]:.0f}"


# ---- cabinets ----
# TRLC-LINKS: REQ-SND-142
def settling(rig):
    """ms until all but a thousandth of the energy of a click has come out: how long a box rings."""
    y = [v * v for v in rig.play([0.0] * 2400 + [0.01] + [0.0] * 24000)[2400:]]
    left, rest = sum(y), 0.0
    for i in range(len(y) - 1, 0, -1):
        rest += y[i]
        if rest > left / 1000:
            return i / 48
    return 0.0


# TRLC-LINKS: REQ-SND-142
def tight(rig):
    """A tight box does not hum after a note."""
    got = settling(rig)
    yield got < TIGHT, f"a click is over after {got:.0f} ms"


# TRLC-LINKS: REQ-SND-142
def balanced(bands, limits, what):
    """One band against another lies where a word of the description puts it."""
    (high, low), (least, most) = bands, limits

    # TRLC-LINKS: REQ-SND-142
    def check(rig):
        got = tilted(high, low)(rig)
        yield least < got < most, f"{what}: {high} Hz lie {got:.1f} dB over {low} Hz, not {least} to {most}"

    return check


# TRLC-LINKS: REQ-SND-142
def ripple(low, high):
    """dB that a narrow resonance of the cone stands over what is half an octave around it, at most."""
    freqs = [low * 2 ** (i / 12) for i in range(-6, round(12 * math.log2(high / low)) + 7)]

    # TRLC-LINKS: REQ-SND-142
    def measure(rig):
        got = response(rig, freqs)
        return max(got[i] - sum(got[i - 6 : i + 7]) / 13 for i in range(6, len(got) - 6))

    return measure


# TRLC-LINKS: REQ-SND-142
def smooth(rig):
    """Nothing in the upper middle rings out: twice its surroundings, 6 dB, would."""
    got = ripple(1000, 5000)(rig)
    yield got < 6, f"a resonance stands {got:.1f} dB over what is around it"


# TRLC-LINKS: REQ-SND-142
def above(label, f):
    """A control of what is above f Hz works an octave over it and not two octaves under it."""

    # TRLC-LINKS: REQ-SND-142
    def check(rig):
        control = rig.controls[label]
        low, high = (response(rig, (f / 4, 2 * f), **{label: v}) for v in (control.lo, control.hi))
        under, over = (b - a for a, b in zip(low, high, strict=True))
        yield abs(under) < MOVED < over, f"{label} moves {f / 4:.0f} Hz by {under:.1f} dB, {2 * f} Hz by {over:.1f}"

    return check


# TRLC-LINKS: REQ-SND-142
def rattling(rig):
    """The small cone gives in to a loud note."""
    got = dirt(rig, (600, -12))
    yield got > -36, f"harmonics of a loud note: {got:.0f} dB"


# TRLC-LINKS: REQ-SND-142
def adding(label, freqs):
    """A control that adds a loudspeaker takes nothing away on the way up, also not where the two meet."""

    # TRLC-LINKS: REQ-SND-142
    def check(rig):
        control = rig.controls[label]
        steps = [response(rig, freqs, **{label: control.lo + (control.hi - control.lo) * k / 4}) for k in range(5)]
        least = min(b - a for low, high in zip(steps, steps[1:], strict=False) for a, b in zip(low, high, strict=True))
        yield least > -KEPT, f"a step of {label} takes up to {-least:.1f} dB off"

    return check


# ---- against another sound ----
# TRLC-LINKS: REQ-SND-142
def tilted(high, low):
    """dB of one band over another."""

    # TRLC-LINKS: REQ-SND-142
    def measure(rig):
        up, down = bands_of(rig, (high, low))
        return up - down

    return measure


# TRLC-LINKS: REQ-SND-142
def cut(rig):
    """dB of the upper middle over the low middle in what is heard of a phrase: a fuzz is never in its small-signal
    state while a string sounds."""
    heard, = playing.played(rig, {})
    return heard.share(2000, 5000) - heard.share(200, 500)


# TRLC-LINKS: REQ-SND-142
def broken_up(rig):
    """dB of the harmonics of a soft note with little gain."""
    return dirt(rig, (200, -34), **{rig.sound.controls[0].label: 3})


# TRLC-LINKS: REQ-SND-142
def beside(other, measure, more):
    """This sound has more of something than another one that its description or its name compares it with.
    `more` = (how much at the least, what it is)."""
    least, what = more

    # TRLC-LINKS: REQ-SND-142
    def check(rig):
        with tempfile.TemporaryDirectory(prefix="snd-") as work:
            theirs = measure(Rig(sounds.LIB / f"{other}.dsp", Path(work)))
        ours = measure(rig)
        yield ours > theirs + least, f"{what}: {ours:.1f}, {other} has {theirs:.1f}"

    return check


CHECKS = {
    # drives
    "attack": [lasting, beside("drive/roundfuzz", cut, (3, "cut, dB"))],
    "bassdi": [before("Presence", 2400), behind("Bass", 90), behind("Treble", 3600)],
    "bassdrive": [split],
    "blend": [faded],
    "buzz": [peaks(90, 1000), before("Tight", 180), behind("Low", 90), behind("High", 960)],
    "clear": [uncoloured, before("Bass", 300), behind("Treble", 3000)],
    "inverter": [soft_rails],
    "middle": [before("Low End", 240)],
    "notch": [dipped(500, Tone=5, Mids=0)],
    "octave": [ringing_high],
    "roundfuzz": [cleaning_up(10)],
    "slew": [behind("Filter", 3000)],
    "stackbox": [behind("Bass", 90), behind("Treble", 3000)],
    "sustain": [lasting, dipped(600, Tone=5), behind("Tone", 3000)],
    "sweepmetal": [behind("Low", 90), behind("Mid", 720), behind("High", 6000)],
    "tight": [before("Tight", 300), behind("Body", 120), behind("Bright", 3600)],
    "treblebooster": [before("Range", 600)],
    "valvedrive": [behind("Bass", 150), behind("Treble", 3000)],
    "vintage": [thinning, behind("Tone", 3000)],
    # amplifiers
    "basslarge": [clean_when_loud(Gain=2, Master=5)],
    "bassmodern": [first_squeezed],
    "basssmall": [compressed(17)],
    "cheap": [early],
    "chime": [compressed(12)],
    "chimesmall": [
        beside("amp/chime", broken_up, (3, "harmonics of a soft note, dB")),
        beside("amp/chime", tilted((400, 900), (2500, 5000)), (1, "middle against treble, dB")),
    ],
    "cleanlarge": [stiff, clean_when_loud(Gain=2, Master=5)],
    "focused": [before("Bass", 120), before("Middle", 600)],
    "loose": [giving],
    "loudclean": [stiff, clean_when_loud(Gain=2, Master=8)],
    "opencrunch": [by_power],
    "percussive": [stiff, before("Tight", 120), before("Grind", 4800)],
    "precise": [apart(("Bass", 100), ("Treble", 5000))],
    "rawlarge": [giving],
    "rawsmall": [compressed(12), single_ended],
    "smoothlead": [cleaning_up(10), before("Bass", 120)],
    "touch": [cleaning_up(10), giving],
    "transistor": [stiff, apart(("Bass", 100), ("Treble", 5000))],
    "transistormetal": [stiff],
    "vocal": [giving, before("Tight", 240)],
    # cabinets
    "b118": [beside(f"cab/{other}", settling, (5, "ms until a click is over")) for other in ("b810", "b410", "b212")],
    "g115field": [beside("cab/g112open", tilted((100, 300), (2500, 5000)), (3, "darkness, dB"))],
    "g110small": [balanced(((2000, 3500), (100, 200)), (0, 99), "bark, little bass")],
    "g112alnico": [tight],
    "g112open": [smooth],
    "g18pocket": [peaks(900), beside("cab/g112open", tilted((700, 1100), (80, 160)), (6, "honk against bass, dB"))],
    "radio": [rattling],
    "g212stiff": [balanced(((3000, 5000), (400, 1000)), (3, 99), "bright")],
    "g410open": [balanced(((3000, 5000), (400, 1000)), (3, 99), "shimmer")],
    "g412over": [beside("cab/g412woody", tilted((60, 110), (400, 1000)), (2, "low end, dB"))],
    "g412woody": [smooth, balanced(((3500, 5500), (1000, 1600)), (-99, 0), "creamy middle")],
    "g112nasal": [
        beside("cab/g112open", ripple(600, 1600), (1, "early break-up, dB")),
        beside("cab/g112open", tilted((900, 1600), (3500, 6000)), (3, "nose, dB")),
    ],
    "b212": [tight],
    "b410": [tight, above("Horn", 3500), adding("Horn", (2000, 2500, 3000, 3500, 4000, 5000))],
    "b810": [tight],
    "g212closed": [tight, balanced(((80, 160), (400, 630)), (3, 99), "deep")],
    "g412clear": [tight, dipped(520)],
    "g412lead": [
        balanced(((2000, 3150), (400, 1000)), (-12, 3), "smooth"),
        balanced(((100, 250), (400, 1000)), (0, 12), "thick"),
        beside("cab/g412forward", tilted((400, 1000), (2000, 3000)), (3, "smoothness, dB")),
    ],
}


# TRLC-LINKS: REQ-SND-142
def checks(sound):
    """What is checked of a sound: that its controls are there, what all cabinets say, and what it says itself."""
    if sound.path.suffix != ".dsp":
        return []
    shared = [second_order] if sound.path.parent.name == "cab" else []
    return [shown, *shared, *CHECKS.get(sound.path.stem, ())]


# TRLC-LINKS: REQ-SND-142
def errors(rig):
    return [text for check in checks(rig.sound) for holds, text in check(rig) if not holds]
