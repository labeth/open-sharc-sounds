#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
"""What makes each filter and utility itself: where it stands, how it moves, exact gains and delays.

  python3 library/test/fx_tone_test.py [SOUND ...]"""
import itertools
import math
import sys

from fx_checks import Response, cycle, near, sweeps
from fx_rig import gains, main
from fx_signal import FS, Spectrum, db, envelope, impulse, magnitude, rms, silence, tone

WET = {"Mix": 100}
LOW_E = 82.4069
KINDS = ("Low Pass", "Band Pass", "High Pass")


# TRLC-LINKS: REQ-SND-840
def octaves(a, b):
    return math.log2(a / b)


# TRLC-LINKS: REQ-SND-840
def stands(expected, cents=120, **values):
    """A check that the response is highest at the expected frequency."""
    def check(rig):
        got = Response(rig, **values).peak(max(25, expected / 5), min(20000, expected * 5))
        yield near(got, expected, cents), f"peak at {got:.0f} Hz with {values}, wanted {expected:.0f}"
    return check


# TRLC-LINKS: REQ-SND-840
def levels(points, tolerance=1.0, **values):
    """A check of the response: points are (Hz, dB against the first point)."""
    def check(rig):
        first, *rest = gains(rig, [f for f, _ in points], **values)
        for g, (f, want) in zip(rest, points[1:], strict=True):
            yield abs(g - first - want) < tolerance, f"{f} Hz at {g - first:.1f} dB with {values}, wanted {want}"
    return check


# TRLC-LINKS: REQ-SND-840
def kinds(base, **values):
    """A check that Type gives a low-pass, a band-pass and a high-pass around `base` Hz."""
    def check(rig):
        for number, kind in enumerate(KINDS):
            low, high = gains(rig, [base / 8, base * 8], Type=number, Resonance=0, **values)
            ok = {"Low Pass": low > high + 24, "High Pass": high > low + 24, "Band Pass": abs(low - high) < 6}[kind]
            yield ok, f"{kind}: {low:.0f} dB three octaves below, {high:.0f} above"
    return check


# TRLC-LINKS: REQ-SND-840
def sharper(label="Resonance", **values):
    """A check that the control narrows the peak: 6 dB under it, the width falls to less than half."""
    def check(rig):
        width = []
        for v in (0, 100):
            points = Response(rig, **{label: v, **values}).curve(40, 16000)
            top = max(p for _, p in points)
            width.append(sum(1 for _, p in points if p > top - 6) / 48)
        yield width[1] < 0.5 * width[0], f"{label} narrows the peak from {width[0]:.1f} to {width[1]:.1f} octaves"
    return check


# TRLC-LINKS: REQ-SND-840
def travels(turns, hz, **values):
    """A check of a sweep: `turns` are (share of a cycle, Hz of the peak there)."""
    def check(rig):
        for share, want in turns:
            got = Response(rig, 1 + share / hz, **values).peak(40, 16000)
            yield near(got, want, 200), f"peak at {got:.0f} Hz at {share:g} of the cycle, wanted {want:.0f}"
    return check


# TRLC-LINKS: REQ-SND-840
def offset(rig):
    """Spread sweeps the right side half a cycle later than the left."""
    y = Response(rig, 1.25, Speed=1, Depth=100, Resonance=80, Spread=100)
    a, b = (y.peak(100, 9000, side) for side in (0, 1))
    yield a > 5 * b, f"left at {a:.0f}, right at {b:.0f} Hz"


# TRLC-LINKS: REQ-SND-840
def opened(rig, partial, **values):
    """Gain in dB at a partial (Hz, level) of a note of 110 Hz that sounds as loud."""
    f, level = partial
    y = rig.play(tone([110, f], 2, level), **values)[0]
    return db(magnitude(y[FS:], f) / level)


