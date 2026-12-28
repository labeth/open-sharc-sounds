#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
"""What makes each modulation effect itself: rate, depth, direction, sides.

  python3 library/test/fx_mod_test.py [SOUND ...]"""
import itertools
import math
import sys
from itertools import pairwise

from fx_checks import (
    QUARTER,
    Response,
    apart,
    between,
    cycle,
    near,
    pulse,
    sweeps,
    swing,
    tracks,
    turn,
    wobble,
)
from fx_rig import main
from fx_signal import (
    FS,
    Spectrum,
    db,
    envelope,
    ping,
    pitch_track,
    rms,
    silence,
    then,
    tone,
)

WET = {"Mix": 100}
EXCITED = {**WET, "Sens": 36, "Wave": 0}
PATTERNS = ["x.x.x.x.x.x.x.x.", "x.xxx.xxx.xxx.xx", "..xx..xx..xx..xx", "x..x..x.x..x..x.",
            "x..x..x...x.x...", "x..x..x..x..x..x", "x" * 16, "x.xx.x..xx.x.xx."]


# TRLC-LINKS: REQ-SND-838
def opposite(low, high, **values):
    """While the level at `low` Hz goes up, that at `high` Hz goes down, and the two hardly change the
    loudness together."""
    def check(rig):
        a, b = (rig.play(tone([f], 3), **values)[0] for f in (low, high))
        ea, eb = (envelope(y, 0.01)[100:] for y in (a, b))
        ma, mb = sum(ea) / len(ea), sum(eb) / len(eb)
        both = sum((x - ma) * (y - mb) for x, y in zip(ea, eb, strict=True))
        alike = both / math.sqrt(sum((x - ma) ** 2 for x in ea) * sum((y - mb) ** 2 for y in eb) + 1e-9)
        yield alike < -0.8, f"{low} and {high} Hz pulse with a correlation of {alike:.2f}"
        yield min(max(ea) - min(ea), max(eb) - min(eb)) > 6, "both bands pulse by more than 6 dB"
    return check


# TRLC-LINKS: REQ-SND-838
def steps(rig):
    """The open steps of each pattern are those of its rhythm; Length closes a step early."""
    y0 = tone([1000], 2.5)
    for number, wanted in enumerate(PATTERNS):
        y = rig.play(y0, Pattern=number, Speed=2, Depth=100, Soft=1, Length=100, Pan=0)[0]
        e = [rms(y, 0.125 * k + 0.05, 0.125 * k + 0.12) for k in range(16)]
        got = "".join("x" if v > max(e) - 20 else "." for v in e)
        yield got == wanted, f"pattern {number} plays {got}, wanted {wanted}"
    y = rig.play(y0, Pattern=6, Speed=2, Depth=100, Soft=1, Length=50, Pan=0)[0]
    drop = rms(y, 1.01, 1.055) - rms(y, 1.08, 1.12)
    yield drop > 20, f"Length 50 closes the second half of a step by {drop:.0f} dB"
    left, right = rig.play(y0, Pattern=6, Speed=2, Depth=0, Soft=1, Length=100, Pan=100)
    for y, step in ((left, 8), (right, 9)):
        at = 0.125 * step + 0.05
        yield rms(y, at, at + 0.06) - rms(y, at + 0.125, at + 0.185) > 12, "Pan moves the steps from side to side"


# TRLC-LINKS: REQ-SND-838
def pans(rig):
    """The sound walks from one side to the other at constant power."""
    left, right = rig.play(tone([440], 3), Speed=1, Depth=100, Doppler=0)
    a, b = (envelope(y, 0.01)[100:] for y in (left, right))
    yield max(x - y for x, y in zip(a, b, strict=True)) > 20, "left alone at one end"
    yield max(y - x for x, y in zip(a, b, strict=True)) > 20, "right alone at the other"
    power = [10 * math.log10(10 ** (x / 10) + 10 ** (y / 10)) for x, y in zip(a, b, strict=True)]
    yield max(power) - min(power) < 0.7, f"power moves by {max(power) - min(power):.1f} dB"
    left, right = tracks(rig, Speed=1, Depth=100, Doppler=100)
    yield min(swing(left), swing(right)) > 0.5, "Doppler bends the pitch"


# TRLC-LINKS: REQ-SND-838
def halves(rig):
    """Opening is quick and closing slow: the level spends unlike times on the two flanks."""
    y = rig.play(tone([1000], 3), Speed=2, Depth=60, Shape=100, **{"Cell Lag": 100})[0]
    e = [100 * 10 ** (v / 20) for v in envelope(y, 0.002)[500:]]
    up = max(b - a for a, b in zip(e, e[5:], strict=False))
    down = max(a - b for a, b in zip(e, e[5:], strict=False))
    yield down > 1.5 * up, f"level falls by {down:.1f} and rises by {up:.1f} in 10 ms at most"


