#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
"""What makes each delay itself: when, where and how loud its repeats are, and what every pass does.

  python3 library/test/fx_time_test.py [SOUND ...]"""
import math
import sys

from fx_checks import (
    QUARTER,
    Response,
    centre,
    dbs,
    ducks,
    ends,
    held,
    near,
    swing,
    taps,
    turn,
)
from fx_rig import main
from fx_signal import (
    FS,
    Spectrum,
    burst,
    db,
    envelope,
    impulse,
    ping,
    pitch_track,
    plucked,
    rising,
    rms,
    silence,
    then,
    tone,
)

TEMPO = 150.0  # a quarter is 400 ms
WET = {"Mix": 100, "Feedback": 0}
# Settings that leave the first repeat alone on its nominal place.
STILL = {"chorus_delay": {"Depth": 0}, "bucket_delay": {"Mod": 0}, "pulse_delay": {"Pulse": 0},
         "ping_pong_delay": {"Swing": 0}, "tape_echo": {"Wow Flutter": 0},
         "lofi_delay": {"Jitter": 0, "Rate": 32, "Bits": 14}, "filter_delay": {"Sweep": 0, "Touch": 0},
         "three_head_echo": {"Wow Flutter": 0, "Heads": 1}, "pitch_delay": {"Interval": 0},
         "digital_delay": {}, "dual_delay": {"Right": 6}, "hold_delay": {}, "smear_delay": {"Smear": 0, "Mod": 0}}
# What else must be off for the repeats to fall by Feedback alone.
EVEN = {"ping_pong_delay": {}, "pitch_delay": {"Interval": 0}, "dual_delay": {"Right": 6, "Cross": 0},
        "filter_delay": {"Sweep": 0, "Filter": 600, "Resonance": 0}}


# TRLC-LINKS: REQ-SND-832
def still(rig):
    return STILL.get(rig.sound.path.stem, {})


# TRLC-LINKS: REQ-SND-832
def first_repeat(rig, seconds=1.0, **values):
    """Time in ms of the first sample above half the peak after an impulse, over both sides."""
    y = rig.play(impulse(seconds), **{**WET, **still(rig), **values})
    both = [max(abs(v) for v in frame) for frame in zip(*y, strict=True)]
    half = max(0.001, 0.5 * max(both))
    return next((i for i, v in enumerate(both) if v > half), 0) * 1000 / FS


# TRLC-LINKS: REQ-SND-832
def repeats(rig):
    """Time and Sync give the repeat time they name, within 2 % (filters in the loop delay too)."""
    for ms in (150, 600):
        got = first_repeat(rig, Time=ms)
        yield abs(got - ms) < 0.02 * ms, f"Time {ms} ms repeats after {got:.1f} ms"
    got = first_repeat(rig, Sync=QUARTER, tempo=TEMPO)
    yield abs(got - 400) < 8, f"a quarter note at 150 bpm repeats after {got:.1f} ms"


# TRLC-LINKS: REQ-SND-832
def falls(rig):
    """Every repeat is Feedback times the one before, within 2 dB for what the loop's filters take."""
    values = {**still(rig), **EVEN.get(rig.sound.path.stem, {})}
    for percent in (30, 70):
        y = rig.play(then(ping(600), 1.4), **{**values, "Mix": 100, "Time": 300, "Feedback": percent})
        passes = [max(a, b) for a, b in zip(*(taps(c, (0.3, 0.6, 0.9)) for c in y), strict=True)]
        want = db(percent / 100)
        steps = [b - a for a, b in zip(passes, passes[1:], strict=False)]
        if rig.sound.path.stem == "ping_pong_delay":  # one pass takes both sides
            steps = [passes[2] - passes[0]]
        yield all(-2 < s - want < 1 for s in steps), f"Feedback {percent}: repeats fall by {dbs(steps)}, wanted {want:.1f} dB"
    y = rig.play(then(ping(600), 1.4), **{**values, "Mix": 100, "Time": 300, "Feedback": 0})[0]
    yield rms(y, 0.75, 1.3) < -70, "Feedback 0 leaves one repeat"


# TRLC-LINKS: REQ-SND-832
def figure_falls(rig):
    """The figure of four taps comes back Feedback times as loud, within 2 dB for the loop's filters."""
    for percent in (30, 80):
        y = rig.play(then(ping(600), 2.4), Mix=100, Time=600, Pattern=0, Shape=0, Feedback=percent, **{"High Cut": 16})[0]
        first, second, third = (rms(y, at, at + 0.6) for at in (0.13, 0.73, 1.33))
        want = db(percent / 100)
        yield all(-2 < s - want < 0.5 for s in (second - first, third - second)), (
            f"Feedback {percent}: the figure falls by {second - first:.1f} and {third - second:.1f} dB, wanted {want:.1f}")