# TRLC-LINKS: REQ-SND-840
def touched(f, control, **values):
    """A check that loud playing raises the filter to f Hz with `control` (label, value), and lowers it with the
    opposite value."""
    label, up = control

    def check(rig):
        soft, loud = (opened(rig, (f, a), **{label: up, **values}) for a in (0.0005, 0.15))
        yield loud > soft + 9, f"{label} {up}: {f} Hz gains {loud - soft:.0f} dB when played hard"
        soft, loud = (opened(rig, (f, a), **{label: -up, **values}) for a in (0.0005, 0.15))
        yield loud < soft - 3, f"{label} {-up}: {f} Hz gains {loud - soft:.0f} dB when played hard"
    return check


# TRLC-LINKS: REQ-SND-840
def tuned(rig):
    """The four strings ring at the notes of the chord above Root, for as long as Decay says."""
    names = [(0, 7, 12, 19), (0, 4, 7, 12), (0, 3, 7, 12), (0, 5, 7, 12), (0, 4, 7, 11), (0, 3, 7, 10), (0, 12, 19, 24)]
    x = impulse(4, 0.5)  # as much of every note
    for number, chord in enumerate(names):
        s = Spectrum(rig.play(x, Root=5, Chord=number, Decay=6, Damp=0, Spread=0, **WET)[0], 1)
        for semitones in chord:
            want = LOW_E * 2 ** ((5 + semitones) / 12)
            got = s.top(want / 1.029, want * 1.029)
            yield near(got, want, 10) and s.band(want / 1.02, want * 1.02) > s.band(60, 800) - 20, \
                f"chord {number}: string {semitones} at {got:.1f} Hz, wanted {want:.1f}"
        others = [LOW_E * 2 ** ((5 + k) / 12) for k in range(12) if k not in chord and k + 12 not in chord]
        loud = max(s.line(f) for f in others)
        yield loud < s.band(60, 800) - 20, f"chord {number}: other notes {loud - s.band(60, 800):.0f} dB down"
    for decay in (1, 4):
        y = rig.play(x, Root=5, Chord=6, Decay=decay, Damp=0, **WET)[0]
        root = LOW_E * 2 ** (5 / 12)
        a, b = (Spectrum(y, t, t + 0.2).line(root) for t in (0.3, 0.3 + 0.5 * decay))
        yield abs(a - b - 30) < 6, f"Decay {decay}: the root falls by {a - b:.0f} dB in half of it, wanted 30"


# TRLC-LINKS: REQ-SND-805, REQ-SND-840
def linear(rig):
    """Four times the input gives four times the output, so nothing is distorted and nothing can alias."""
    x = tone([1250], 1, 0.1) + silence(1)
    for decay in (0.7, 8):
        y, loud = (rig.play([k * v for v in x], Decay=decay)[0] for k in (1, 4))
        rest = rms([a - b / 4 for a, b in zip(y, loud, strict=True)]) - rms(y)
        yield rest < -120, f"Decay {decay}: {rest:.0f} dB beside a scaled copy"


# TRLC-LINKS: REQ-SND-840
def comb(rig):
    """Peaks at the note and its multiples; negative feedback leaves the odd ones, an octave lower."""
    base = {**WET, "Note": 12, "Damp": 0}
    note = 2 * LOW_E
    for feedback, want in ((90, [note, 2 * note, 3 * note]), (-90, [note / 2, 1.5 * note, 2.5 * note])):
        got = Response(rig, Feedback=feedback, **base).peaks(60, 3.4 * note)[:3]
        yield len(got) == 3 and all(near(g, w, 25) for g, w in zip(got, want, strict=True)), \
            f"Feedback {feedback}: peaks at {[round(g) for g in got]} Hz, wanted {[round(w) for w in want]}"
    for at, semitones in ((1.0, 12), (3.0, -12)):
        got = Response(rig, at, Feedback=80, Sweep=12, Speed=0.25, **base).peaks(60, 1200)[0]
        want = note * 2 ** (semitones / 12)
        yield near(got, want, 100), f"Sweep 12 brings the note to {got:.0f} Hz, wanted {want:.0f}"