# TRLC-LINKS: REQ-SND-838
def darker(rig):
    """The quiet part of the pulse has less treble as well, and Grit bends it."""
    low, high = (envelope(rig.play(tone([f], 3), Speed=1, Depth=100, Grit=0)[0], 0.01)[100:] for f in (200, 6000))
    more = (max(high) - min(high)) - (max(low) - min(low))
    yield more > 2, f"6 kHz falls {more:.1f} dB further than 200 Hz"
    plain, bent = (Spectrum(rig.play(tone([440], 3), Speed=1, Grit=g)[0], 1).line(1320) for g in (0, 100))
    yield bent > plain + 15, f"Grit adds a third harmonic ({plain:.0f} to {bent:.0f} dB)"


# TRLC-LINKS: REQ-SND-838
def independent(rig):
    """The sides wander by themselves; Link ties them together."""
    for link, alike in ((0, False), (100, True)):
        a, b = tracks(rig, 6, Rate=2, Depth=100, Flutter=0, Link=link, **WET)
        size = math.sqrt(sum(v * v for v in a) * sum(v * v for v in b))
        got = sum(x * y for x, y in zip(a, b, strict=True)) / size
        yield (got > 0.95) == alike and (abs(got) < 0.5) != alike, f"Link {link}: sides alike by {got:.2f}"
    turns = sum(1 for x, y in zip(a, a[1:], strict=False) if x * y < 0) / 6
    yield 0.5 < turns < 4.5, f"pitch changes direction {turns:.1f} times a second at Rate 2"
    calm, shaken = (swing(tracks(rig, 6, Depth=0, Flutter=f, **WET)[0]) for f in (0, 100))
    yield calm < 0.6 and shaken > 3, f"Flutter alone bends by {calm:.1f} to {shaken:.1f} cents"


# TRLC-LINKS: REQ-SND-838
def voices(rig):
    """Eight unlike rates: no two seconds are alike, and the sides differ."""
    left, right = rig.play(tone([440], 4), Speed=1, Depth=100, **WET)
    a, b = envelope(left, 0.02)[50:], envelope(right, 0.02)[50:]
    second = max(abs(x - y) for x, y in zip(a, a[50:], strict=False))
    sides = max(abs(x - y) for x, y in zip(a, b, strict=True))
    yield second > 1.5 and sides > 1.5, f"one second later up to {second:.1f} dB, sides up to {sides:.1f} dB apart"
    r = Response(rig, Depth=0, Size=100, Width=0, Tone=16, **WET).impulse[0]
    taps = [i * 1000 / FS for i in range(1, len(r) - 1) if abs(r[i]) > 0.015 and abs(r[i]) >= max(abs(r[i - 1]), abs(r[i + 1]))]
    yield len(taps) == 8 and 9 < taps[-1] - taps[0] < 13, f"{len(taps)} voices from {taps[0]:.1f} to {taps[-1]:.1f} ms"


# TRLC-LINKS: REQ-SND-838
def counter(rig):
    """The two lines move against each other, further in each mode, and each is fed across inverted."""
    travel = []
    for mode, cycle_ in enumerate((4, 4, 4, 2)):
        near_, far = (Response(rig, at, Mode=mode, Cross=0, Mix=100, Tone=16) for at in (4, 4 + cycle_ / 2))
        a, b, c, d = (after(r, side) for r in (near_, far) for side in (0, 1))
        travel.append(c - a)
        yield abs((c - a) + (d - b)) < 0.1, f"mode {mode}: left moves {c - a:.2f}, right {d - b:.2f} ms"
    want = (0.7, 1.4, 2.1, 3.5)
    yield all(abs(g - w) < 0.25 for g, w in zip(travel, want, strict=True)), f"travel {travel}, wanted {want} ms"
    straight, crossed = (Response(rig, 4, Mode=3, Cross=c, Mix=100, Tone=16).impulse[1] for c in (0, 100))
    at = max(range(144, 960), key=lambda i: abs(crossed[i] - straight[i]))
    yield crossed[at] - straight[at] < -0.01, "Cross feeds the other side inverted"


# TRLC-LINKS: REQ-SND-838
def after(response, side, start=144):
    """Milliseconds to the strongest sample after the direct sound."""
    y = response.impulse[side]
    return max(range(start, len(y)), key=lambda i: abs(y[i])) * 1000 / FS


# TRLC-LINKS: REQ-SND-838
def three_lines(rig):
    """A slow and a fast sweep at once, a third of a cycle apart on the sides."""
    slow = {"Slow Rate": 1, "Slow Depth": 100, "Fast Rate": 6, "Fast Depth": 0}
    fast = {**slow, "Slow Depth": 0, "Fast Depth": 100}
    for hz, values in ((1, slow), (6, fast)):
        t = tracks(rig, Tone=16, **values, **WET)[0]
        own, other = (abs(turn(t, f)) for f in (hz, 7 - hz))
        yield own > 5 * other and own > {1: 6, 6: 1}[hz], f"bends by {own:.1f} cents at {hz} Hz, {other:.1f} at {7 - hz} Hz"
    # Left hears the lines at 0 and 2/3 of a cycle, right those at 1/3 and 2/3. How two of them add up depends on
    # the tone, but the sides must be well apart.
    left, right = (turn(t, 1) for t in tracks(rig, Tone=16, **slow, **WET))
    gap = between(right, left)
    yield 0.2 < gap < 0.8, f"the sides bend {gap:.2f} of a cycle apart, wanted at least a fifth"


