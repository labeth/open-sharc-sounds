#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
"""Single controls of the time, modulation, pitch, filter and utility effects that the tests of the whole
effect leave alone: each does what its name and unit say.

  python3 library/test/fx_knob_test.py [SOUND ...]"""
import math
import sys

from fx_checks import Response, apart_by, cycle, loss, near, pulse, swing, tracks
from fx_pitch_test import CHORDS, added
from fx_rig import gains, main
from fx_signal import (
    FS,
    Spectrum,
    burst,
    db,
    dft,
    envelope,
    ping,
    plucked,
    rms,
    silence,
    then,
    tone,
)

WET = {"Mix": 100}
SINE, TRIANGLE, SQUARE = 0, 1, 2
# Places of the three waves, -1..1, an eighth, a quarter and five eighths of a cycle after the start
WAVES = {SINE: (0.71, 1, -0.71), TRIANGLE: (-0.5, 0, 0.5), SQUARE: (1, 1, -1)}
MOMENTS = (0.125, 0.25, 0.625)
SETTLED = -30  # dB under the sound: a difference that no longer matters


# TRLC-LINKS: REQ-SND-840
def places(menu, got):
    """Whether three measured places are those of a wave, give or take the 5 ms that take its edges off."""
    return all(abs(g - w) < 0.2 for g, w in zip(got, WAVES[menu], strict=True))


# TRLC-LINKS: REQ-SND-840
def waves(find, span, **values):
    """A check of the Wave menu: where the filter stands at three moments of a cycle of one second. `find`
    reads its place in Hz from a response; it goes octaves to each side of a center: span is (Hz, octaves)."""
    center, reach = span
    def check(rig):
        for menu in WAVES:
            at = [find(Response(rig, 1 + m, Speed=1, Wave=menu, Center=center, **values)) for m in MOMENTS]
            got = [math.log2(f / center) / reach for f in at]
            yield places(menu, got), f"wave {menu} stands at {[round(g, 2) for g in got]}, wanted {WAVES[menu]}"
    return check


# TRLC-LINKS: REQ-SND-840
def peak(r):
    return r.peak(100, 10000)


# TRLC-LINKS: REQ-SND-840
def notch(r):
    return r.notches()[0]


# TRLC-LINKS: REQ-SND-840
def put(find, stands, **values):
    """A check that the filter stands where a knob says: (knob, [Hz])."""
    knob, points = stands
    def check(rig):
        for hz in points:
            got = find(Response(rig, **{knob: hz}, **values))
            yield near(got, hz, 120), f"{knob} {hz} stands at {got:.0f} Hz"
    return check


# TRLC-LINKS: REQ-SND-838, REQ-SND-840
def settles(change, x, **values):
    """A check of an attack, release or glide: how long the sound after a change of level or note, at sample
    `at`, still differs from that with the shortest setting grows with the time that is shown. `change` is (knob, (short, long)), x is (signal, at)."""
    knob, times = change
    at, scale = x[1], times[1] / times[0]
    def check(rig):
        def late(setting):
            quick, slow = (rig.play(x[0], **{knob: v}, **values)[0] for v in (rig.controls[knob].lo, setting))
            e = envelope([a - b for a, b in zip(quick, slow, strict=True)][at:], 0.002)
            floor = rms(quick[at:]) + SETTLED
            return 2 * max((i + 1 for i, v in enumerate(e) if v > floor), default=0)
        short, long = map(late, times)
        yield scale / 2 < long / max(short, 1) < scale * 2, f"{knob} {times[0]} and {times[1]} ms settle in {short} and {long} ms"
    return check


# TRLC-LINKS: REQ-SND-840
def opens(change, levels, **values):
    """A check of the attack or release of a filter by what it does to the balance of two tones, which no level
    after it can hide: how long after the tones go from the first to the second level the balance goes on changing."""
    knob, times = change
    def check(rig):
        x = tone([400, 1600], 1, levels[0]) + tone([400, 1600], 3, levels[1])
        def late(setting):
            y = rig.play(x, **{knob: setting}, **values)[0][FS:]
            steps = [y[i:i + 240] for i in range(0, len(y), 240)]
            tilt = [db(abs(dft(part, 1600)) / abs(dft(part, 400))) for part in steps]
            return 5 * max((i + 1 for i, v in enumerate(tilt) if abs(v - tilt[-1]) > 1), default=0)
        short, long = map(late, times)
        scale = times[1] / times[0]
        yield scale / 2 < long / max(short, 1) < scale * 2, f"{knob} {times[0]} and {times[1]} ms move it for {short} and {long} ms"
    return check


