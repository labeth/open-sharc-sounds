# SPDX-License-Identifier: GPL-3.0-or-later
# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
"""Whether the controls of the dynamics sounds do what their names and units promise.

A 1 kHz tone changes its level; the gain in each millisecond is the output against the input.
Every check yields (holds, what was measured)."""

import math

import character
import rig as measuring

TONE = 1000
CELL = measuring.FS // TONE


# TRLC-LINKS: REQ-SND-826
def steps(*parts, f=TONE):
    """A tone whose level is (dBFS, ms) after (dBFS, ms)."""
    amps = [10 ** (level / 20) for level, ms in parts for _ in range(int(ms) * CELL)]
    return [a * math.sin(2 * math.pi * f * i / measuring.FS) for i, a in enumerate(amps)]


# TRLC-LINKS: REQ-SND-826
def track(rig, x, **values):
    """The gain of the tone in dB in each millisecond; offsets and harmonics do not count."""
    y = rig.play(x, **values)
    sizes = ([measuring.at(z[i : i + CELL], TONE) for i in range(0, len(x), CELL)] for z in (y, x))
    return [20 * math.log10((a + 1e-9) / b) for a, b in zip(*sizes, strict=True)]


# TRLC-LINKS: REQ-SND-826
def settled(rig, level, **values):
    """The gain in dB once a tone of this level (at f Hz) has lasted a second."""
    x = steps((level, 1000), f=values.pop("f", TONE))
    return measuring.power(rig.play(x, **values)[-4800:]) - measuring.power(x[-4800:])


# TRLC-LINKS: REQ-SND-826
def crossing(gains, share):
    """ms until the gain has gone this share of the way from its first to its last value."""
    goal = gains[0] + share * (gains[-1] - gains[0])
    up = gains[-1] > gains[0]
    return next(i for i, g in enumerate(gains) if (g >= goal) == up or g == goal)


# TRLC-LINKS: REQ-SND-826
def near(what, got, goal):
    """The value is within a tolerance of what is expected: goal = (expected, tolerance)."""
    return abs(got - goal[0]) <= goal[1], f"{what}: {got:.1f}, expected {goal[0]:g}"


# TRLC-LINKS: REQ-SND-826
def grows(values, least, what):
    """Each value is over the one before by at least `least`."""
    return (
        all(b - a >= least for a, b in zip(values, values[1:], strict=False)),
        f"{what}: " + ", ".join(f"{v:.1f}" for v in values),
    )


# TRLC-LINKS: REQ-SND-826
def linear(gains):
    """Factors instead of dB."""
    return [10 ** (g / 20) for g in gains]


# TRLC-LINKS: REQ-SND-826
def gate_levels(rig):
    for t in (-60, -30):
        below, above = (settled(rig, t + d, Threshold=t) for d in (-2, 2))
        yield below < -60 and above > -0.5, f"Threshold {t} dB opens between 2 dB under and over it"
    for h, d in ((3, -2), (3, -5), (12, -11), (12, -14)):
        x = steps((-20, 200), (-30 + d, 800))
        got = track(rig, x, Threshold=-30, Hysteresis=h, Hold=0)[-1]
        yield (
            (got > -1) == (d > -h),
            f"Hysteresis {h} dB: {got:.0f} dB, {-d} dB under the threshold",
        )
    for r in (-80, -40, -10):
        yield near(f"Range {r} dB", settled(rig, -70, Threshold=-30, Range=r), (r, 0.5))
    hum = [settled(rig, -35, f=50, Threshold=-40, **{"Key Low Cut": v}) for v in (20, 500)]
    yield (
        hum[0] > -1 > hum[1] + 40,
        f"Key Low Cut 20 and 500 Hz: hum at {hum[0]:.0f}, {hum[1]:.0f} dB",
    )


# TRLC-LINKS: REQ-SND-826
def gate(rig):
    yield from gate_levels(rig)
    for ms in (10, 50):
        opening = track(rig, steps((-70, 100), (-10, 400)), Attack=ms, Range=-40)[100:]
        yield near(f"Attack {ms} ms", crossing(linear(opening), 0.9), (ms, 0.25 * ms + 1))
    for hold, release in ((0, 80), (300, 80), (0, 600)):
        closing = track(
            rig,
            steps((-10, 200), (-60, 1800)),
            Threshold=-40,
            Hold=hold,
            Release=release,
            Range=-40,
            Hysteresis=0,
        )[201:]
        at = crossing(linear(closing), 0.9)
        # The detector falls 30 dB with 12 ms before the hold begins.
        yield near(
            f"Hold {hold} and Release {release} ms", at, (hold + release + 42, 0.15 * at + 5)
        )