# TRLC-LINKS: REQ-SND-840
def comb(rig, line):
    """The delay goes from Manual to Manual times 12 (3.6 octaves) and back, evenly for the ear."""
    for at, want in ((1.0, 1.0), (1.25, 2 ** 1.8), (1.5, 2 ** 3.6), (1.75, 2 ** 1.8)):
        r = Response(rig, at, Speed=1, Depth=100, Manual=1, Feedback=0, Spread=0, **line, **WET)
        got = r.late()
        yield abs(got / want - 1) < 0.08, f"delay {got:.2f} ms at {at - 1:g} of the cycle, wanted {want:.2f}"


# TRLC-LINKS: REQ-SND-840
def flange(rig):
    yield from comb(rig, {"Damp": 0} if rig.controls["Damp"].meta.get("unit") == "%" else {"Damp": 16})
    still = {"Speed": 0.02, "Depth": 0, "Manual": 1}
    plain, up = (Response(rig, Feedback=f, **still) for f in (0, 80))
    first = plain.notches(300, 800)
    yield bool(first) and near(first[0], 500), f"1 ms puts the first notch at 500 Hz, found {first}"
    yield near(up.peak(700, 1400), 1000, 100), f"positive feedback rings at {up.peak(700, 1400):.0f} Hz"
    ring = [Response(rig, Feedback=f, **still, **WET).peak(300, 1400) for f in (80, -80)]
    yield near(ring[0], 1000, 100) and not near(ring[1], 1000, 300), f"the sign of Feedback moves the peak: {ring}"


# TRLC-LINKS: REQ-SND-840
def through_zero(rig):
    """The copy runs from Depth ms behind the dry sound to Depth ms before it, around Offset."""
    base = {"Speed": 1, "Wow": 0, "Depth": 2.0}
    dry = Response(rig, Mix=0, **base).late()
    for at, offset, want in ((1.25, 0, 2), (1.75, 0, -2), (1.0, 0, 0), (1.0, 1, 1)):
        got = Response(rig, at, Offset=offset, **base, **WET).late() - dry
        yield abs(got - want) < 0.15, f"copy {got:.2f} ms behind at {at - 1:g} of the cycle, Offset {offset}, wanted {want}"
    still = {"Speed": 1, "Wow": 0, "Depth": 0, "Mix": 50}
    x = tone([440], 1)
    same, gone = (rms(rig.play(x, Invert=i, **still)[0], 0.5) for i in (0, 1))
    yield gone < same - 40, f"Invert cancels at the crossing by {same - gone:.0f} dB"


# TRLC-LINKS: REQ-SND-839
def soon(rig):
    """At its defaults the direct sound is no more than 4 ms late: a player feels more."""
    late = Response(rig, Mix=0).late()
    yield late <= 4, f"direct sound {late:.1f} ms late"


# TRLC-LINKS: REQ-SND-840
def touch(rig):
    """At rest the delay is Manual; loud playing shortens it, with a negative Range lengthens it."""
    base = {"Manual": 3, "Feedback": 0, "Sens": 20, **WET}
    for range_, way in ((30, -1), (-30, 1)):
        soft, loud = (between_dry(rig, a, Range=range_, **base) for a in (0.0002, 0.2))
        yield abs(soft - 3) < 0.3, f"a soft note stays at {soft:.2f} ms"
        yield way * (loud - soft) > 1, f"Range {range_}: a loud note moves it to {loud:.2f} ms"


# TRLC-LINKS: REQ-SND-838, REQ-SND-946
def reaches(rig):
    """The last tenth of Range still moves the delay, both ways, at the ends of Manual."""
    for manual, way in ((8, -1), (5, -1), (0.5, 1)):
        base = {"Manual": manual, "Feedback": 0, "Sens": 36, **WET}
        near_, far = (Response(Loud(rig), **base, Range=way * r).late() for r in (85, 100))
        yield way * (near_ - far) > 0.04 * near_, f"Manual {manual} ms: Range {way * 85} and {way * 100} put a loud note {near_:.2f} and {far:.2f} ms late"


# TRLC-LINKS: REQ-SND-838
class Loud:
    """A rig whose detector is held open by a loud low tone before the pulse."""

    # TRLC-LINKS: REQ-SND-838
    def __init__(self, rig):
        self.rig = rig

    # TRLC-LINKS: REQ-SND-838
    def play(self, x, **values):
        opened = [v + (0.5 if i < 0.46 * FS else 0) for i, v in enumerate(x)]
        return self.rig.play(opened, Release=2000, **values)