# TRLC-LINKS: REQ-SND-838, REQ-SND-840
def struck(hz=500):
    """Silence and then a steady tone, and when it begins."""
    return silence(0.5) + tone([hz], 2.5, 0.05), FS // 2


# TRLC-LINKS: REQ-SND-838, REQ-SND-840
def dropped(hz=500):
    """A loud tone that goes on softly, and when it drops."""
    return tone([hz], 0.5, 0.1) + tone([hz], 3.5, 0.0005), FS // 2


# TRLC-LINKS: REQ-SND-838, REQ-SND-840
def sensitive(level=0.02, **values):
    """A check that Sens is a gain in dB before the detector: playing 12 dB softer with 12 dB more of it
    gives the same sound, 12 dB softer."""
    def check(rig):
        x = plucked((110, 220), 1.5, level)
        loud = rig.play(x, Sens=12, **WET, **values)
        soft = rig.play([v / 4 for v in x], Sens=12 + 12.0412, **WET, **values)
        off = apart_by(loud, [[4 * v for v in side] for side in soft])
        yield off < -35, f"12 dB softer with 12 dB more Sens differs by {off:.0f} dB"
        same = rig.play([v / 4 for v in x], Sens=12, **WET, **values)
        off = apart_by(loud, [[4 * v for v in side] for side in same])
        yield off > -20, f"without more Sens by {off:.0f} dB"
    return check


# TRLC-LINKS: REQ-SND-838
def one_or_two(knob, x, **values):
    """A check of a stereo width: at 0 both sides are the same, at 100 they are clearly not."""
    def check(rig):
        narrow, wide = (apart_by(*sides) for sides in
                        ([[y] for y in rig.play(x, **{knob: v}, **values)] for v in (0, 100)))
        yield narrow < -60, f"{knob} 0: the sides differ by {narrow:.0f} dB"
        yield wide > -10, f"{knob} 100: by {wide:.0f} dB"
    return check


# TRLC-LINKS: REQ-SND-840
def lit(rig):
    """Bright lifts or lowers the treble by its dB and leaves the bass."""
    flat = gains(rig, (100, 12000), Shift=0, Fine=0, Bright=0)
    for shown in (-6, 9):
        low, high = (a - b for a, b in zip(gains(rig, (100, 12000), Shift=0, Fine=0, Bright=shown), flat, strict=True))
        yield abs(low) < 0.5 and abs(high - shown) < 1, f"Bright {shown}: 100 Hz {low:+.1f}, 12 kHz {high:+.1f} dB"


# TRLC-LINKS: REQ-SND-836
def shines(rig):
    """The same for a voice of the big shifter, with tones; one pole gives most of the lift at 10 kHz."""
    voice = {"Shift 1": 0, "Level 1": 100, "Level 2": 0, "Direct": 0}
    levels = {}
    for shown in (-6, 0, 9):
        heard = Spectrum(rig.play(tone([150, 10000], 2, 0.05), Bright=shown, **voice)[0], 1)
        levels[shown] = heard.line(150), heard.line(10000)
    for shown in (-6, 9):
        low, high = (a - b for a, b in zip(levels[shown], levels[0], strict=True))
        yield abs(low) < 0.5 and 0.7 < high / shown < 1.05, f"Bright {shown}: 150 Hz {low:+.1f}, 10 kHz {high:+.1f} dB"