# TRLC-LINKS: REQ-SND-826
def limiter(rig):
    for c in (-20, -3):
        x = steps((-1, 500))
        peak = 20 * math.log10(max(map(abs, rig.play(x, Ceiling=c, Drive=12)[12000:])))
        yield near(f"Ceiling {c} dB", peak, (c, 0.2))
    loud, soft = steps((-1, 500)), steps((-30, 500), f=300)
    left, right = rig.both(soft, loud, Ceiling=-12)
    peak = 20 * math.log10(max(map(abs, right[12000:])))
    yield near("a peak on the right alone under Ceiling -12 dB", peak, (-12, 0.2))
    turned = measuring.power(left[12000:]) - measuring.power(soft[12000:])
    yield near("the left channel follows a peak on the right", turned, (-11, 0.3))
    yield near("Drive 18 dB on a quiet tone", settled(rig, -40, Drive=18), (18, 0.1))
    for ms in (30, 500):
        back = track(rig, steps((0, 300), (-40, 3000)), Release=ms, Ceiling=-12)[302:]
        at = crossing(linear(back), 0.632)
        yield near(f"Release {ms} ms", at, (ms, 0.2 * ms + 4))


# TRLC-LINKS: REQ-SND-826
def softknee_times(rig, plain):
    attack, release = ((-60, 100), (-10, 600)), ((-10, 500), (-60, 4000))
    for name, ms, parts in (
        ("Attack", 20, attack),
        ("Attack", 90, attack),
        ("Release", 100, release),
        ("Release", 800, release),
    ):
        moving = track(rig, steps(*parts), Threshold=-30, **{name: ms}, **plain)[parts[0][1] :]
        yield near(f"{name} {ms} ms", crossing(moving, 0.632), (ms, 0.2 * ms + 22))


# TRLC-LINKS: REQ-SND-826
def softknee(rig):
    plain = {"Make-Up": 0, "Knee": 0}
    for ratio in (2, 4, 10):
        for t in (-45, -25):
            got = settled(rig, -8, Threshold=t, Ratio=ratio, **plain)
            yield near(f"Threshold {t} dB, Ratio {ratio}", got, ((t + 8) * (1 - 1 / ratio), 0.7))
    yield from softknee_times(rig, plain)
    knees = [settled(rig, -30, Threshold=-30, Knee=k, **{"Make-Up": 0}) for k in (0, 12, 24)]
    yield near("Knee 12 dB at the threshold", knees[1], (-12 / 8 * 0.75, 0.3))
    yield near("Knee 24 dB at the threshold", knees[2], (-24 / 8 * 0.75, 0.4))
    yield near("Mix 0", settled(rig, -10, Threshold=-40, Mix=0), (0, 0.1))
    bass = [settled(rig, -10, f=50, **{"SC Low Cut": v}, **plain) for v in (20, 500)]
    yield bass[1] > bass[0] + 8, f"SC Low Cut spares bass ({bass[0]:.0f} to {bass[1]:.0f} dB)"
    up = [settled(rig, -60, Threshold=-30, **{"Make-Up": v}) for v in (0, 10)]
    yield near("Make-Up 10 for 20 dB over the threshold at 4:1", up[1] - up[0], (15, 0.3))


# TRLC-LINKS: REQ-SND-826
def fet(rig):
    for ratio in (3, 6, 10, 30):
        low, high = (settled(rig, v, Ratio=f"{ratio}", Input=5) for v in (-22, -7))
        yield near(f"15 dB through Ratio {ratio}", 15 + high - low, (15 / ratio, 0.35))
    crush = settled(rig, -7, Ratio="Crush", Input=5) - settled(rig, -45, Ratio="Crush", Input=5)
    yield (
        crush < settled(rig, -7, Ratio="30", Input=5) - settled(rig, -45, Ratio="30", Input=5) - 3,
        "Crush reduces more than 30",
    )
    first = [track(rig, steps((-60, 50), (-5, 100)), Attack=v)[50:] for v in (0, 10)]
    yield (
        first[0][0] - first[0][-1] > first[1][0] - first[1][-1] + 2,
        "a slow Attack lets the first millisecond through",
    )
    yield near(
        "dB left of the overshoot 1 ms after a slow attack", first[0][1] - first[0][-1], (6, 3)
    )
    for v, ms in ((0, 900), (10, 60)):
        back = track(rig, steps((-5, 300), (-50, 6000)), Release=v)[304:]
        yield near(f"Release {v}", crossing(back, 0.632), (ms, 0.25 * ms))


