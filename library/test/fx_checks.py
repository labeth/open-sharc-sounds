# SPDX-License-Identifier: GPL-3.0-or-later
# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
"""Checks that several effects share. Each function returns a check: a function of a Rig that yields
(holds, what it is). Limits come from what a control says or from what an ear hears, and stand here
before anything is measured."""
import cmath
import math

from fx_signal import FS, Spectrum, burst, db, envelope, pitch_track, rms, silence, tone

QUARTER = 9  # Sync "1/4"


# TRLC-LINKS: REQ-SND-839
def apart_by(channels, others):
    """dB of the difference between two sounds against the first of them, over all channels."""
    a, b = ([v for side in sound for v in side] for sound in (channels, others))
    return rms([v - w for v, w in zip(a, b, strict=True)]) - rms(a)


# TRLC-LINKS: REQ-SND-840
def loss(rig, x, settings):
    """A function of a frequency: the dB that the second of two settings takes off there, in a third octave."""
    open_, closed = (Spectrum(rig.play(x, **values)[0], 0.3) for values in settings)
    return lambda f: open_.band(f / 1.12, f * 1.12) - closed.band(f / 1.12, f * 1.12)


# TRLC-LINKS: REQ-SND-838
def cycle(period, **values):
    """A steady tone comes out the same after `period` seconds, and not after half of it."""
    # TRLC-LINKS: REQ-SND-838
    def check(rig):
        y = rig.play(tone([440], 2.2 + 2 * period), **values)[0]
        whole, half = round(period * FS), round(period * FS / 2)
        part = range(2 * FS, 2 * FS + whole)
        same, other = (sum((y[i] - y[i + lag]) ** 2 for i in part) for lag in (whole, half))
        error = 10 * math.log10((same + 1e-12) / (other + 1e-12))
        yield error < -20, f"repeats after {period:g} s with {values} ({error:.0f} dB)"
    return check


# TRLC-LINKS: REQ-SND-838
def sweeps(**still):
    """One cycle takes 1/Speed, or the note chosen under Sync."""
    return [cycle(0.25, Speed=4, **still), cycle(0.4, Sync=QUARTER, tempo=150, **still)]


# TRLC-LINKS: REQ-SND-838
def tracks(rig, seconds=4, **values):
    """Cents of each side against a steady tone of 880 Hz, 200 values a second, after half a second."""
    return [pitch_track(y, 880)[100:] for y in rig.play(tone([880], seconds + 0.5), **values)]


# TRLC-LINKS: REQ-SND-838
def swing(track):
    """Half the distance from the lowest to the highest value; single jumps do not count."""
    ordered = sorted(track)
    cut = len(ordered) // 100
    return 0.5 * (ordered[-1 - cut] - ordered[cut])


# TRLC-LINKS: REQ-SND-838
def wobble(bends, **values):
    """The pitch moves to each side by as many cents as `bends` ({Depth: cents}) says, within a sixth, and not
    at all at Depth 0."""
    # TRLC-LINKS: REQ-SND-838
    def check(rig):
        for depth, want in {**bends, 0: 0}.items():
            got = swing(tracks(rig, **{**values, "Depth": depth})[0])
            yield abs(got - want) <= want / 6 + 0.6, f"Depth {depth} bends by {got:.1f} cents, wanted {want}"
    return check


# TRLC-LINKS: REQ-SND-838
def turn(track, hz):
    """The first harmonic of a track at a rate of hz, as a complex number."""
    n = round(math.floor(len(track) / 200 * hz) / hz * 200)
    return sum(v * cmath.exp(-2j * math.pi * hz * i / 200) for i, v in enumerate(track[:n])) / n


# TRLC-LINKS: REQ-SND-838
def between(a, b):
    """The share of a cycle by which the turn a is ahead of b, 0..1."""
    return cmath.phase(a / b) / (2 * math.pi) % 1


# TRLC-LINKS: REQ-SND-838
def apart(share, hz, **values):
    """The sweep of the right side is `share` of a cycle from that of the left."""
    # TRLC-LINKS: REQ-SND-838
    def check(rig):
        left, right = (turn(t, hz) for t in tracks(rig, **values))
        got = between(right, left)
        far = min(abs(got - share), 1 - abs(got - share))
        yield far < 0.03, f"right side {got:.2f} of a cycle ahead with {values}, wanted {share:g}"
    return check


# TRLC-LINKS: REQ-SND-838
def pulse(deep, f=800, **values):
    """The level of a steady tone goes up and down by `deep` dB, and stands still at Depth 0."""
    # TRLC-LINKS: REQ-SND-838
    def check(rig):
        for depth, want in ((None, deep), (0, 0)):
            chosen = values if depth is None else {**values, "Depth": depth}
            levels = envelope(rig.play(tone([f], 4), **chosen)[0], 0.005)[200:]
            got = max(levels) - min(levels)
            yield abs(got - want) < (1.5 if want else 0.3), \
                f"level moves by {got:.1f} dB with {chosen}, wanted {want}"
    return check


# TRLC-LINKS: REQ-SND-840
def summits(points):
    """The places, of [(place, dB)] in order, where the curve stands at least 6 dB over what lies between them."""
    found, low, best = [], math.inf, None
    for f, v in points:
        low = min(low, v) if best is None else low
        if v > (low + 6 if best is None else best[0]):
            best = (v, f)
        elif best is not None and v < best[0] - 6:
            found.append(best[1])
            low, best = v, None
    return found