# TRLC-LINKS: REQ-SND-838
def bucket(rig):
    """Tone opens the line from 2.5 to 11 kHz; Drive bends the wave at about the same level."""
    lost = loss(rig, burst(1.5, 0, 0.05), ({"Tone": 100, **WET}, {"Tone": 0, **WET}))
    yield lost(500) < 1.5 and lost(6000) > 12, f"Tone 0 takes {lost(500):.1f} dB off 500 Hz and {lost(6000):.1f} off 6 kHz"
    clean, bent = (Spectrum(rig.play(tone([300], 1.5, 0.2), Drive=d, Depth=0, **WET)[0], 0.5) for d in (0, 100))
    more = (bent.line(900) - bent.line(300)) - (clean.line(900) - clean.line(300))
    yield more > 10, f"Drive 100 brings {more:.0f} dB more third harmonic"
    yield abs(bent.band(40, 20000) - clean.band(40, 20000)) < 4, "at about the same level"


# TRLC-LINKS: REQ-SND-838
def rests_at(rig):
    """Delay is how late the voices come when they do not move."""
    for ms in (3, 12):
        got = Response(rig, Delay=ms, Depth=0, **WET).late()
        yield abs(got - ms) < 0.4, f"Delay {ms} comes after {got:.1f} ms"


# TRLC-LINKS: REQ-SND-838
def again(rig):
    """With Feedback the shifted sound comes round every Delay ms."""
    for ms in (40, 80):
        y = rig.play(then(ping(2000, 0.01), 0.3), Shift=0, Fine=0, Feedback=80, Delay=ms, **WET)[0]
        e = envelope(y, 0.001)
        got = max(range(25, 110), key=e.__getitem__) - max(range(25), key=e.__getitem__)
        yield abs(got - ms) <= 2, f"Delay {ms} brings it back after {got} ms"


# TRLC-LINKS: REQ-SND-838
def bands(rig):
    """Balance leaves one band alone at each end, and the two meet at Split."""
    for split in (300, 1500):
        far = (split / 12, split, split * 12)
        both, low, high = (gains(rig, far, Depth=0, Split=split, Balance=b) for b in (50, 0, 100))
        yield abs(low[0] - both[0]) < 1 and low[2] < both[2] - 18, f"Split {split}: Balance 0 is the low band"
        yield abs(high[2] - both[2]) < 1 and high[0] < both[0] - 18, f"Split {split}: Balance 100 is the high band"
        yield abs(low[1] - high[1]) < 1, f"Split {split}: they meet there, {low[1] - high[1]:+.1f} dB"


# TRLC-LINKS: REQ-SND-838
def together(a, b):
    """How alike two envelopes move, -1..1."""
    ma, mb = sum(a) / len(a), sum(b) / len(b)
    both, one, two = (sum((x - ma) * (y - mb) for x, y in zip(p, q, strict=True)) for p, q in ((a, b), (a, a), (b, b)))
    return both / math.sqrt(one * two + 1e-12)


# TRLC-LINKS: REQ-SND-838
def sides_turn(knob, probe, **values):
    """A check that the sides pulse together with the knob at 0 and against each other at 100.
    `probe` is a tone of (Hz, seconds before the measurement)."""
    hz, start = probe
    def check(rig):
        for shown, least, most in ((0, 0.99, 1.01), (100, -1.01, -0.8)):
            sides = rig.play(tone([hz], 3 + start), **{knob: shown}, **values)
            got = together(*([10 ** (v / 20) for v in envelope(y, 0.01)][round(100 * start):] for y in sides))
            yield least < got < most, f"{knob} {shown}: the sides move alike by {got:.2f}"
    return check


# TRLC-LINKS: REQ-SND-838
def answers(heard, x, **values):
    """A check that Sens decides which attacks are heard: `x` is soft, and heard at the highest only."""
    def check(rig):
        deaf, awake = (heard(rig.play(x, Sens=s, **values)) for s in (-24, 24))
        yield awake and not deaf, f"a soft note counts with Sens 24 ({awake}) and not with -24 ({deaf})"
    return check


# TRLC-LINKS: REQ-SND-838
def copies_move(channels):
    """Whether the copies of the pings come at unlike times."""
    e = envelope(channels[0], 0.001)
    late = [max(range(15, 100), key=lambda i, n=n: e[400 * n + i]) for n in range(1, 6)]
    return max(late) - min(late) > 5