# TRLC-LINKS: REQ-SND-838, REQ-SND-946
def never_rests(rig):
    """The sweep moves all the time, also from the longest delay with the whole range."""
    for manual, depth in ((5, 100), (5, 75), (2, 100)):
        places = [Response(rig, 0.5 + 0.25 * k, Manual=manual, Depth=depth, Speed=0.5, Feedback=0, Damp=0, Spread=0, **WET).late() for k in range(9)]
        steps = [abs(b - a) for a, b in zip(places, places[1:], strict=False)]
        yield min(steps) > 0.02 * max(steps) and sum(s < 0.2 * max(steps) for s in steps) < 3, \
            f"Manual {manual} ms, Depth {depth}: every quarter second at {', '.join(f'{p:.1f}' for p in places)} ms"


# TRLC-LINKS: REQ-SND-840
def between_dry(rig, level, **values):
    """Delay in ms of a tone of 100 Hz, from its phase (below one cycle)."""
    f = 100
    x = tone([f], 1.5, level)
    y = rig.play(x, **values)[0]
    part = range(FS, FS + FS // 4)
    w = 2 * math.pi * f / FS
    angles = [math.atan2(sum(v[i] * math.cos(w * i) for i in part), sum(v[i] * math.sin(w * i) for i in part))
              for v in (x, y)]
    return (angles[0] - angles[1]) / (2 * math.pi) % 1 * 1000 / f


# TRLC-LINKS: REQ-SND-840
def phaser(rig):
    """Two notches (four stages) that the sweep moves 170 Hz times 2^2.9 and back; Resonant sharpens."""
    low = Response(rig, Depth=0, Warmth=0).notches(20)
    high = Response(rig, 2.0, Speed=0.25, Depth=80, Warmth=0).notches(20)
    yield len(low) == 2 and near(low[0], 70, 150) and near(low[1], 410, 80), f"at rest notches at {dhz(low)} Hz"
    yield near(high[0], 70 * 2 ** 2.88, 150), f"half a cycle later the first is at {high[0]:.0f} Hz"
    label = "Resonant" if "Resonant" in rig.controls else "Color"
    flat, sharp = (Response(rig, 1.25, Speed=1, Warmth=0, **{label: v}) for v in (0, 1))
    hills = [max(v for _, v in r.curve(200, 8000)) for r in (flat, sharp)]
    yield hills[1] > hills[0] + 2, f"the switch raises the peak by {hills[1] - hills[0]:.1f} dB"


# TRLC-LINKS: REQ-SND-838
def dhz(freqs):
    return ", ".join(f"{f:.0f}" for f in freqs)


# TRLC-LINKS: REQ-SND-840
def stages(rig):
    """Two stages make one notch; the sweep spans Depth times 2.5 octaves to each side of Center."""
    still = {"Speed": 0.01, "Depth": 0, "Feedback": 0, "Center": 900}
    for menu in range(6):
        got = len(Response(rig, Stages=menu, **still).notches(20, 20000))
        yield got == menu + 1, f"{2 * menu + 2} stages make {got} notches"
    moved = [Response(rig, at, Speed=1, Stages=0, Feedback=0, Depth=40, Center=900).notches()[0] for at in (1.25, 1.75)]
    yield near(moved[0], 1800, 120) and near(moved[1], 450, 120), f"Depth 40 sweeps from {moved[1]:.0f} to {moved[0]:.0f} Hz"
    a, b = (Response(rig, 1.0, Speed=1, Stages=1, Feedback=0, Depth=80, Spread=s).notches(side=1) for s in (0, 100))
    yield a != b, "Spread moves the notches of the right side"


# TRLC-LINKS: REQ-SND-838
def lingers(rig):
    """A valve that is biased towards silence rests there: the sound is under its middle level for longer than
    over it, 5 % of the wave at least."""
    e = [10 ** (v / 20) for v in envelope(rig.play(tone([1000], 4, 0.1), Speed=2, Depth=100, Grit=0)[0], 0.005)[200:]]
    middle = (min(e) + max(e)) / 2
    quiet = sum(v < middle for v in e) / len(e)
    yield 0.55 < quiet < 0.7, f"quiet for {quiet:.2f} of the time"


# TRLC-LINKS: REQ-SND-840
def barber(rig):
    """Notches move by Speed octaves per second, up or down, and the right ones lie between the left."""
    for speed in (0.5, -0.5):
        first, later = (Response(rig, at, Speed=speed, Width=15, Depth=100).notches(200, 3000) for at in (1, 2))
        want = [f * 2 ** speed for f in first if 200 < f * 2 ** speed < 3000]
        hit = [any(near(g, w, 70) for g in later) for w in want]
        yield bool(hit) and all(hit), f"at {speed} the notches {dhz(first)} go to {dhz(later)} Hz in a second"
    r = Response(rig, 1, Speed=0.1, Width=15, Depth=100)
    left, right = (r.notches(150, 4000, s) for s in (0, 1))
    gap = min(abs(math.log2(a / b)) for a in left for b in right)
    yield gap > 0.5, f"sides {gap:.2f} octaves apart"
    steps = [math.log2(b / a) for a, b in itertools.pairwise(left)]  # three notches share five octaves
    yield bool(steps) and all(abs(s - 5 / 3) < 0.1 for s in steps), f"the notches of a side at {dhz(left)} Hz"


# TRLC-LINKS: REQ-SND-838
def lamp(rig):
    """A throb with two notches; Vibrato takes the dry sound away and leaves the bend in pitch."""
    mixed, alone = (Response(rig, 1.0, Speed=1, Drive=0, Vibrato=v) for v in (0, 1))
    yield len(mixed.notches(40, 12000)) >= 1, "notches with the direct sound"
    yield len(alone.notches(40, 12000)) == 0, "none without it"
    bend = swing(tracks(rig, Speed=5, Depth=100, Vibrato=1, Drive=0)[0])
    yield 5 < bend < 60, f"Vibrato bends by {bend:.0f} cents"
    slow, quick = (envelope(rig.play(tone([800], 3), Speed=2, Vibrato=1, Lamp=v)[0], 0.01)[100:] for v in (0, 100))
    yield max(slow) - min(slow) != max(quick) - min(quick), "Lamp changes the throb"


# TRLC-LINKS: REQ-SND-838
def sings(rig):
    """Rise keeps a new note still at first and lets the vibrato in later; Shape goes to a triangle."""
    x = silence(0.5) + tone([880], 3)
    y = pitch(rig.play(x, Rise=1500, Depth=50)[0])
    early, late = swing(y[110:150]), swing(y[500:650])
    yield early < 0.3 * late and late > 35, f"bend {early:.0f} cents at first, {late:.0f} later"


# TRLC-LINKS: REQ-SND-838
def long_notes(rig):
    """A note longer than two seconds is one cycle long too, and a triangle bends as far as Depth shows."""
    for tempo, note, seconds_ in ((100, 15, 2.4), (60, 14, 3.0)):
        yield from cycle(seconds_, Sync=note, tempo=tempo)(rig)
    for speed, shape, depth in ((1, 0, 100), (2, 100, 50), (1, 100, 50)):  # at 100 the corners of a triangle ring in the measurement
        got = swing(tracks(rig, 5, Speed=speed, Shape=shape, Depth=depth)[0])
        yield abs(got - depth) < 0.08 * depth, f"Depth {depth} at {speed} Hz, Shape {shape}: {got:.0f} cents"


# TRLC-LINKS: REQ-SND-838
def pitch(y):
    return pitch_track(y, 880)


# TRLC-LINKS: REQ-SND-838
def ring(rig):
    """Sum and difference with the oscillator, and next to nothing of the input."""
    s = Spectrum(rig.play(tone([1000], 2), Mix=100, Freq=330, Shape=0, Sweep=0, Touch=0)[0], 1)
    low, high, through = (s.line(f) for f in (670, 1330, 1000))
    yield min(low, high) > through + 40, f"products stand {min(low, high) - through:.0f} dB over the input"
    s = Spectrum(rig.play(tone([1000], 2), Mix=100, Freq=100, Shape=100, Sweep=0, Touch=0)[0], 1)
    yield s.line(700) > s.line(900) - 20, "Shape 100 multiplies by a square, with its third harmonic"
    y = rig.play(tone([3000], 3), Mix=100, Freq=300, Shape=0, Sweep=12, Rate=1, Touch=0)[0]
    top, bottom = (Spectrum(y, t, t + 0.1).top(3050, 3900) - 3000 for t in (2.2, 2.7))
    yield near(top, 600, 200) and near(bottom, 150, 300), f"Sweep 12 moves the oscillator from {bottom:.0f} to {top:.0f} Hz"
    y = rig.play(tone([3000], 2, 0.4), Mix=100, Freq=300, Shape=0, Sweep=0, Touch=12)[0]
    f = Spectrum(y, 1).top(3050, 3900) - 3000
    yield near(f, 600, 60), f"Touch 12 raises it to {f:.0f} Hz on a loud note"


# TRLC-LINKS: REQ-SND-838
def comes_down(rig):
    """The oscillator is there again at once after Freq, Sweep and Touch together have sent it past all hearing."""
    x = tone([1000], 1.5, 0.4) + tone([1000], 0.5, 0.0004)
    y = rig.play(x, [(round(1.5 * FS), {"Sweep": 0, "Touch": 0})], Mix=100, Freq=4000, Shape=0, Sweep=24, Rate=0.17, Touch=24, Tone=16)[0]
    s = Spectrum(y, 1.6)
    low, high, through = (s.line(f) for f in (3000, 5000, 1000))
    yield min(low, high) > through + 40, f"after Sweep 24 and Touch 24 at 4 kHz the products stand {min(low, high) - through:.0f} dB over the input"


# TRLC-LINKS: REQ-SND-838
def shift(rig):
    """All partials move by the same hertz; the mirror image stays down; the sides go apart."""
    base = {"Mix": 100, "Fine": 0, "Feedback": 0}
    left, right = (Spectrum(y, 1) for y in rig.play(tone([500, 1000], 2), Shift=100, Opposite=1, **base))
    for s, sign in ((left, 1), (right, -1)):
        wanted = min(s.line(f + sign * 100) for f in (500, 1000))
        other = max(s.line(f) for f in (500, 1000, 500 - sign * 100, 1000 - sign * 100))
        yield wanted - other > 35, f"{sign * 100:+d} Hz stands {wanted - other:.0f} dB over the rest"
    s = Spectrum(rig.play(tone([1000], 2), Mix=100, Shift=100, Fine=0, Feedback=60)[0], 1)
    yield s.line(1200) - s.line(1300) > 0 and s.line(1200) > s.line(1100) - 14, "Feedback shifts again and again"


# TRLC-LINKS: REQ-SND-838
def rotor(rig):
    """Horn and drum turn at the rates shown, need seconds to change speed and stop on Brake."""
    label = "Rotor" if "Rotor" in rig.controls else "Speed"
    x = tone([1500], 9)
    base = {"Horn Drum": 100, "Drive": 0, "Accel": 1, "Fast Rate": 6, "Slow Rate": 1}
    fast, slow = (envelope(rig.play(x, **{label: v}, **base)[0], 0.005) for v in (1, 0))
    for e, hz in ((fast, 6), (slow, 1)):
        own, off = (abs(turn(e[1200:1800], f)) for f in (hz, hz * 1.5))
        yield own > 1 and own > 4 * off, f"horn pulses by {own:.1f} dB at {hz} Hz"
    bends = swing(pitch_track(rig.play(x, **{label: 1}, **base)[0], 1500)[1200:])
    yield 20 < bends < 50, f"the horn that comes and goes bends the pitch by {bends:.0f} cents"
    y = envelope(rig.play(x, [(4 * FS, {label: 1})], **{label: 0}, **base)[0], 0.005)
    early, late = (abs(turn(y[a:a + 200], 6)) for a in (820, 1500))
    yield late > 3 * early, f"after the switch the fast pulse grows from {early:.1f} to {late:.1f} dB"
    speed = []
    for accel in (0.5, 4):
        y = envelope(rig.play(x, [(4 * FS, {label: 1})], **{label: 0, **base, "Accel": accel})[0], 0.005)
        speed.append(abs(turn(y[900:1100], 6)))
    yield speed[1] > 3 * speed[0], f"half a second later it pulses at 6 Hz by {speed[0]:.1f} dB with Accel 0.5, {speed[1]:.1f} with 4"
    still = envelope(rig.play(x, [(2 * FS, {label: 2})], **{label: 0}, **base)[0], 0.005)[1700:]
    yield max(still) - min(still) < 0.5, "Brake stops it"
    low = envelope(rig.play(tone([200], 9), **{label: 1, **base, "Horn Drum": 0, "Accel": 4})[0], 0.005)[1200:1800]
    drum, horn = (abs(turn(low, f)) for f in (6 * 0.86, 6))
    yield drum > 0.5 and drum > 3 * horn, f"drum pulses by {drum:.1f} dB at 0.86 of the horn's speed"


# TRLC-LINKS: REQ-SND-838
def rate(levels):
    """How often in a second a level (200 values a second) climbs through its middle."""
    middle = 0.5 * (max(levels) + min(levels))
    climbs = [i + (middle - a) / (b - a) for i, (a, b) in enumerate(pairwise(levels)) if a < middle <= b]
    return 200 * (len(climbs) - 1) / (climbs[-1] - climbs[0])


# TRLC-LINKS: REQ-SND-838
def inertia(rig):
    """The light horn is at two thirds of its new speed after about a second, the heavy drum after three to four; the
    horn runs on longer than it takes to start, for only its bearing brakes it, the drum starts a little slower."""
    shown = {"Slow Rate": 2, "Fast Rate": 9, "Drive": 0, "Accel": 4, "Distance": 0}  # Accel 4: soon at its first speed
    for name, f, horn, share, seconds in (("horn", 1500, 100, 1, (0.9, 1.4)), ("drum", 200, 0, 0.86, (3.8, 3.2))):
        for (start, end), needs in zip(((0, 1), (1, 0)), seconds, strict=True):
            y = rig.play(tone([f], 10), [(5 * FS, {"Rotor": end, "Accel": 1})], Rotor=start, **{**shown, "Horn Drum": horn})[0]
            got = rate(envelope(y, 0.005)[round(200 * (4.4 + needs)):round(200 * (5.6 + needs))]) / share
            left = abs(got - (9 if end else 2)) / 7
            yield abs(left - 1 / math.e) < 0.06, \
                f"{name}: {needs} s after the switch to {'fast' if end else 'slow'} {left:.2f} of the way is left"


# TRLC-LINKS: REQ-SND-840
def crushes(rig):
    """Rate mirrors what lies above half of it, Bits sets the noise, and at the full rate and 16 bits
    the sound passes."""
    base = {**WET, "Smooth": 0, "Sweep": 0, "Drive": 0}
    low = Spectrum(rig.play(tone([1000], 2, 0.3), Rate=8, Bits=16, **base)[0], 1)
    image = low.line(7000) - low.line(1000)
    yield image > -25, f"at 8 kHz the mirror tone of 1 kHz stands at {image:.0f} dB"
    clean = Spectrum(rig.play(tone([1000], 2, 0.3), Rate=8, Bits=16, **{**base, "Smooth": 100})[0], 1)
    yield clean.line(7000) - clean.line(1000) < image - 20, "Smooth takes it away"
    noise = [Spectrum(rig.play(tone([997], 2, 0.5), Rate=48, Bits=b, **base)[0], 1).beside([997], 50, (60, 20000)) for b in (4, 8, 12)]
    steps = [a - b for a, b in zip(noise, noise[1:], strict=False)]
    yield all(abs(s - 24) < 5 for s in steps), f"4, 8 and 12 bits leave {[round(n) for n in noise]} dB: 6 per bit"
    x = tone([440, 3000], 2, 0.4)
    a, b = (Spectrum(v, 1) for v in (x, rig.play(x, Rate=48, Bits=16, **base)[0]))
    yield all(abs(a.line(f) - b.line(f)) < 0.5 for f in (440, 3000)), "48 kHz and 16 bits keep the level"
    yield b.beside([440, 3000], 50, (60, 20000)) < -80, f"and add nothing ({b.beside([440, 3000], 50, (60, 20000)):.0f} dB)"
    y = rig.play(tone([3000], 5, 0.3), Rate=6, Bits=16, Sync=QUARTER, tempo=150, **{**base, "Sweep": 1})[0]
    turns = [[Spectrum(y, 2 + 0.2 * k + d, 2.05 + 0.2 * k + d).band(8000, 20000) for k in range(8)] for d in (0.05, 0.1)]
    yield min(abs(p - q) for t in turns[:1] for p, q in zip(t, t[1:], strict=False)) > 3, "Sweep moves the mirror tones within half a beat"
    yield max(abs(p - q) for t in turns for p, q in zip(t, t[2:], strict=False)) < 2, "and is back after a beat"


# TRLC-LINKS: REQ-SND-840
def gain_at(rig, partial, **values):
    """dB at a partial (Hz, level) that sounds beside a low note of the same level."""
    f, level = partial
    y = rig.play(tone([110, f], 2, level), **values)[0]
    return Spectrum(y, 1).line(f) - db(level) + 3


# TRLC-LINKS: REQ-SND-840
def dug(rig):
    """Four stages cut at 0.41 and 2.41 times their centre: at rest around Rest, Range octaves further when
    played hard, up or down."""
    base = {"Rest": 700, "Feedback": 0, "Mix": 50, "Sens": 36}
    got = Response(rig, **{**base, "Sens": -6}).notches(60, 12000)
    yield len(got) == 2 and near(got[0], 290, 80) and near(got[1], 1690, 80), f"at rest notches at {dhz(got)} Hz"
    for octaves in (2, -2):
        f = 1690 * 2 ** octaves
        soft, loud = (gain_at(rig, (f, a), Range=octaves, **base) for a in (0.0002, 0.1))
        yield loud < soft - 12, f"Range {octaves}: hard playing cuts {f:.0f} Hz by {soft - loud:.0f} dB more"
    late = []
    for release in (50, 1500):
        x = tone([110], 1, 0.1) + tone([1690], 1.5, 0.0005)
        e = envelope(rig.play(x, Range=2, Release=release, **base)[0], 0.02)[52:]
        late.append(next((i for i, v in enumerate(e) if v < e[2] - 6), len(e)) * 20)
    yield late[1] > 3 * late[0], f"the notch is back {late[0]} ms after a note at Release 50, {late[1]} at 1500"


# TRLC-LINKS: REQ-SND-838
def excited(rig):
    """Hard playing changes speed by Touch Speed octaves."""
    still = {"Speed": 4, "Depth": 60, "Touch Depth": 0, **EXCITED}
    for octaves, level, hz in ((1, 0.0002, 4), (1, 0.1, 8), (-1, 0.0002, 4), (-1, 0.1, 2)):
        e = envelope(rig.play(tone([1000], 5, level), **still, **{"Touch Speed": octaves})[0], 0.005)[400:]
        own, other = (abs(turn(e, f)) for f in (hz, hz * 1.5))
        yield own > 1 and own > 4 * other, f"Touch Speed {octaves}, level {level}: pulses at {hz} Hz"


# TRLC-LINKS: REQ-SND-838
def stirred(rig):
    """Hard playing changes depth by Touch Depth: from nothing to full, or from 80 % to nothing."""
    for deeper, level, least, most in ((100, 0.0002, 0, 2), (100, 0.1, 18, 99), (-100, 0.0002, 12, 16), (-100, 0.1, 0, 2)):
        depth = 0 if deeper > 0 else 80
        y = rig.play(tone([1000], 3, level), Speed=2, Depth=depth, **EXCITED, **{"Touch Speed": 0, "Touch Depth": deeper})[0]
        e = envelope(y, 0.005)[200:]
        got = max(e) - min(e)
        yield least <= got <= most, f"Touch Depth {deeper}, level {level}: {got:.0f} dB, wanted {least} to {most}"


# TRLC-LINKS: REQ-SND-838
def others(rig):
    """Every note is repeated after a time of its own, up to Loose, unlike on the two sides, a few cents off."""
    notes = 8
    x = [v for _ in range(notes) for v in then(ping(500, 0.04, 0.3), 0.4)]
    late = []
    for y in rig.play(x, Loose=40, Tuning=0, **WET):
        e = envelope(y, 0.001)
        late.append([max(range(100), key=lambda i, n=n: e[400 * n + i]) - 20 for n in range(1, notes)])
    left, right = late
    yield all(10 <= v <= 56 for v in left + right), f"copies {left} and {right} ms late"
    yield all(max(s) - min(s) > 12 for s in late), "a time of its own for every note"
    yield sum(abs(a - b) > 3 for a, b in zip(left, right, strict=True)) > 3, "the two players differ"
    still = [v for y in rig.play(x, Loose=0, Tuning=0, **WET) for e in [envelope(y, 0.001)]
             for n in range(1, notes) for v in [max(range(100), key=lambda i, n=n, e=e: e[400 * n + i]) - 20]]
    yield max(still) - min(still) <= 2, f"Loose 0 keeps them together ({min(still)} to {max(still)} ms)"
    bends = [swing(tracks(rig, 8, Tuning=t, **WET)[0]) for t in (0, 20)]
    yield bends[0] < 0.6 and 10 < bends[1] < 24, f"Tuning 20 drifts by {bends[1]:.0f} cents, 0 by {bends[0]:.1f}"


# TRLC-LINKS: REQ-SND-838
def scans(rig):
    """Vibrato deepens from V1 to V3 as more of the line is scanned: 48 samples there and back at 6.9 Hz make
    24 cents, a little more with the line's own delay. Chorus is the same beside the direct sound."""
    got = [swing(tracks(rig, Mode=m, Drive=0, Speed=6.9)[0]) for m in (0, 2, 4)]
    yield all(abs(g / (9 * (k + 1)) - 1) < 0.3 for k, g in enumerate(got)), f"V1 to V3 bend by {[round(g) for g in got]} cents"
    alone, beside = (Response(rig, 1.0, Mode=m, Drive=0, Speed=2).impulse[0] for m in (4, 5))
    yield abs(beside[0]) > 5 * abs(alone[0]), "the chorus lets the direct sound through"
    left, right = (turn(t, 5) for t in tracks(rig, Mode=4, Drive=0, Speed=5, Spread=100))
    yield abs(between(right, left) - 0.25) < 0.05, "Spread 100 turns the right wheel a quarter"


CHORUS = {"Mix": 100, "Speed": 1}
TABLE = {
    "modulation/classic_chorus": [*sweeps(), wobble({100: 22, 50: 11}, **CHORUS), apart(0.25, 1, Spread=100, **CHORUS),
                                  apart(0, 1, Spread=0, **CHORUS)],
    "modulation/bucket_chorus": [*sweeps(), wobble({100: 48, 50: 13}, **CHORUS), apart(0.25, 1, Width=100, **CHORUS),
                                 apart(0, 1, Width=0, **CHORUS)],
    "modulation/still_chorus": [counter],
    "modulation/drift_chorus": [independent],
    "modulation/eight_voice_chorus": [voices],
    "modulation/string_ensemble": [three_lines],
    "modulation/classic_flanger": [*sweeps(), flange, never_rests],
    "modulation/tape_flanger": [*sweeps(Wow=0), through_zero, soon],
    "modulation/touch_flanger": [touch, reaches],
    "modulation/four_stage_phaser": [*sweeps(), phaser],
    "modulation/stage_phaser": [*sweeps(), stages],
    "modulation/barber_phaser": [barber],
    "modulation/lamp_phaser": [*sweeps(), lamp],
    "modulation/pitch_vibrato": [*sweeps(), wobble({50: 50, 25: 25}, Speed=5, Shape=0), wobble({50: 50, 25: 25}, Speed=2, Shape=0),
                                 sings, long_notes],
    "modulation/bias_tremolo": [*sweeps(), pulse(8.1, Depth=65, Speed=2, Grit=0, f=100), darker, lingers],
    "modulation/optical_tremolo": [*sweeps(), pulse(12, Depth=75, Speed=2, **{"Cell Lag": 5}), halves],
    "modulation/harmonic_tremolo": [*sweeps(), opposite(100, 4000, Speed=1, Depth=80)],
    "modulation/pattern_tremolo": [steps],
    "modulation/auto_pan": [*sweeps(Doppler=0), pans],
    "modulation/ring_modulator": [ring, comes_down],
    "modulation/frequency_shifter": [shift],
    "modulation/rotary_speaker": [rotor, inertia],
    "modulation/bit_crusher": [crushes],
    "modulation/touch_phaser": [dug],
    "modulation/touch_tremolo": [excited, stirred],
    "modulation/loose_doubler": [others],
    "modulation/scanner_vibrato": [cycle(0.25, Speed=4), scans],
}

if __name__ == "__main__":
    sys.exit(main(TABLE, sys.argv[1:]))