# TRLC-LINKS: REQ-SND-826
def opto(rig):
    reduced = [settled(rig, -50, Mode=m) - settled(rig, -8, Mode=m) for m in ("Compress", "Limit")]
    yield (
        reduced[1] > reduced[0] + 6,
        f"Limit reduces {reduced[1]:.0f}, Compress {reduced[0]:.0f} dB",
    )
    bright = [settled(rig, -15, f=5000, Emphasis=e) for e in (0, 10)]
    yield (
        bright[1] < bright[0] - 2.5,
        f"Emphasis levels treble ({bright[0]:.0f}, {bright[1]:.0f} dB)",
    )
    back = track(rig, steps((-5, 2000), (-50, 9000)), Reduction=7)[2004:]
    share = [(back[ms] - back[0]) / (back[-1] - back[0]) for ms in (150, 1000)]
    yield (
        0.1 < share[0] < 0.6 and share[1] < 0.8,
        f"recovers in two parts: {share[0]:.0%} after 150 ms, {share[1]:.0%} after 1 s",
    )
    amount = [settled(rig, -50, Reduction=v) - settled(rig, -8, Reduction=v) for v in (0, 5, 10)]
    yield grows(amount, 5, "Reduction 0, 5, 10")
    second = [measuring.harmonic(rig.play(steps((-10, 1000)), Warmth=w), TONE, 2) for w in (0, 10)]
    yield (
        second[1] > second[0] + 6,
        f"Warmth: second harmonic {second[0]:.0f} to {second[1]:.0f} dB",
    )


# TRLC-LINKS: REQ-SND-826
def squash(rig):
    lift = [settled(rig, -60, Sustain=v) - settled(rig, -10, Sustain=v) for v in (0, 5, 10)]
    yield grows(lift, 3, "a faded note gains on a loud one with Sustain 0, 5, 10")
    first = [track(rig, steps((-60, 100), (-10, 500)), Attack=v)[100:] for v in (0, 10)]
    at = [crossing(g[1:], 0.9) for g in first]
    yield at[1] > at[0] + 10, f"Attack 0 and 10 let the pick through for {at[0]} and {at[1]} ms"


# TRLC-LINKS: REQ-SND-826
def valvecomp(rig):
    attacks, releases = [], []
    for v in ("Fast", "Quick", "Medium", "Slow", "Program"):
        g = track(rig, steps((-60, 100), (-10, 600), (-60, 5000)), Time=v)
        attacks.append(crossing(g[100:700], 0.8))
        releases.append(crossing(g[704:], 0.632))
    yield grows(attacks[:4], 1, "attack of Fast, Quick, Medium, Slow in ms")
    yield grows(releases[:4], 50, "release of Fast, Quick, Medium, Slow in ms")
    yield releases[1] < releases[4] < releases[2], f"Program releases in {releases[4]} ms"
    amount = [settled(rig, -50, Threshold=v) - settled(rig, -10, Threshold=v) for v in (0, 5, 10)]
    yield grows(amount, 3, "Threshold 0, 5, 10")


# TRLC-LINKS: REQ-SND-826
def bass2band(rig):
    for name, f, other in (("Low Amount", 60, 3000), ("High Amount", 3000, 60)):
        for tone, least, most in ((f, 6, 30), (other, -1, 2)):
            got = [
                settled(rig, -50, f=tone, **{name: v}) - settled(rig, -8, f=tone, **{name: v})
                for v in (0, 10)
            ]
            yield (
                least < got[1] - got[0] < most,
                f"{name} at {tone} Hz adds {got[1] - got[0]:.1f} dB",
            )
    tilt = [
        settled(rig, -50, f=5000, Balance=b) - settled(rig, -50, f=50, Balance=b) for b in (-12, 12)
    ]
    yield near("Balance over its range", tilt[1] - tilt[0], (24, 2))
    split = [settled(rig, -50, f=300, Crossover=c, Balance=12) for c in (80, 900)]
    yield split[0] > split[1] + 6, "Crossover decides to which band 300 Hz belongs"
    for ms in (60, 800):
        back = track(rig, steps((-5, 300), (-50, 4000)), Release=ms)[304:]
        yield near(f"Release {ms} ms", crossing(back, 0.632), (ms, 0.25 * ms + 30))