# TRLC-LINKS: REQ-SND-835
def sings(channels):
    """Whether there is a sound of its own."""
    return rms(channels[0], 0.2, 0.6) > -60


# TRLC-LINKS: REQ-SND-838
def wave_of(rig, menu):
    """The wave of a tremolo that opens and closes entirely, by the mean of its distance from the middle."""
    e = [10 ** (v / 20) for v in envelope(rig.play(tone([2000], 4), Wave=menu, **EVEN)[0], 0.004)[250:]]
    top, bottom = max(e), min(e)
    return sum(abs(2 * (v - bottom) / (top - bottom) - 1) for v in e) / len(e)


EVEN = {**WET, "Speed": 2, "Depth": 100, "Touch Speed": 0, "Touch Depth": 0}


# TRLC-LINKS: REQ-SND-838
def tremolo_waves(rig):
    """A sine is 2/pi from its middle on average, a triangle a half, a square nearly 1."""
    for menu, want in ((SINE, 0.637), (TRIANGLE, 0.5), (SQUARE, 0.93)):
        got = wave_of(rig, menu)
        yield abs(got - want) < 0.05, f"wave {menu}: {got:.2f} from the middle on average, wanted {want}"


# TRLC-LINKS: REQ-SND-838
def side_of(channels, at):
    """Where a sound stands at a time, -1 left to 1 right, by the sine and cosine law."""
    left, right = (10 ** (rms(y, at - 0.01, at + 0.01) / 20) for y in channels)
    return 4 / math.pi * math.atan2(right, left) - 1


# TRLC-LINKS: REQ-SND-838
def pan_waves(rig):
    """The three waves by their places; Random has another place in every cycle."""
    values = {"Speed": 1, "Depth": 100, "Doppler": 0}
    for menu in WAVES:
        y = rig.play(tone([1000], 2), Wave=menu, **values)
        got = [side_of(y, 1 + m) for m in MOMENTS]
        turned = got if got[2] * WAVES[menu][2] > 0 else [-g for g in got]
        yield places(menu, turned), f"wave {menu} stands at {[round(g, 2) for g in got]}, wanted {WAVES[menu]}"
    y = rig.play(tone([1000], 6), Wave=3, **values)
    got = [side_of(y, 0.8 + k) for k in range(5)]
    yield max(got) - min(got) > 0.4, f"Random stands at {[round(g, 2) for g in got]} in five cycles"


# TRLC-LINKS: REQ-SND-838
def shapes(rig):
    """The time of the line moves as a sine at Shape 0, so the pitch does too; as a triangle at 100, so
    the pitch goes to and fro between two values."""
    for shape, least, most in ((0, 0.59, 0.69), (100, 0.82, 1)):
        track = tracks(rig, Speed=2, Depth=40, Shape=shape)[0]
        got = sum(map(abs, track)) / len(track) / swing(track)
        yield least < got < most, f"Shape {shape}: {got:.2f} of the peak on average, wanted {least} to {most}"


# TRLC-LINKS: REQ-SND-838
def far(rig):
    """The rotor is heard to turn less from far away."""
    near_, away = (max(e) - min(e) for e in (
        envelope(rig.play(tone([3000], 4), Rotor=1, Drive=0, Distance=d)[0], 0.01)[200:] for d in (0, 100)))
    yield near_ > away + 3, f"the level moves by {near_:.0f} dB close by and {away:.0f} far away"


# TRLC-LINKS: REQ-SND-838
def keeps_low(rig):
    """What is added has no bass below Low Keep and no treble above Tone. At Mix 100 the direct sound stays at 0.72."""
    x = burst(2, 0, 0.1)
    plain = rig.play(x, Mix=0)[0]
    def added(**values):
        y = rig.play(x, Cross=0, **values, **WET)[0]
        return Spectrum([a - 0.72 * b for a, b in zip(y, plain, strict=True)], 0.3)
    def lost(more, less):
        return [more.band(f / 1.2, f * 1.2) - less.band(f / 1.2, f * 1.2) for f in (200, 800, 2000, 8000)]
    low = lost(added(**{"Low Keep": 50}), added(**{"Low Keep": 800}))
    yield low[0] > 9 and 2 < low[1] < 4.5 and abs(low[3]) < 1, \
        f"Low Keep 800 takes {[round(v, 1) for v in low]} dB off 200, 800, 2000 and 8000 Hz"
    high = lost(added(Tone=16), added(Tone=2))
    yield high[0] < 1.5 and 1.5 < high[2] < 9 and high[3] > 9, f"Tone 2 takes {[round(v, 1) for v in high]} dB off them"