class Response:
    """The response of an effect at one moment, from an impulse of level 0.1."""

    # TRLC-LINKS: REQ-SND-840
    def __init__(self, rig, at=0.5, **values):
        pulse_at = round(at * FS)
        x = [0.0] * round((at + 0.25) * FS)
        x[pulse_at] = 0.1
        self.impulse = [y[pulse_at:] for y in rig.play(x, **values)]
        # the same silence on both sides puts the impulse under the top of the window
        self.sides = [Spectrum([0.0] * len(y) + list(y)) for y in self.impulse]

    # TRLC-LINKS: REQ-SND-840
    def curve(self, lo, hi, side=0):
        """[(Hz, dB)], 48 to an octave."""
        n = round(48 * math.log2(hi / lo))
        grid = [lo * 2 ** (k / 48) for k in range(n + 1)]
        s = self.sides[side]
        return [(f, s.density(f)) for f in grid]

    # TRLC-LINKS: REQ-SND-840
    def peaks(self, lo, hi, side=0):
        return summits(self.curve(lo, hi, side))

    # TRLC-LINKS: REQ-SND-840
    def notches(self, lo=60, hi=12000, side=0):
        return summits([(f, -v) for f, v in self.curve(lo, hi, side)])

    # TRLC-LINKS: REQ-SND-840
    def peak(self, lo=60, hi=12000, side=0):
        return max(self.curve(lo, hi, side), key=lambda p: p[1])[0]

    # TRLC-LINKS: REQ-SND-832
    def late(self, side=0):
        """Milliseconds from the impulse to the strongest sample."""
        y = self.impulse[side]
        return max(range(len(y)), key=lambda i: abs(y[i])) * 1000 / FS


# TRLC-LINKS: REQ-SND-840
def near(got, want, cents=60):
    """Whether two frequencies are closer than `cents`."""
    return got > 0 and abs(1200 * math.log2(got / want)) < cents


# TRLC-LINKS: REQ-SND-830
def dbs(values):
    return " ".join(f"{v:.0f}" for v in values)


# TRLC-LINKS: REQ-SND-830
def peak_of(y, start, end):
    """dB of the largest sample between two times in seconds."""
    return db(max(map(abs, y[round(start * FS):round(end * FS)])))


# TRLC-LINKS: REQ-SND-832
def taps(y, times, length=0.03):
    """dB of a signal from each time on."""
    return [rms(y, t, t + length) for t in times]


# TRLC-LINKS: REQ-SND-830
def ends(rig):
    """With every control at its maximum the sound falls after the input stops. Holding is off, and
    ducking too, for it brings the sound up in the pause."""
    held = {"Hold": 0, "Freeze": 0, "Duck": 0}
    loudest = {n: held.get(n, c.hi) for n, c in rig.controls.items() if n not in ("tempo", "Sync")}
    y = rig.play(burst(0.5, 13.5), **loudest)
    early, late = (max(rms(x, *span) for x in y) for span in ((1, 4), (11, 14)))
    yield late < max(early - 1, -80), f"tail at full settings {early:.0f}, then {late:.0f} dBFS"


# TRLC-LINKS: REQ-SND-832
def ducks(rig):
    """The effect stands Duck dB lower while the player plays, and is back after Release."""
    x = tone([440], 2, 0.2) + silence(2)
    values = {"Mix": 100, "Sens": 24, "Release": 200}
    values |= {"Time": 200, "Feedback": 80} if "Time" in rig.controls else {"Decay": 6}
    held = [rig.play(x, **{**values, **v})[0] for v in ({"Duck": 0}, {"Duck": 12}, {"Duck": 12, "Release": 2000},
                                                       {"Duck": 12, "Sens": 0})]
    free, usual, slow, deaf = ([rms(y, *span) for span in ((1.2, 1.9), (2.5, 2.8), (3.2, 3.8))] for y in held)
    yield abs(usual[0] - free[0] + 12) < 1.5, f"Duck 12 holds the effect {free[0] - usual[0]:.1f} dB down"
    yield abs(usual[2] - free[2]) < 1, f"a second later {free[2] - usual[2]:.1f} dB"
    yield slow[1] < usual[1] - 3, f"half a second after the note Release 2000 is {usual[1] - slow[1]:.1f} dB behind 200"
    yield deaf[0] > usual[0] + 3, f"24 dB less Sens ducks {deaf[0] - usual[0]:.1f} dB less"


# TRLC-LINKS: REQ-SND-832
def centre(y, start, end):
    """The time in seconds around which the energy lies."""
    part = [(i / FS, y[i] ** 2) for i in range(round(start * FS), round(end * FS))]
    return sum(t * v for t, v in part) / (sum(v for _, v in part) + 1e-20)


# TRLC-LINKS: REQ-SND-834
def held(rig, label, **values):
    """A held sound keeps its level within 1 dB over ten seconds and ends when released."""
    y = rig.play(burst(2, 12), [(FS, {label: 1}), (12 * FS, {label: 0})], Mix=100, **values)
    first, last, after = (rms(y[0], *span) for span in ((2.5, 4), (10.4, 11.9), (13.6, 14)))
    yield abs(last - first) < 1 and first > -45, f"held at {first:.1f}, later {last:.1f} dBFS"
    yield after < last - 12, f"released to {after:.0f} dBFS"


# TRLC-LINKS: REQ-SND-833
def off_the_sum(got, one, taps):
    """How far a sound is from the sum of `one` at every (tap, height), in dB beside it, at any level."""
    want = [0.0] * len(one)
    for at, height in taps:
        for i in range(at, len(one)):
            want[i] += height * one[i - at]
    scale = sum(g * w for g, w in zip(got, want, strict=True)) / sum(w * w for w in want)
    rest = sum((g - scale * w) ** 2 for g, w in zip(got, want, strict=True))
    return 10 * math.log10(rest / sum(g * g for g in got))