# TRLC-LINKS: REQ-SND-840
def bands(rig):
    """In each step the pattern's bands are open and the others Depth down; bands take turns at the sides."""
    lower, upper = {0, 1, 2, 3}, {4, 5, 6, 7}
    even, odd = {0, 2, 4, 6}, {1, 3, 5, 7}
    patterns = [[{n} for n in range(8)], [{n % 4, n % 4 + 4} for n in range(8)], [lower, upper] * 4, [even, odd] * 4]
    centres = [110 * 2 ** (0.83 * i) for i in range(8)]
    for number, steps in enumerate(patterns):
        wrong = []
        for n in range(8):
            r = Response(rig, 0.125 * n + 0.06 + 1, Pattern=number, Speed=8, Depth=100, Soft=2, Spread=0, **WET)
            v = [r.sides[0].density(f) for f in centres]
            heard = {i for i, x in enumerate(v) if x > max(v) - 5}
            wrong += [] if heard == steps[n] else [(n, sorted(heard))]
        yield not wrong, f"pattern {number}: wrong steps {wrong}"
    left, right = Response(rig, 1.06, Pattern=0, Speed=8, Depth=0, Spread=100, **WET).sides
    apart = [left.density(f) - right.density(f) for f in centres]
    yield all((v > 3) if i % 2 == 0 else (v < -3) for i, v in enumerate(apart)), "even bands left, odd bands right"


# TRLC-LINKS: REQ-SND-840
def order(rig):
    """Every pattern visits its eight places between Low and Range octaves above it, in its order."""
    places = [(0, 1, 2, 3, 4, 5, 6, 7), (7, 6, 5, 4, 3, 2, 1, 0), (0, 5, 1, 6, 2, 7, 3, 6), (7, 0) * 4,
              (7, 2, 2, 5, 2, 2, 6, 3), (3, 7, 1, 5, 0, 6, 2, 4)]
    for number, wanted in enumerate(places):
        got = []
        for n in range(8):
            r = Response(rig, 1 + (n + 0.5) / 8, Pattern=number, Speed=4, Glide=2, Resonance=100, Low=200, Range=5)
            got.append(round(7 * octaves(r.peak(120, 12000), 200) / 5, 1))
        yield all(abs(g - w) < 0.6 for g, w in zip(got, wanted, strict=True)), f"pattern {number}: {got}, wanted {wanted}"


# TRLC-LINKS: REQ-SND-840
def chance(rig):
    """A new place at every beat of Speed, within Range around Center; Stereo gives the sides their own."""
    base = {**WET, "Type": 1, "Resonance": 90, "Center": 900, "Glide": 2, "Speed": 4}
    seen = [Response(rig, 1.03 + t, Range=4, **base).peak(100, 8000) for t in (0, 0.1, 0.25, 0.35, 0.5, 0.6, 0.75, 0.85)]
    pairs = list(zip(seen[::2], seen[1::2], strict=True))
    yield all(near(a, b, 30) for a, b in pairs), f"still between beats: {[(round(a), round(b)) for a, b in pairs]}"
    places = [a for a, _ in pairs]
    yield all(not near(a, b, 50) for a, b in zip(places, places[1:], strict=False)), f"beats at {[round(p) for p in places]} Hz"
    yield all(abs(octaves(p, 900)) < 2.1 for p in places) and max(abs(octaves(p, 900)) for p in places) > 0.5, "within 2 octaves of Center"
    wide = [abs(octaves(Response(rig, 1.03 + 0.25 * k, **{**base, "Range": 6}).peak(90, 9000), 900)) for k in range(8)]
    yield 1.6 < max(wide) < 3.1, f"Range 6 goes {max(wide):.1f} octaves to one side in 8 beats, wanted nearly 3"
    r = Response(rig, 1.03, Range=4, Stereo=1, **base)
    a, b = (r.peak(100, 8000, side) for side in (0, 1))
    yield not near(a, b, 50), f"Stereo: {a:.0f} and {b:.0f} Hz"