# TRLC-LINKS: REQ-SND-838
def clock_turns(rig):
    """Sweep 1 takes the clock an octave up and down in 1/Speed seconds, and the image of a tone with it."""
    for speed in (0.5, 1):
        y = rig.play(tone([2500], 2 / speed), Rate=6, Sweep=1, Bits=16, Drive=0, Speed=speed, **WET)[0]
        for part, clock in ((0.25, 12000), (0.75, 3000)):
            at, wide = (1 + part) / speed, 0.02 / speed
            got = Spectrum(y, at - wide, at + wide).top(*((7000, 12000) if clock > 6000 else (200, 1500)))
            yield near(got, clock - 2500, 200), f"Speed {speed}: after {at:.2f} s an image at {got:.0f} Hz, wanted {clock - 2500}"


# TRLC-LINKS: REQ-SND-840
def strings_ring(rig):
    """Root moves the whole chord."""
    for root in (0, 12, 19):
        want = 82.4069 * 2 ** (root / 12)
        got = Response(rig, Root=root, Chord=6, Decay=6, Damp=0, Spread=0, **WET).peaks(60, 1.5 * want)
        yield bool(got) and near(got[0], want, 40), f"Root {root} rings at {[round(g) for g in got]} Hz, wanted {want:.0f}"


# TRLC-LINKS: REQ-SND-840
def comb_note(rig):
    for note in (0, 24, 36):
        want = 82.4069 * 2 ** (note / 12)
        got = Response(rig, Note=note, Feedback=90, Damp=0, **WET).peaks(60, 1.5 * want)
        yield bool(got) and near(got[0], want, 40), f"Note {note} peaks at {[round(g) for g in got]} Hz, wanted {want:.0f}"


# TRLC-LINKS: REQ-SND-840
def band_place(rig):
    """The window stands evenly around Center."""
    for center in (300, 2000):
        three = (center / 4, center, center * 4)  # at once: a level that is evened out is the same for all
        s = Spectrum(rig.play(tone(three, 2), Center=center, Move=0, Resonance=0, Width=2, **WET)[0], 1)
        low, mid, high = map(s.line, three)
        yield mid > max(low, high) + 9 and abs(low - high) < 3, \
            f"Center {center}: {low - mid:.0f} dB two octaves below, {high - mid:.0f} above"


# TRLC-LINKS: REQ-SND-835
def resounds(rig):
    """Resonance lifts the harmonic at the corner of the filter: 1.4 to 0.25 in damping is 15 dB."""
    x = tone([110, 220], 2, 0.07)
    flat, sharp = (Spectrum(rig.play(x, Filter=880, Touch=0, Octave=0, Wave=0, Detune=0, Resonance=r, **WET)[0], 1) for r in (0, 100))
    gain = (sharp.line(880) - sharp.line(110)) - (flat.line(880) - flat.line(110))
    yield abs(gain - 15) < 2, f"Resonance 100 lifts 880 Hz by {gain:.1f} dB, wanted 15"