# TRLC-LINKS: REQ-SND-826
def noisefade(rig):
    for t in (-60, -35):
        yield near(f"10 dB over Threshold {t}", settled(rig, t + 10, Threshold=t), (0, 0.5))
        yield settled(rig, t - 12, Threshold=t) < -9, f"12 dB under Threshold {t} is reduced"
    amount = [-settled(rig, -60, Threshold=-40, Filter=0, Reduction=v) for v in (0, 5, 10)]
    yield grows(amount, 10, "Reduction 0, 5, 10")
    dull = [settled(rig, -60, f=f, Threshold=-40, Reduction=0) for f in (300, 6000)]
    yield dull[1] < dull[0] - 10, f"Filter closes the treble ({dull[0]:.0f}, {dull[1]:.0f} dB)"
    for ms in (50, 500):
        back = track(rig, steps((-10, 300), (-70, 4000)), Release=ms, Filter=0)[300:]
        # The level falls 60 dB at 8.7 dB per time constant.
        yield near(f"Release {ms} ms", crossing(back, 0.9), (6.2 * ms, 1.5 * ms))


# TRLC-LINKS: REQ-SND-895
def picks(rig):
    """The pick of a new note, while the last one still rings, is softer than the note that follows; the
    last note may take 5 ms to close."""
    step = measuring.FS // 2
    x = measuring.plucks((220, 262, 330, 440, 392, 247), 0.5, -12)
    for ms in (60, 400, 1500):
        y = rig.play(x, Rise=ms)
        for k in range(1, 6):
            pick, note = (measuring.peak(y[k * step + a : k * step + b]) for a, b in ((240, 1440), (4800, step)))
            yield pick < note - 12, f"Rise {ms} ms, note {k}: the pick is {pick - note:+.0f} dB against the note"


# TRLC-LINKS: REQ-SND-826
def swell(rig):
    for ms in (200, 1500):
        for curve, half in ((0, 0.5), (10, 0.794)):  # r and r * r * r
            g = track(rig, steps((-80, 300), (-20, 3000)), Rise=ms, Curve=curve)[300:]
            at = crossing([10 ** (v / 20) for v in g], 0.5)
            yield near(f"half open, Rise {ms} ms, Curve {curve}", at, (ms * half, 0.15 * ms + 45))
    soft = [settled(rig, -58, Sensitivity=v) for v in (0, 10)]
    yield (
        soft[0] < -40 < -10 < soft[1],
        f"Sensitivity decides on a soft note ({soft[0]:.0f}, {soft[1]:.0f} dB)",
    )
    # A second, slightly louder note while the first one rings.
    again = [
        min(track(rig, steps((-42, 1500), (-34, 60)), Rise=100, Sensitivity=v)[1505:])
        for v in (0, 10)
    ]
    yield (
        again[1] < again[0] - 6,
        f"Sensitivity decides on a new note ({again[0]:.0f}, {again[1]:.0f} dB)",
    )
    yield from picks(rig)


# TRLC-LINKS: REQ-SND-826
def transient(rig):
    onset = [track(rig, steps((-50, 500), (-15, 800)), Attack=v) for v in (-10, 0, 10)]
    yield grows([max(g[500:530], key=abs) for g in onset], 5, "Attack -10, 0, 10 at the onset")
    yield near("Attack after the onset", onset[2][-1], (0, 0.5))
    ring = [track(rig, steps((-10, 500), (-30, 200)), Sustain=v)[550] for v in (-10, 0, 10)]
    yield grows(ring, 4, "Sustain -10, 0, 10 while a note falls")
    times = [
        sum(v > 1 for v in track(rig, steps((-50, 500), (-15, 800)), Attack=10, Length=n)[500:])
        for n in (0, 10)
    ]
    yield times[1] > 2 * times[0], f"Length 0 and 10 last {times[0]} and {times[1]} ms"