# TRLC-LINKS: REQ-SND-840
def follows(rig):
    """The filter stands on the chosen harmonic of whatever note is played, a bass's low E included."""
    for note, harmonic in ((41.2, 4), (110, 3), (196, 5), (392, 2)):
        x = tone([note * k for k in range(1, 8)], 2, 0.05)
        y = rig.play(x, Harmonic=harmonic, Touch=0, Resonance=80, Type=1, **WET)[0][FS:]
        lines = [magnitude(y, note * k) for k in range(1, 8)]
        yield lines.index(max(lines)) == harmonic - 1, f"harmonic {harmonic} of {note} Hz is the strongest"


# TRLC-LINKS: REQ-SND-840
def tracked_kinds(rig):
    """Type changes the side of the note's harmonics that passes."""
    x = tone([110 * k for k in range(1, 25)], 2, 0.02)
    share = []
    for number in range(3):
        s = Spectrum(rig.play(x, Harmonic=5, Touch=0, Resonance=0, Type=number, **WET)[0], 1)
        share.append(s.line(110) - s.line(2640))
    yield share[0] > 24 and share[2] < -24 and abs(share[1]) < 9, f"first against 24th harmonic: {[round(v) for v in share]} dB"


# TRLC-LINKS: REQ-SND-840
def window(rig):
    """The edges stand Width octaves apart around Center and move together, apart or at random."""
    def edges(at, **values):
        points = Response(rig, at, Resonance=0, Center=800, **values).curve(25, 20000)
        top = max(v for _, v in points)
        inside = [f for f, v in points if v > top - 3]
        return inside[0], inside[-1]
    low, high = edges(1, Width=4, Move=0)
    yield near(low, 200, 150) and near(high, 3200, 150), f"Width 4 passes {low:.0f} to {high:.0f} Hz"
    for mode, wanted in ((0, (1, 1)), (1, (-1, 1))):
        a, b = (edges(at, Width=4, Move=1.5, Speed=1, Motion=mode) for at in (1, 1.25))
        moved = [octaves(y, x) for x, y in zip(a, b, strict=True)]
        yield all(abs(m - 1.5 * w) < 0.4 for m, w in zip(moved, wanted, strict=True)), f"motion {mode}: edges move by {moved}"
    r = [edges(at, Width=4, Move=1.5, Speed=1, Motion=2) for at in (1, 1.5, 2, 2.5)]
    moved = [octaves(y[0], x[0]) - octaves(y[1], x[1]) for x, y in zip(r, r[1:], strict=False)]
    yield max(map(abs, moved)) > 0.3, "Random moves the edges on their own"


# TRLC-LINKS: REQ-SND-840
def stays_open(rig):
    """The edges of a narrow window never cross, however far they wander against each other: that would be silence."""
    for motion in (1, 2):
        moments = [Response(rig, 1 + k / 8, Resonance=0, Mix=100, Width=1, Move=3, Speed=1, Motion=motion) for k in range(8)]
        tops = [max(v for _, v in moment.curve(40, 16000)) for moment in moments]
        lost = max(tops) - min(tops)
        yield lost < 9, f"motion {motion}: the window takes {lost:.0f} dB off all that comes in where it is narrowest"


# TRLC-LINKS: REQ-SND-840
def vowels(rig):
    """The formants of oo, ah and ee (G. Peterson, H. Barney, 1952), and what moves between them."""
    def shape(at=0.5, **values):
        r = Response(rig, at, Touch=0, Clarity=100, **{"Move": 0, **values}).sides[0]
        return [r.density(f) for f in (310, 730, 1150, 2250)]
    oo, ah, ee = (shape(Vowel=v) for v in (0, 50, 100))
    yield oo[0] > max(oo[1:]) + 6, f"oo: {[round(v) for v in oo]}"
    yield min(ah[1], ah[2]) > max(ah[0], ah[3]) + 4, f"ah: {[round(v) for v in ah]}"
    yield min(ee[0], ee[3]) > max(ee[1], ee[2]) + 6, f"ee: {[round(v) for v in ee]}"
    high, low = (shape(at, Vowel=50, Move=100, Speed=1) for at in (1.25, 1.75))
    yield high[3] > low[3] + 10, "Move swings from oo to ee"
    notes = (rig.play(tone([110, 2200], 2, a), Vowel=0, Touch=100, Clarity=100)[0][FS:] for a in (0.0005, 0.2))
    soft, loud = (db(magnitude(y, 2200) / magnitude(y, 110)) for y in notes)
    yield loud > soft + 9, f"Touch: 2.2 kHz gains {loud - soft:.0f} dB on 110 Hz when played hard"