# TRLC-LINKS: REQ-SND-836
def twelve(rig):
    """Split decides which strings get an octave, and Bright how loud the treble of the added ones is."""
    x, off = tone([500], 2), {"Tuning": 0, "Strum": 0}
    high, low = (Spectrum(rig.play(x, Octave=100, Unison=0, Split=v, **off)[1], 1).line(1000) for v in (1000, 120))
    # an octave at 1 kHz behind a second-order cut at four times Split
    yield abs(high - low - 12.9) < 1.5, f"with Split 120 the octave of 500 Hz is {high - low:.1f} dB softer than with 1000, wanted 13"
    # and the unison of 200 Hz what a second-order cut at Split leaves of it: 0.28 or 1.23 of the tone
    low, high = (rms(added(rig, tone([200], 1.5), Octave=0, Unison=100, Split=v, **off), 0.5) for v in (1000, 120))
    yield abs(high - low - 12.7) < 1.5, f"the unison of 200 Hz is {high - low:.1f} dB louder with 120 than with 1000, wanted 13"
    x = tone([8000], 1.5, 0.05)
    plain, dark, bright = (rig.play(x, **v, **off)[1] for v in (
        {"Unison": 0, "Octave": 0}, *({"Unison": 100, "Octave": 0, "Bright": b} for b in (0, 100))))
    dull, shiny = (rms([a - b for a, b in zip(y, plain, strict=True)], 0.5) for y in (dark, bright))
    yield 6 < shiny - dull < 9.5, f"Bright 100 lifts 8 kHz by {shiny - dull:.1f} dB, wanted nearly 9"


# TRLC-LINKS: REQ-SND-836
def mean_time(y, start):
    """Milliseconds after `start` around which a sound lies."""
    power = [10 ** (v / 10) for v in envelope(y[round(start * FS):], 0.001)]
    return sum(i * p for i, p in enumerate(power)) / sum(power)


# TRLC-LINKS: REQ-SND-836
def tracking(start=0, up=7, **values):
    """A check of the splices, `start` seconds into a pattern that is `up` semitones up then: for Chords they lie
    twice as far apart, so the sound comes later, and chords of all kinds are smoother on average."""
    def check(rig):
        late, rough = [], []
        for menu in (0, 1):
            late.append(mean_time(rig.play(silence(start) + then(ping(600, 0.03), 0.3), Tracking=menu, **values)[1], start))
            beside = []
            for notes in CHORDS.values():
                y = rig.play(silence(start) + tone(notes, 1.7, 0.05), Tracking=menu, **values)[1]
                beside.append(Spectrum(y, start + 0.4).beside([f * 2 ** (up / 12) for f in notes], 6, (60, 2000)))
            rough.append(sum(beside) / len(beside))
        yield late[1] > late[0] + 2, f"Chords comes {late[1] - late[0]:.1f} ms later"
        yield rough[1] < rough[0] - 2, f"chords are {rough[0]:.1f} dB rough with Notes, {rough[1]:.1f} with Chords"
    return check


# TRLC-LINKS: REQ-SND-841
def widens(rig):
    """The difference of the sides grows with Width by its share, and is spread longer by Blur."""
    x = then(ping(1000, 0.01), 0.3)
    def side(**values):
        left, right = rig.play(x, **values)
        return [a - b for a, b in zip(left, right, strict=True)]
    half, whole = (rms(side(Width=w)) for w in (50, 100))
    yield rms(side(Width=0)) < -90 and abs(whole - half - 6) < 0.5, f"Width 50 is {whole - half:.1f} dB under 100"
    yield abs(whole - rms(x) - 4.1) < 0.5, f"at 100 the sides differ by {whole - rms(x):.1f} dB of the sound, wanted 0.9 of it both ways"
    long = []
    for blur in (0, 100):
        power = [10 ** (v / 10) for v in envelope(side(Blur=blur), 0.001)]
        mid = sum(i * p for i, p in enumerate(power)) / sum(power)
        long.append(math.sqrt(sum((i - mid) ** 2 * p for i, p in enumerate(power)) / sum(power)))
    yield long[1] > 1.3 * long[0], f"Blur spreads a sound over {long[0]:.1f} to {long[1]:.1f} ms"