# TRLC-LINKS: REQ-SND-826
def deharsh(rig):
    times = []
    for centre in (2000, 6000):
        values = {"Frequency": centre, "Width": 3, "Sensitivity": 8}
        cut = {f: settled(rig, -15, f=f, **values) for f in (centre / 4, centre)}
        yield (
            cut[centre] < -7 and cut[centre / 4] > -1.5,
            f"cuts a tone at Frequency {centre} by {-cut[centre]:.0f} dB, two octaves lower by "
            f"{-cut[centre / 4]:.1f} dB",
        )
    amount = [-settled(rig, -15, f=3500, Sensitivity=10, Amount=v) for v in (0, 5, 10)]
    yield near("Amount 10", amount[2], (18, 1.5))
    yield grows(amount, 7, "Amount 0, 5, 10")
    heard = [-settled(rig, -15, f=3500, Sensitivity=v) for v in (0, 10)]
    yield heard[1] > heard[0] + 4, f"Sensitivity 0 and 10 cut {heard[0]:.0f} and {heard[1]:.0f} dB"
    for ms in (40, 300):
        # A steady tone outside the band goes on while the harsh one in it falls by 30 dB.
        x = [
            a + b
            for a, b in zip(steps((-10, 300), (-40, 3000)), steps((-10, 3300), f=4000), strict=True)
        ]
        back = track(rig, x, Frequency=TONE, Release=ms)[304:]
        times.append(crossing(back, 0.5) if back[-1] - back[0] > 3 else 0)
    yield times[1] > 3 * times[0] > 0, f"Release 40 and 300 ms take {times[0]} and {times[1]} ms"
    alone = settled(rig, -15, f=200, Listen=1)
    yield alone < -20, f"Listen leaves {alone:.0f} dB of a tone outside the band"


SOUNDS = {
    f.__name__: f
    for f in (
        gate,
        limiter,
        softknee,
        fet,
        opto,
        squash,
        valvecomp,
        bass2band,
        noisefade,
        swell,
        transient,
        deharsh,
    )
}
# Control values, a tone the sound reduces in Hz and dBFS, and the level at which it does not.
METERS = {
    "softknee": ({"Make-Up": 0}, 1000, -10, -70),
    "gate": ({"Range": -20}, 1000, -70, -10),
    "limiter": ({"Ceiling": -14}, 1000, -2, -40),
    "opto": ({}, 1000, -10, -70),
    "fet": ({"Input": 3}, 1000, -10, -70),
    "squash": ({"Sustain": 2}, 1000, -20, -80),
    "valvecomp": ({"Input": 3}, 1000, -10, -70),
    "bass2band": ({}, 50, -10, -70),
    "noisefade": ({"Filter": 0}, 1000, -68, -30),
    "deharsh": ({}, 3500, -15, -100),
}


# TRLC-LINKS: REQ-SND-825
def meter(rig):
    """The meter shows by how much the sound reduces a tone."""
    if rig.sound.path.stem not in METERS:
        return
    values, f, reduced, free = METERS[rig.sound.path.stem]
    got = settled(rig, reduced, f=f, **values) - settled(rig, free, f=f, **values)
    shown = rig.meter(steps((reduced, 1000), f=f), **values)
    yield got < -3 and abs(shown - got) < 1.5, f"the meter shows {shown:.1f} for {got:.1f} dB"


LEVELERS = ("softknee", "opto", "fet", "squash", "valvecomp", "bass2band", "limiter")
INTO = ("Input", "Threshold", "Reduction", "Sustain", "Drive", "Low Amount", "High Amount", "Ratio", "Mode")


# TRLC-LINKS: REQ-SND-890
def corners(rig):
    """The default, every preset, and the default with each control into the compression at its ends."""
    table = character.rows(rig.sound)
    base = table[0][1]
    for i, c in enumerate(rig.sound.controls):
        if c.label in INTO:
            name = c.label.replace(" ", "_")
            table += [(f"{name}={v:g}", [*base[:i], v, *base[i + 1 :]]) for v in (c.lo, c.hi)]
    return table


# TRLC-LINKS: REQ-SND-890
def rising(rig):
    """A louder input never gives a softer output."""
    if rig.sound.path.stem not in LEVELERS:
        return
    for row in character.measure(rig.sound, corners(rig), "curves"):
        for k, (a, b) in enumerate(zip(row["curve"], row["curve"][1:], strict=False)):
            yield b > a - 0.1, f"{row['name']}: {5 * k - 40} to {5 * k - 35} dBFS in gives {b - a:+.1f} dB"


# TRLC-LINKS: REQ-SND-826
def errors(rig):
    test = SOUNDS.get(rig.sound.path.stem)
    return [text for t in (test, meter, rising) if t for holds, text in t(rig) if not holds]