# TRLC-LINKS: REQ-SND-840
def one_edge(rig):
    """Resonance peaks at the edge that Sweep moves; the other filter waits at its end and adds nothing."""
    waiting = (15, 18, 20, 23, 28), (8000, 9500, 10500, 11000, 12000)
    for sweep, places in zip((-50, 50), waiting, strict=True):
        got = max(gains(rig, places, Sweep=sweep, Resonance=100))
        yield got < 1, f"Sweep {sweep}: at most {got:+.1f} dB at the end that rests, {places[0]} to {places[-1]} Hz"
    edge = 20 * 2 ** (8 * 0.5)
    got = gains(rig, (edge,), Sweep=50, Resonance=100)[0]
    yield got > 12, f"and the edge at {edge:.0f} Hz stands out by {got:.1f} dB"


# TRLC-LINKS: REQ-SND-840
def slow(rig):
    """Glide sets how long the filter follows the knob."""
    late = []
    for glide in (20, 1000):
        y = rig.play(tone([3000], 3), [(FS, {"Sweep": -100})], Sweep=0, Glide=glide, Resonance=0)[0]
        e = envelope(y, 0.01)
        late.append(next((i for i, v in enumerate(e) if i > 100 and v < e[95] - 12), len(e)) - 100)
    yield late[0] < 10 and late[1] > 20, f"closed after {10 * late[0]} and {10 * late[1]} ms"


# TRLC-LINKS: REQ-SND-840
def drives(rig):
    """Drive bends the sound before the ladder at about the same level."""
    clean, bent = (Spectrum(rig.play(tone([200], 2, 0.2), Cutoff=5000, Touch=0, Resonance=0, Drive=d)[0], 1) for d in (0, 30))
    more = bent.line(600) - bent.line(200) - clean.line(600) + clean.line(200)
    yield more > 15, f"third harmonic rises by {more:.0f} dB"
    yield abs(bent.line(200) - clean.line(200)) < 9, "the level stays within 9 dB"