SOFT_PINGS = [v for _ in range(6) for v in then(ping(500, 0.04, 0.01), 0.4)]
CHORD = plucked((110, 164.81, 220), 1.5)
TABLE = {
    "filter/auto_wah": [put(peak, ("Center", (300, 2500)), Depth=0, **WET), waves(peak, (850, 1.5), Depth=100, Resonance=100, **WET)],
    "filter/chord_resonator": [strings_ring],
    "filter/comb_filter": [comb_note],
    "filter/pedal_wah": [put(peak, ("Toe", (1200, 4000)), Pedal=100, Body=0, **WET)],
    "filter/random_filter": [put(peak, ("Center", (250, 3000)), Range=0, Resonance=90, **WET)],
    "filter/touch_wah": [sensitive(), opens(("Attack", (20, 100)), (0.0005, 0.1), Sens=18, **WET),
                         opens(("Release", (60, 480)), (0.1, 0.0005), Sens=18, **WET)],
    "filter/tracking_filter": [settles(("Glide", (50, 400)), (tone([110, 220, 330], 1) + tone([220, 440, 660], 3), FS), Touch=0, **WET)],
    "filter/twin_filter": [band_place],
    "modulation/auto_pan": [pan_waves],
    "modulation/bit_crusher": [clock_turns],
    "modulation/bucket_chorus": [bucket],
    "modulation/classic_chorus": [rests_at],
    "modulation/frequency_shifter": [again],
    "modulation/harmonic_tremolo": [bands, pulse(6, 6000, Depth=50, Split=200, Speed=2),
                                    sides_turn("Spread", (6000, 0.5), Split=200, Speed=2)],
    "modulation/loose_doubler": [one_or_two("Spread", CHORD, **WET), answers(copies_move, SOFT_PINGS)],
    "modulation/pattern_tremolo": [cycle(1.0, Speed=4, Pattern=4), cycle(2.0, Speed=2, Pattern=4)],
    "modulation/pitch_vibrato": [shapes],
    "modulation/rotary_speaker": [sides_turn("Mic Spread", (3000, 1.5), Rotor=0, Drive=0, **{"Slow Rate": 2}), far],
    "modulation/stage_phaser": [put(notch, ("Center", (300, 3000)), Stages=0, Depth=0, Feedback=0),
                                waves(notch, (900, 2), Stages=0, Depth=80, Feedback=0)],
    "modulation/still_chorus": [keeps_low],
    "modulation/string_ensemble": [cycle(0.25, **{"Fast Rate": 4, "Slow Depth": 0, "Fast Depth": 100}, **WET),
                                   cycle(0.125, **{"Fast Rate": 8, "Slow Depth": 0, "Fast Depth": 100}, **WET)],
    "modulation/touch_flanger": [sensitive(Feedback=0), settles(("Release", (60, 480)), dropped(), Sens=18, Feedback=0, **WET)],
    "modulation/touch_phaser": [sensitive(Feedback=0), settles(("Attack", (20, 160)), struck(), Sens=36, Feedback=0, **WET),
                                settles(("Release", (60, 480)), dropped(), Sens=18, Feedback=0, **WET)],
    "modulation/touch_tremolo": [tremolo_waves, sensitive(0.1, Depth=0, **{"Touch Depth": 100, "Touch Speed": 0}),
                                 settles(("Release", (100, 800)), dropped(), Sens=18, Depth=0,
                                         **{"Touch Depth": 100, "Touch Speed": 0}, **WET)],
    "pitch/capo": [lit, tracking(Shift=7, Fine=0)],
    "pitch/chord_shifter": [shines],
    "pitch/detune": [one_or_two("Spread", CHORD, **WET)],
    "pitch/feedback_sustainer": [answers(sings, plucked((196,), 1, 0.02), Direct=0, Rise=50)],
    "pitch/follow_synth": [resounds],
    "pitch/dual_shifter": [tracking(Direct=0, Spread=0, **{"Shift 1": 7, "Fine 1": 0, "Level 1": 100, "Level 2": 0})],
    "pitch/octave_stack": [tracking(up=12, Up=100, Down=0, Direct=0, **{"Down 2": 0})],
    "pitch/pitch_pedal": [tracking(Pedal=100, Toe=7, **WET)],
    "pitch/step_shifter": [tracking(2.1, Pattern=1, Speed=0.5, **WET)],
    "pitch/twelve_string": [twelve],
    "reverb/ambience": [one_or_two("Width", CHORD, **WET)],
    "utility/stereo_maker": [widens],
}

if __name__ == "__main__":
    sys.exit(main(TABLE, sys.argv[1:]))