# TRLC-LINKS: REQ-SND-832
def darkens(knob, dull, clear):
    """A check that the setting `dull` takes at least 3 dB more treble than bass off each pass, `clear` not."""
    def check(rig):
        for value, dark in ((dull, True), (clear, False)):
            loss = []
            for f in (500, 5000):
                y = rig.play(then(ping(f), 1), **{**still(rig), "Mix": 100, "Time": 300, "Feedback": 90, knob: value})
                a, b = (max(p) for p in zip(*(taps(c, (0.3, 0.6)) for c in y), strict=True))
                loss.append(a - b)
            got = loss[1] - loss[0]
            yield (got > 3) == dark, f"{knob} {value}: every pass loses {got:.1f} dB more at 5 kHz than at 500 Hz"
    return check


# TRLC-LINKS: REQ-SND-832
def thins(rig):
    """Low Cut takes bass out of the repeats."""
    levels = [rms(rig.play(then(ping(100, 0.1), 1), **{**still(rig), **WET, "Time": 300, "Low Cut": c})[0], 0.3, 0.45)
              for c in (20, 1000)]
    yield levels[1] < levels[0] - 9, f"Low Cut 1000 Hz takes {levels[0] - levels[1]:.0f} dB off 100 Hz"


# TRLC-LINKS: REQ-SND-834
def stays(rig):
    """The loop holds what is in it; a new note joins only with Overdub."""
    yield from held(rig, "Hold")
    x = then(ping(300, 0.1), 2) + then(ping(900, 0.1), 2)
    for over, wanted in ((0, False), (1, True)):
        y = rig.play(x, [(FS // 2, {"Hold": 1})], Mix=100, Time=500, Overdub=over)[0]
        s = Spectrum(y, 2.45, 2.65)
        yield (s.line(900) > s.line(300) - 25) == wanted, f"Overdub {over}: a new note {'joins' if wanted else 'stays out'}"


# TRLC-LINKS: REQ-SND-832
def width(rig):
    """Width 0 makes the repeats mono, 100 leaves the sides alone; a side repeats on its own side."""
    x = [then(ping(500), 0.6), silence(0.6)]
    left, right = rig.play(x, Time=300, Width=100, **WET)
    yield rms(left, 0.3, 0.33) > rms(right, 0.3, 0.33) + 60, "the left side repeats on the left"
    left, right = rig.play(x, Time=300, Width=0, **WET)
    yield abs(rms(left, 0.3, 0.33) - rms(right, 0.3, 0.33)) < 0.1, "Width 0 repeats in the middle"


# TRLC-LINKS: REQ-SND-832
def fractions(rig):
    """The right side repeats at the fraction the menu shows; Cross feeds the other side."""
    for menu, part in enumerate((1 / 4, 1 / 3, 3 / 8, 1 / 2, 2 / 3, 3 / 4, 1, 0.618)):
        left, right = Response(rig, 0.1, Time=200, Right=menu, **WET).impulse
        a, b = (max(range(len(y)), key=lambda i, y=y: abs(y[i])) * 1000 / FS for y in (left, right))
        yield abs(a - 200) < 3 and abs(b - 200 * part) < 3, f"Right {menu}: {a:.1f} and {b:.1f} ms, wanted 200 and {200 * part:.1f}"
    x = [then(ping(600), 1.2), silence(1.2)]
    for cross, side in ((0, 0), (100, 1)):
        y = rig.play(x, Mix=100, Time=400, Right=3, Feedback=70, Cross=cross)
        at = 0.8 if side == 0 else 0.6
        yield rms(y[side], at, at + 0.03) > rms(y[1 - side], at, at + 0.03) + 40, f"Cross {cross}: the second repeat is on side {side}"
    left, right = rig.play(then(ping(600), 0.6), Time=200, Right=6, Balance=0, **WET)
    yield rms(left, 0.2, 0.23) > rms(right, 0.2, 0.23) + 60, "Balance 0 leaves the left line"


# TRLC-LINKS: REQ-SND-832
def jumps(rig):
    """The first repeat is left, the second right, and so on; Width 0 keeps them in the middle."""
    x = then(ping(600), 1.4)
    left, right = rig.play(x, Mix=100, Time=300, Feedback=80, Width=100)
    for k in (1, 2, 3, 4):
        apart = rms(left, 0.3 * k, 0.3 * k + 0.03) - rms(right, 0.3 * k, 0.3 * k + 0.03)
        yield apart * (1 if k % 2 else -1) > 40, f"repeat {k} stands {apart:.0f} dB more to the left"
    left, right = rig.play(x, Mix=100, Time=300, Feedback=80, Width=0)
    yield abs(rms(left, 0.3, 0.33) - rms(right, 0.3, 0.33)) < 0.1, "Width 0 stays in the middle"
    late = first_repeat(rig, Time=300, Swing=50)
    yield abs(late - 399) < 5, f"Swing 50 puts the first repeat at {late:.0f} ms, wanted 399"


# TRLC-LINKS: REQ-SND-832
def chip(rig):
    """The longer the time, the slower the clock and the darker the repeat."""
    curves = [Response(rig, 0.1, Time=ms, Mod=0, Grit=0, **WET) for ms in (100, 200)]
    high = [c.curve(5000, 5100)[0][1] - c.curve(500, 510)[0][1] for c in curves]
    bright, dark = (Spectrum(rig.play(then(ping(4000), 1.2), Time=ms, Mod=0, **WET)[0]).line(4000) for ms in (150, 750))
    yield dark < bright - 6, f"4 kHz falls by {bright - dark:.0f} dB from 150 to 750 ms ({dbs(high)})"
    yield from bends(3, 12, Rate=1, Mod=100, Time=200)(rig)


# TRLC-LINKS: REQ-SND-832
def bends(least, most, **values):
    """A check that the first repeat of a steady tone wavers by least..most cents."""
    def check(rig):
        y = rig.play(tone([880], 6), **{**WET, **values})[0]
        got = swing(pitch_track(y, 880)[200:])
        yield least <= got <= most, f"repeats waver by {got:.1f} cents with {values}, wanted {least} to {most}"
    return check


# TRLC-LINKS: REQ-SND-832
def tape_moves(parts, **values):
    """A check that a tape at full Wow Flutter wavers in each of its ways: `parts` gives for the drift (slower than
    2 Hz) and for each steady rate in Hz how many cents it moves at least."""
    def check(rig):
        track = pitch_track(rig.play(tone([880], 12), **{**WET, **values, "Wow Flutter": 100})[0], 880)[200:]
        slow = [sum(track[i:i + 80]) / 80 for i in range(len(track) - 80)]
        for part, least in parts.items():
            got = swing(slow) if part == "drift" else 2 * abs(turn(track, part))
            yield got > least, f"{part}{'' if part == 'drift' else ' Hz'} moves the pitch by {got:.1f} cents, wanted {least}"
    return check


# TRLC-LINKS: REQ-SND-832
def drifts(rig):
    """The two sides bend against each other."""
    y = rig.play(tone([880], 6), Time=100, Depth=100, Rate=1, **WET)
    left, right = (turn(pitch_track(c, 880)[200:], 1) for c in y)
    yield abs(left + right) < 0.1 * abs(left) and abs(left) > 5, f"sides bend by {abs(left):.0f} cents in opposite motion"


# TRLC-LINKS: REQ-SND-832
def inside(rig):
    """The filter stands where it is set, of the kind that is set, and goes round with every pass."""
    base = {"Sweep": 0, "Touch": 0, "Resonance": 80, "Time": 100, **WET}
    for cut in (400, 2000):
        got = Response(rig, 0.1, Filter=cut, Type=1, **base).peak(100, 9000)
        yield near(got, cut), f"band-pass at {got:.0f} Hz, set to {cut}"
    lo, hi = ([Response(rig, 0.1, Filter=900, Type=k, **base).curve(f, f * 1.1)[0][1] for f in (150, 5400)] for k in (0, 2))
    yield lo[0] > lo[1] + 20 and hi[1] > hi[0] + 20, "Low Pass and High Pass are what they say"
    y = rig.play(burst(6, 0), Filter=900, Type=1, Sweep=100, Rate=0.5, Touch=0, Resonance=80, Time=100, **WET)[0]
    tops = [Spectrum(y, t, t + 0.1).band(1500, 6000) - Spectrum(y, t, t + 0.1).band(100, 500) for t in (2.55, 3.55)]
    yield abs(tops[0] - tops[1]) > 15, f"Sweep moves the balance by {abs(tops[0] - tops[1]):.0f} dB"
    x = tone([300, 3000], 1, 0.02), tone([300, 3000], 1, 0.4)
    soft, loud = (Spectrum(rig.play(s, Filter=300, Type=1, Sweep=0, Touch=100, Time=100, **WET)[0], 0.5) for s in x)
    gain = (loud.line(3000) - loud.line(300)) - (soft.line(3000) - soft.line(300))
    yield gain > 6, f"Touch opens the filter by {gain:.0f} dB on a loud note"


# TRLC-LINKS: REQ-SND-832
def climbs(y, start, end):
    """The slope of the frequency in octaves per second between two times, from its two thirds."""
    third = (end - start) / 3
    a, b = (Spectrum(y, t, t + third).top(150, 9000) for t in (start, end - third))
    return math.log2(b / a) / (2 * third)


# TRLC-LINKS: REQ-SND-832
def backwards(rig):
    """A rising tone comes back falling; the second pass turns it round again."""
    x = then(rising((400, 1600), 0.35), 2.4)
    y = rig.play(x, Time=500, Feedback=80, Mix=100, Edge=100, **{"High Cut": 16})[0]
    e = envelope(y, 0.05)
    at = 0.05 * max(range(4, 20), key=lambda i: sum(10 ** (v / 10) for v in e[i:i + 6]))
    first = climbs(y, at, at + 0.3)
    yield first < -2, f"a tone that rises by 5.7 octaves a second comes back at {first:.1f}"
    plain = climbs(rig.play(x, Mix=0)[0], 0.02, 0.33)
    yield plain > 4, "and rises in the direct sound"


# TRLC-LINKS: REQ-SND-832
def between(rig):
    """The plain repeats come at Time, the grains later than that: by a quarter of the way that they travel, on the
    average over the moments at which a note may come."""
    for grain, pitch, speed in ((60, 3, 3), (240, 3, 3), (200, 1, 2)):
        for plain, want in ((100, 500), (0, 500 + 0.25 * speed * grain)):
            values = {"Time": 500, "Feedback": 0, "Grain": grain, "Pitch": pitch, "Plain": plain, "High Cut": 16, **WET}
            starts = [0.2 + 0.031 * k for k in range(12)]
            powers = [[10 ** (v / 10) for v in envelope(rig.play(silence(t) + ping(800, 0.02) + silence(1.5), **values)[0][round(t * FS):], 0.001)]
                      for t in starts]
            got = sum(i * p for row in powers for i, p in enumerate(row)) / sum(map(sum, powers)) - 10
            yield abs(got - want) < 0.05 * want, f"Grain {grain}, Pitch {pitch}, Plain {plain}: heard after {got:.0f} ms, wanted {want:.0f}"


# TRLC-LINKS: REQ-SND-832
def grains(rig):
    """The grains have the pitch of the menu, and run backwards unless Forward is on."""
    for menu, ratio in enumerate((0.5, 1, 1.5, 2, 4)):
        y = rig.play(tone([500], 3), Pitch=menu, Plain=0, Time=300, **WET, **{"High Cut": 16})[0]
        got = Spectrum(y, 1).top(200, 2500)
        yield near(got, 500 * ratio, 15), f"Pitch {menu}: {got:.0f} Hz, wanted {500 * ratio:.0f}"
    x = then(rising((400, 800), 0.4), 1.6)
    for forward, sign in ((0, -1), (1, 1)):
        y = rig.play(x, Pitch=1 if not forward else 2, Forward=forward, Grain=400, Plain=0, Time=500, **WET, **{"High Cut": 16})[0]
        e = envelope(y, 0.02)
        at = 0.02 * max(range(10, 60), key=lambda i: sum(10 ** (v / 10) for v in e[i:i + 8]))
        got = climbs(y, at, at + 0.16)
        yield got * sign > 0.7, f"Forward {forward}: a rising tone comes back with {got:.1f} octaves a second"


# TRLC-LINKS: REQ-SND-832
def memory(rig):
    """Rate folds what lies above half of it, Bits sets the noise, Smooth filters both."""
    base = {"Time": 100, "Jitter": 0, "Mix": 100, "Feedback": 0}
    x = tone([1000], 2, 0.3)
    rough, smooth = (Spectrum(rig.play(x, Rate=8, Bits=14, Smooth=s, **base)[0], 1) for s in (0, 100))
    image = rough.line(7000) - rough.line(1000)
    yield image > -30, f"at 8 kHz the first image of 1 kHz stands at {image:.0f} dB"
    yield smooth.line(7000) < rough.line(7000) - 25, "Smooth takes it away"
    noise = [Spectrum(rig.play(x, Rate=32, Bits=b, Smooth=100, **base)[0], 1).beside([1000], 10, (100, 12000)) for b in (6, 12)]
    yield noise[0] > noise[1] + 20, f"6 bits leave {noise[0]:.0f}, 12 bits {noise[1]:.0f} dB beside the tone"


# TRLC-LINKS: REQ-SND-832
def stairs(rig):
    """Every repeat is one interval further; Plain First lets the first one keep its pitch."""
    x = then(ping(300, 0.25), 2.4)
    for plain in (0, 1):
        y = rig.play(x, Time=500, Feedback=90, Mix=100, Interval=7, Fine=0, **{"Plain First": plain, "High Cut": 16})[0]
        for k in (1, 2, 3):
            got, want = Spectrum(y, 0.5 * k, 0.5 * k + 0.25).top(200, 3000), 300 * 2 ** (7 * (k - plain) / 12)
            yield near(got, want, 25), f"Plain First {plain}, repeat {k}: {got:.0f} Hz, wanted {want:.0f}"


# TRLC-LINKS: REQ-SND-832, REQ-SND-836
def steady(f, semitones, **values):
    """A check that a steady note is shifted without flutter: what lies beside its partials is 25 dB down, as
    much as REQ-SND-836 asks of single notes."""
    def check(rig):
        x = tone([f * k for k in (1, 2, 3)], 3, 0.06)
        got = Spectrum(rig.play(x, **values)[0], 1).beside([f * k * 2 ** (semitones / 12) for k in (1, 2, 3)], 5, (40, 12000))
        yield got < -25, f"{f} Hz moved by {semitones} semitones: {got:.0f} dB beside its partials"
    return check


# TRLC-LINKS: REQ-SND-832
def throbs(rig):
    """So many pulses per repeat as shown, on opposite sides with Pan."""
    x = tone([1000], 5)
    base = {"Time": 500, "Pulse": 80, "Soft": 100, **WET}
    for n in (2, 4, 8):
        e = envelope(rig.play(x, Pulses=n, Pan=0, **base)[0], 0.005)[400:]
        own, other = (abs(turn(e, f)) for f in (2 * n, 3 * n))
        yield own > 1 and own > 4 * other, f"{n} pulses in 500 ms: {own:.1f} dB at {2 * n} Hz"
    left, right = (turn(envelope(y, 0.005)[400:], 8) for y in rig.play(x, Pulses=4, Pan=100, **base))
    yield abs(left + right) < 0.2 * abs(left), "Pan 100 swings from side to side"


# TRLC-LINKS: REQ-SND-832
def rhythm(rig):
    """The four taps stand where each pattern puts them, the first and third left, the others right."""
    # of 16 steps: dotted ones are 3 long, a tresillo is 3 + 3 + 2
    places = [(1 / 4, 1 / 2, 3 / 4), (1 / 6, 1 / 2, 2 / 3), (3 / 16, 6 / 16, 9 / 16), (3 / 16, 6 / 16, 8 / 16),
              (1 / 2, 3 / 4, 7 / 8), (1 / 8, 5 / 16, 7 / 12)]
    x = then(ping(800, 0.01), 1.1)
    for pattern, wanted in enumerate(places):
        y = rig.play(x, Mix=100, Feedback=0, Time=800, Pattern=pattern, Shape=0, Spread=0)[0]
        e = envelope(y, 0.01)
        heard = [i * 0.01 for i, v in enumerate(e) if v > max(e) - 12 and v >= max(e[max(0, i - 2):i + 3])]
        want = [0.8 * p for p in (*wanted, 1)]
        yield len(heard) == 4 and all(abs(a - b) < 0.02 for a, b in zip(heard, want, strict=True)), \
            f"pattern {pattern}: taps at {[round(h * 1000) for h in heard]}, wanted {[round(w * 1000) for w in want]} ms"
    for shape, sign in ((-100, -1), (100, 1)):
        y = rig.play(x, Mix=100, Feedback=0, Time=800, Pattern=0, Shape=shape, Spread=0)[0]
        a, b = taps(y, (0.2, 0.8))
        yield sign * (b - a) > 9, f"Shape {shape}: the last tap is {b - a:.0f} dB louder than the first"
    left, right = rig.play(x, Mix=100, Feedback=0, Time=800, Pattern=0, Shape=0, Spread=100)
    yield taps(left, (0.2,))[0] > taps(right, (0.2,))[0] + 20 and taps(right, (0.4,))[0] > taps(left, (0.4,))[0] + 20, \
        "first tap left, second right"


# TRLC-LINKS: REQ-SND-832
def smears(rig):
    """Each pass spreads over a longer time; Smear 0 leaves clean repeats."""
    lengths = {}
    for smear in (0, 100):
        y = rig.play(impulse(1.8), Smear=smear, Mod=0, Time=500, Feedback=90, Mix=100)[0]
        lengths[smear] = [spread(y, t - 0.1, t + 0.35) for t in (0.5, 1.0)]
    a, b = lengths[100]
    yield max(lengths[0]) < 2, f"Smear 0 keeps repeats {max(lengths[0]):.1f} ms long"
    yield a > 5 and b > 1.3 * a, f"Smear 100: the first is {a:.0f} ms long, the second {b:.0f}"
    y = rig.play(impulse(1.0), Smear=100, Mod=0, Time=500, Feedback=0, Mix=100)[0]
    middle_ = centre(y, 0.3, 0.9) * 1000
    yield abs(middle_ - 500) < 25, f"the middle of the blur stands at {middle_:.0f} ms, Time 500"


# TRLC-LINKS: REQ-SND-832
def spread(y, start, end):
    """How far the energy lies from its centre, in ms."""
    c = centre(y, start, end)
    part = [((i / FS - c) ** 2, y[i] ** 2) for i in range(round(start * FS), round(end * FS))]
    return 1000 * math.sqrt(sum(d * v for d, v in part) / (sum(v for _, v in part) + 1e-20))


# TRLC-LINKS: REQ-SND-832
def bowed(rig):
    """The repeat of a note begins without its pick: its first 30 ms stay 15 dB under the direct note,
    and it is up after Swell. 15 dB hides an attack under a tone of the same note."""
    x = [a + b for a, b in zip(then(plucked([196], 1.2, 0.3), 2.4), silence(1.2) + plucked([262], 1.2, 0.3), strict=True)]
    base = {"Time": 300, "Swell": 200, "Feedback": 0, "Sens": 0}
    dry, wet = rig.play(x, Mix=0, **base)[0], rig.play(x, Mix=100, **base)[0]
    for at in (0.0, 1.2):
        pick = rms(wet, at + 0.29, at + 0.33) - rms(dry, at, at + 0.03)
        yield pick < -15, f"the pick of the note at {at:g} s comes back at {pick:.0f} dB"
        open_ = rms(wet, at + 0.6, at + 0.9) - rms(dry, at + 0.3, at + 0.6)
        yield abs(open_) < 6, f"the note itself at {open_:.0f} dB"
    swelled = rig.play(x, Mix=0, **{**base, "Swell Dry": 1})[0]
    yield rms(swelled, 0, 0.03) < rms(dry, 0, 0.03) - 12, "Swell Dry takes the pick off the direct sound"


# TRLC-LINKS: REQ-SND-832
def comes_back(rig):
    """A note that stops at once ends Time later in the repeat, within 5 ms, and each repeat is Feedback times the
    one before, within 1 dB for the filters of the loop at 600 Hz."""
    x = tone([600], 0.5, 0.2) + silence(2.1)
    base = {"Swell": 30, "Sens": 12, "Mix": 100}
    for ms in (400, 700):
        y = rig.play(x, Time=ms, Feedback=0, **base)[0]
        e = envelope(y, 0.001)
        loud = max(e[ms + 300:ms + 450])
        last = max(k for k, v in enumerate(e) if v > loud - 6) + 1
        yield abs(last - 500 - ms) < 5, f"Time {ms}: the repeat ends {last - 500} ms after the note"
    for percent in (30, 70):
        y = rig.play(x, Time=600, Feedback=percent, **base)[0]
        steps = [rms(y, 0.6 * (k + 1) + 0.3, 0.6 * (k + 1) + 0.45) - rms(y, 0.6 * k + 0.3, 0.6 * k + 0.45) for k in (1, 2)]
        yield all(abs(s - db(percent / 100)) < 1 for s in steps), f"Feedback {percent}: repeats fall by {dbs(steps)} dB"


# TRLC-LINKS: REQ-SND-832
def machine(rig):
    """A new time glides like a motor, and Drive bends the sound on the way in."""
    y = rig.play(tone([110], 3), [(2 * FS, {"Time": 300})], **{**still(rig), **WET, "Time": 200})[0]
    low = min(pitch_track(y, 110)[405:440])
    yield low < -200, f"a longer time bends the pitch down by {-low:.0f} cents"
    clean, bent = (Spectrum(rig.play(tone([300], 2, 0.3), Time=100, Drive=d, **{"Wow Flutter": 0}, **WET)[0], 1) for d in (0, 100))
    more = (bent.line(900) - bent.line(300)) - (clean.line(900) - clean.line(300))
    yield more > 12, f"Drive raises the third harmonic by {more:.0f} dB"


# TRLC-LINKS: REQ-SND-832
def heads(rig):
    """The heads in use play at once, twice and three times Time."""
    x = then(ping(800, 0.01), 0.7)
    for value, on in ((1, "100"), (2, "010"), (4, "001"), (3, "110"), (6, "011"), (5, "101"), (7, "111")):
        y = rig.play(x, Time=170, Heads=value, Spread=0, **{"Wow Flutter": 0}, **WET)[0]
        levels = taps(y, (0.17, 0.34, 0.51))
        got = "".join("1" if v > max(levels) - 20 else "0" for v in levels)
        yield got == on, f"Heads {value} plays {got}, wanted {on}"
    left, right = rig.play(x, Time=170, Heads=5, Spread=100, **{"Wow Flutter": 0}, **WET)
    a, b = (taps(y, (0.17, 0.51)) for y in (left, right))
    yield a[0] > b[0] + 20 and b[1] > a[1] + 20, "Spread puts head 1 left and head 3 right"


# TRLC-LINKS: REQ-SND-832
def sticks(rig):
    """While Stutter is on the last slice comes again and again; before and after, the input passes."""
    x = rising((300, 1200), 4, 0.1)
    y = rig.play(x, [(FS, {"Stutter": 1}), (3 * FS, {"Stutter": 0})], Slice=200, Fade=0, Under=0)[0]
    slice_ = round(0.2 * FS)
    part = range(round(1.25 * FS), round(2.7 * FS))
    same = rms([y[i] - y[i + slice_] for i in part]) - rms(y, 1.25, 2.7)
    yield same < -40, f"the slices differ by {same:.0f} dB"
    first, again = (Spectrum(c, a, a + 0.15).top(200, 2000) for c, a in ((x, 0.82), (y, 1.62)))
    yield near(first, again, 100), f"it repeats what was played before ({again:.0f} Hz, was {first:.0f})"
    for a, b in ((0.1, 0.95), (3.1, 3.9)):
        n = range(round(a * FS), round(b * FS))
        yield rms([y[i] - x[i] for i in n]) < -80, f"from {a} to {b} s the input passes"
    y = rig.play(tone([500], 3), [(FS, {"Stutter": 1})], Slice=200, Fade=4, Under=0)[0]
    e = [rms(y, 1.05 + 0.2 * k, 1.15 + 0.2 * k) for k in range(4)]
    yield all(abs(p - q - 4) < 0.4 for p, q in zip(e, e[1:], strict=False)), f"Fade 4: slices at {dbs(e)} dBFS"
    y = rig.play(tone([500], 1) + silence(1), [(FS, {"Stutter": 1})], Slice=100, Under=0)[0]
    yield rms(y, 1.5, 1.9) > -30, "the string may stop"
    x = tone([500], 1) + tone([900], 1)
    for under, wanted in ((0, False), (100, True)):
        s = Spectrum(rig.play(x, [(FS, {"Stutter": 1})], Slice=100, Under=under)[0], 1.3, 1.9)
        yield (s.line(900) > s.line(500) - 15) == wanted, f"Under {under}: your playing {'is' if wanted else 'is not'} heard"


# TRLC-LINKS: REQ-SND-832
def bars(rig):
    """Auto repeats in the last of 2, 4 or 8 bars of Repeats slices, in time with the song."""
    for auto, of in ((1, 2), (2, 4), (3, 8)):
        # a bar is 4 slices of 100 ms (1/16 at 150 bpm); the input falls silent within the last one
        start = 0.4 * (of - 1)
        x = tone([500], start + 0.02) + silence(0.6)
        y = rig.play(x, Auto=auto, Sync=3, tempo=150, Repeats=4, Under=0)[0]
        apart = rms([a - b for a, b in zip(x, y, strict=True)], 0, start)
        yield apart < -80, f"1 of {of}: the bars before it are your playing ({apart:.0f} dB)"
        yield rms(y, start + 0.12, start + 0.37) > -40, f"1 of {of}: the last bar repeats"
        yield rms(y, start + 0.44, start + 0.58) < -60, f"1 of {of}: the next one does not"


# TRLC-LINKS: REQ-SND-832
def haze(rig):
    """Grains keep the pitch, or go an octave up or down for their share; they come from no further back than
    Reach; Freeze keeps picking from what was played."""
    x = tone([500], 4)
    base = {**WET, "Scatter": 0, "Feedback": 0, "Tone": 16}
    for share, wanted in ((0, (False, True, False)), (100, (True, False, True))):
        s = Spectrum(rig.play(x, Octaves=share, **base)[0], 1.5)
        lines = [s.band(f * 0.95, f * 1.05) for f in (250, 500, 1000)]
        got = tuple(v > max(lines) - 15 for v in lines)
        yield got == wanted, f"Octaves {share}: lines at 250, 500 and 1000 Hz of {dbs(lines)} dB"
    wide = [Spectrum(rig.play(x, Octaves=0, **{**base, "Scatter": v})[0], 1.5).beside([500], 8, (300, 800)) for v in (0, 100)]
    yield wide[1] > wide[0] + 6, f"Scatter spreads the pitch by {wide[1] - wide[0]:.0f} dB"
    for reach in (100, 900):
        y = rig.play([v for _ in range(8) for v in tone([500], 0.3) + silence(1.4)], Reach=reach, Grain=50, Octaves=0, **base)
        end = max(i % 170 for c in y for i, v in enumerate(envelope(c, 0.01)) if v > -45) * 0.01 - 0.3
        yield 0.6 * reach / 1000 < end < reach / 1000 + 0.09, f"Reach {reach}: the last grain ends {1000 * end:.0f} ms after the sound"
    y = rig.play(tone([500], 2) + silence(6), [(round(1.8 * FS), {"Freeze": 1})], Octaves=0, **base)
    early, late = (max(rms(c, *span) for c in y) for span in ((2.5, 4), (6, 7.9)))
    yield late > -40 and abs(early - late) < 3, f"frozen at {early:.0f}, later {late:.0f} dBFS"
    left, right = (envelope(c, 0.02)[60:] for c in rig.play(x, Spread=100, Octaves=0, **base))
    yield max(abs(a - b) for a, b in zip(left, right, strict=True)) > 6, "Spread puts the grains on their own places"


TABLE = {
    "delay/digital_delay": [repeats, falls, darkens("High Cut", 1, 16), thins, width, ducks],
    "delay/dual_delay": [repeats, falls, darkens("High Cut", 1, 16), thins, fractions],
    "delay/ping_pong_delay": [repeats, falls, thins, jumps],
    "delay/bucket_delay": [repeats, falls, chip],
    "delay/chorus_delay": [repeats, falls, darkens("High Cut", 1, 16), thins, drifts],
    "delay/filter_delay": [repeats, falls, inside],
    "delay/glass_grains": [grains, between],
    "delay/reverse_delay": [backwards, thins],
    "delay/hold_delay": [repeats, falls, darkens("High Cut", 1, 16), stays],
    "delay/lofi_delay": [repeats, falls, memory],
    "delay/pitch_delay": [repeats, falls, thins, stairs,
                          steady(220, 7, Time=300, Interval=7, **WET), steady(220, -5, Time=300, Interval=-5, **WET)],
    "delay/pulse_delay": [repeats, falls, darkens("High Cut", 1, 16), throbs],
    "delay/rhythm_taps": [rhythm, figure_falls, darkens("High Cut", 1, 16)],
    "delay/smear_delay": [repeats, falls, darkens("High Cut", 1, 16), thins, smears],
    "delay/stutter": [sticks, bars],
    "delay/grain_cloud": [haze],
    "delay/swell_delay": [bowed, comes_back, thins],
    "delay/tape_echo": [repeats, falls, darkens("Age", 100, 0), bends(3, 30, Time=300, **{"Wow Flutter": 100}), machine,
                        tape_moves({"drift": 3, 0.63: 1.5, 7.1: 2}, Time=300)],
    "delay/three_head_echo": [repeats, falls, heads, bends(3, 30, Time=200, Heads=1, **{"Wow Flutter": 100}),
                              machine, tape_moves({"drift": 1.2, 6.7: 2}, Time=200, Heads=1)],
}
for checks in TABLE.values():
    checks.append(ends)

if __name__ == "__main__":
    sys.exit(main(TABLE, sys.argv[1:]))