# TRLC-LINKS: REQ-SND-841
def gain_pan(rig):
    x = tone([440], 1)
    for values, want in (({"Gain": 6}, (6, 6)), ({"Gain": -20}, (-20, -20)), ({"Pan": 100}, (None, 0)), ({"Pan": -100}, (0, None)),
                         ({"Pan": 50}, (-6, 0)), ({}, (0, 0))):
        got = [rms(y, 0.5) - rms(x, 0.5) for y in rig.play(x, **values)]
        ok = all(abs(g - w) < 0.1 if w is not None else g < -60
                 for g, w in zip(got, want, strict=True))
        yield ok, f"{values}: {got[0]:.1f}, {got[1]:.1f} dB"
    for side in rig.play(x, Invert=1):
        yield max(abs(a + b) for a, b in zip(x[FS // 2:], side[FS // 2:], strict=True)) < 1e-4, "inverted"
    yield max(rms(y, 0.5) for y in rig.play(x, Mute=1)) < -90, "muted"
    left, right = rig.play([x, silence(1)], Mono=1)
    yield abs(rms(left, 0.5) - rms(x, 0.5) + 6) < 0.1 and abs(rms(left, 0.5) - rms(right, 0.5)) < 0.1, "Mono puts half of each side on both"


# TRLC-LINKS: REQ-SND-841
def apart(a, b):
    """dBFS of the difference of two sounds, once settled."""
    return rms([p - q for p, q in zip(a, b, strict=True)], 0.5)


# TRLC-LINKS: REQ-SND-841
def width(rig):
    x = [tone([440], 1), tone([950], 1)]
    left, right = rig.play(x, Width=0)
    yield apart(left, right) < -90, f"width 0 leaves {apart(left, right):.0f} dBFS between the sides"
    left, right = rig.play(x, Width=100, **{"Bass Mono": 20})
    yield apart(left, x[0]) < -45, f"width 100 changes the left side by {apart(left, x[0]):.0f} dBFS"
    wide, usual = (apart(*rig.play(x, Width=w, **{"Bass Mono": 20})) for w in (200, 100))
    yield abs(wide - usual - 6) < 0.2, f"width 200 has {wide - usual:.1f} dB more difference"
    bass = [tone([60], 1), silence(1)]
    left, right = rig.play(bass, Width=100, **{"Bass Mono": 500})
    yield apart(left, right) < rms(left, 0.5) - 25, "Bass Mono brings 60 Hz to the middle"
    left, right = rig.play(x, Balance=100, Width=100)
    yield rms(left, 0.5) < rms(right, 0.5) - 60, "Balance 100 leaves the right side"


# TRLC-LINKS: REQ-SND-841
def keeps_sum(rig):
    """The two sides of a widened mono sound add up to the sound itself."""
    x = tone([110, 440, 1760], 1)
    left, right = rig.play(x, Width=100)
    both = [0.5 * (a + b) for a, b in zip(left, right, strict=True)]
    share = sum(a * v for a, v in zip(both, x, strict=True)) / sum(v * v for v in x)
    rest = rms([a - share * v for a, v in zip(both, x, strict=True)], 0.5)
    yield rest < -60 and apart(left, right) > -30, f"sum off by {rest:.0f}, sides apart by {apart(left, right):.0f} dBFS"
    yield abs(db(share)) < 1.5, f"the sum is {db(share):.1f} dB louder"
    low = rig.play(tone([60], 1), Width=100, **{"Bass Mono": 800})
    yield apart(*low) < -55, "Bass Mono keeps 60 Hz in the middle"


# TRLC-LINKS: REQ-SND-841
def splits(rig):
    x = tone([60, 3000], 2)
    for swap in (0, 1):
        sides = rig.play(x, Split=400, Swap=swap)
        for y, near_, far in ((sides[swap], 60, 3000), (sides[1 - swap], 3000, 60)):
            got = db(magnitude(y[FS:], near_) / magnitude(y[FS:], far))
            yield got > 45, f"Swap {swap}: {near_} Hz stands {got:.0f} dB over {far} Hz on its side"
    left, right = rig.play(x, Split=400, Low=-12, High=6)
    got = [db(magnitude(y[FS:], f) / 0.1) for y, f in ((left, 60), (right, 3000))]
    yield abs(got[0] + 12) < 0.3 and abs(got[1] - 6) < 0.3, f"Low -12 and High 6 give {got[0]:.1f} and {got[1]:.1f} dB"


# TRLC-LINKS: REQ-SND-841
def late(rig):
    left, right = rig.play(impulse(0.2), Left=10, Right=25)
    got = [max(range(len(y)), key=lambda i, y=y: abs(y[i])) for y in (left, right)]
    yield got == [480, 1200], f"sides {got} samples late, set to 480 and 1200"
    x = tone([440], 1)
    for label, side in (("Invert Left", 0), ("Invert Rght", 1)):
        y = rig.play(x, Left=0, Right=0, **{label: 1})
        yield apart([-v for v in y[side]], x) < -80 and apart(y[1 - side], x) < -80, f"{label} turns its side alone"
    left, right = rig.play([x, silence(1)], Left=0, Right=0, **{"Mono In": 1})
    yield apart(left, right) < -80 and rms(right, 0.5) > -40, "Mono In feeds both sides"


# TRLC-LINKS: REQ-SND-841
def blends(rig):
    x = [tone([440], 1), tone([950], 1)]
    for blend, near_, far in ((0, 440, 950), (100, 950, 440)):
        y = rig.play(x, Blend=blend)[0][FS // 2:]
        got = db(magnitude(y, near_) / magnitude(y, far))
        yield got > 60, f"Blend {blend}: the other input is {got:.0f} dB down"
    ends, half = (rms(rig.play(x, Blend=b)[0], 0.5) for b in (0, 50))
    yield abs(ends - half) < 0.3, f"unlike inputs keep their loudness in the middle ({half - ends:+.1f} dB)"
    same = [x[0], x[0]]
    yield rms(rig.play(same, Blend=50, **{"Invert B": 1})[0], 0.5) < -80, "Invert B cancels the same sound"
    for label, at in (("Level A", 0), ("Level B", 100)):
        loud, soft = (rms(rig.play(x, Blend=at, **{label: v})[0], 0.5) for v in (0, -12))
        yield abs(loud - soft - 12) < 0.1, f"{label} -12 takes {loud - soft:.1f} dB"
    left, right = (Spectrum(y, 0.5) for y in rig.play(x, Blend=50, Stereo=100))
    yield left.line(440) > left.line(950) + 40 and right.line(950) > right.line(440) + 40, "Stereo 100 keeps the inputs apart"


# TRLC-LINKS: REQ-SND-841
def generates(rig):
    x = silence(2)
    slacks = (0, 0.2), (1, 1), (2, 3)  # a saw of few harmonics has another peak
    for (wave, slack), f in itertools.product(slacks, (100, 1000, 5000)):
        y = rig.play(x, Wave=wave, Frequency=f, Level=-12)[0]
        s, top = Spectrum(y, 1), db(max(map(abs, y[FS:])))
        yield near(s.top(f / 1.1, f * 1.1), f, 1) and abs(top + 12) < slack, f"wave {wave}: {f} Hz, peak {top:.1f} dBFS"
        rest = s.beside([f * k for k in range(1, 240) if f * k < 24000], 20, (20, 20000))
        yield rest < -60, f"wave {wave} at {f} Hz: {rest:.0f} dB beside its harmonics"
    yield from has_its_harmonics(rig)


# TRLC-LINKS: REQ-SND-841
def has_its_harmonics(rig):
    """Every harmonic of the saw, the odd ones of the triangle, and both waves alike over the range."""
    x = silence(2)
    saw, triangle = (Spectrum(rig.play(x, Wave=w, Frequency=500)[0], 1) for w in (2, 1))
    for k in (2, 3, 7):
        yield abs(saw.line(500 * k) - saw.line(500) - db(1 / k)) < 1, f"harmonic {k} of the saw"
    yield abs(triangle.line(1500) - triangle.line(500) - db(1 / 9)) < 1 and triangle.line(1000) < triangle.line(500) - 60, "the triangle has odd ones"
    # between 750 and 1000 Hz two makers of the wave fade over: together they give what each gives
    for (wave, ratio), f in itertools.product(((1, 8 / math.pi ** 2), (2, 2 / math.pi)), (740, 800, 875, 950, 1010)):
        got = Spectrum(rig.play(x, Wave=wave, Frequency=f, Level=-12)[0], 1).line(f)
        yield abs(got - db(ratio) + 15) < 0.5, f"wave {wave}: the fundamental of {f} Hz is at {got:.1f} dBFS, wanted {db(ratio) - 15:.1f}"


# TRLC-LINKS: REQ-SND-841
def hisses(rig):
    """White noise is flat, pink falls by 3 dB an octave; Sweep climbs from 20 Hz to 20 kHz in 10 s."""
    for wave, slope in ((3, 0), (4, -3)):
        s = Spectrum(rig.play(silence(6), Wave=wave)[0], 1)
        got = (s.band(3200, 6400) - 10 * math.log10(16) - s.band(200, 400)) / 4
        yield abs(got - slope) < 0.5, f"wave {wave} changes by {got:.1f} dB per octave"
    y = rig.play(silence(10), Wave=5)[0]
    for t in (2, 5, 8):
        got, want = Spectrum(y, t - 0.02, t + 0.02).top(30, 20000), 20 * 1000 ** (t / 10)
        yield near(got, want, 100), f"the sweep is at {got:.0f} Hz after {t} s, wanted {want:.0f}"
    x = tone([440], 1)
    left, right = rig.play([x, silence(1)], Off=1, Through=1)
    yield apart(left, x) < -80 and rms(right, 0.5) < -90, "Off leaves the input that goes Through"
    yield rms(rig.play(x, Off=1, Through=0)[0], 0.5) < -90, "without Through nothing"


STILL = {"Speed": 0.05, "Depth": 0}
TABLE = {
    "filter/auto_wah": [*sweeps(), stands(850, Center=850, **STILL), sharper(Center=850, **STILL), offset,
                        travels([(0.25, 850 * 2 ** 1.5), (0.75, 850 / 2 ** 1.5)], 1, Center=850, Depth=100, Speed=1, Resonance=80)],
    "filter/chord_resonator": [tuned, linear],
    "filter/comb_filter": [comb],
    "filter/filter_bank": [cycle(1.0, Pattern=0, Speed=8), cycle(0.8, Pattern=1, Sync=6, tempo=150), bands],
    "filter/ladder_filter": [levels([(50, 0), (1000, -12), (4000, -49.2)], 1.5, Mix=100, Cutoff=1000,
                                    Resonance=0, Touch=0), cycle(0.4, Sync=9, tempo=150, Sweep=2), drives,
                             stands(1000, Cutoff=1000, Resonance=100, Touch=0, Drive=0),
                             touched(1760, ("Touch", 3), Cutoff=500, Resonance=0),
                             travels([(0.25, 2000), (0.75, 500)], 1, Cutoff=1000, Sweep=1, Speed=1, Resonance=100, Touch=0, Drive=0)],
    "filter/pedal_wah": [stands(370, 100, Pedal=0, Body=0), stands(2100, 100, Pedal=100, Body=0),
                         stands((370 * 2100) ** 0.5, 100, Pedal=50, Body=0), stands(800, 100, Pedal=0, Heel=800, Body=0),
                         sharper("Sharpness", Pedal=50, Body=0),
                         levels([(881, 0), (80, -17)], 5, Pedal=50, Body=100, Sharpness=50)],
    "filter/random_filter": [chance, kinds(900, Range=0, Center=900, **WET)],
    "filter/step_filter": [cycle(1.0, Pattern=0, Speed=4), cycle(1.6, Pattern=0, Sync=9, tempo=150), order],
    "filter/sweep_knob": [levels([(1000, 0), (60, 0), (10000, 0)], 0.5, Sweep=0),
                          levels([(8000, 0), (60, -48.3)], 2, Sweep=70, Resonance=0),
                          levels([(60, 0), (3000, -38.2)], 2, Sweep=-70, Resonance=0), one_edge, slow],
    "filter/touch_wah": [touched(5000, ("Range", 4), Frequency=400, Type=1, Resonance=0),
                         kinds(1000, Frequency=1000, Range=0, **WET), sharper(Range=0, Frequency=900, Type=1),
                         stands(900, Range=0, Frequency=900, Type=1)],
    "filter/tracking_filter": [follows, tracked_kinds],
    "filter/twin_filter": [window, stays_open, levels([(800, 0), (100, -18), (6400, -18)], 1.5, Mix=100, Move=0, Width=3,
                                          Resonance=0, Center=800)],
    "filter/vowel_filter": [vowels, cycle(0.4, Sync=9, tempo=150, Move=100, Touch=0)],
    "utility/gain_pan": [gain_pan],
    "utility/stereo_tool": [width],
    "utility/stereo_maker": [keeps_sum],
    "utility/band_splitter": [splits, levels([(1000, 0), (100, 0), (300, 0), (6000, 0)], 0.3,
                                             Join=1)],
    "utility/side_delay": [late],
    "utility/input_blend": [blends],
    "utility/tone_generator": [generates, hisses],
}

if __name__ == "__main__":
    sys.exit(main(TABLE, sys.argv[1:]))
