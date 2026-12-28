#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
"""What makes each pitch effect itself: exact intervals, clean notes, clean chords where they are promised,
and voices that neither flutter nor fade.

  python3 library/test/fx_pitch_test.py [SOUND ...]"""
import itertools
import math
import sys

import sounds
from fx_checks import near, swing
from fx_rig import main
from fx_signal import FS, Spectrum, db, envelope, middle, pitch_track, plucked, rms, silence, tone

WET = {"Mix": 100}
# Steps of the scales in semitones, from the books and not from the sound.
SCALES = {"Major": (0, 2, 4, 5, 7, 9, 11), "Minor": (0, 2, 3, 5, 7, 8, 10), "Dorian": (0, 2, 3, 5, 7, 9, 10),
          "Mixolydian": (0, 2, 4, 5, 7, 9, 10), "Harm Minor": (0, 2, 3, 5, 7, 8, 11),
          "Phrygian": (0, 1, 3, 5, 7, 8, 10), "Lydian": (0, 2, 4, 6, 7, 9, 11)}
PATTERNS = [(0, 12, 0, -12), (0, 7, 12, 7), (0, 4, 7, 12), (0, 3, 7, 12), (0, 5, 7, 12), (0, -5, -12, -24)]
# Open and closed positions and keyboard-like ones, as frequencies.
CHORDS = {"E": (82.41, 123.47, 164.81, 207.65, 246.94, 329.63), "C": (130.81, 164.81, 196, 261.63, 329.63),
          "Dm": (146.83, 220, 293.66, 349.23), "Am": (110, 164.81, 220, 261.63, 329.63),
          "Am7": (110, 164.81, 196, 261.63, 329.63), "Am7 close": (110, 130.81, 164.81, 196),
          "Amaj7": (110, 164.81, 207.65, 277.18, 329.63), "Bbmaj7 high": (233.08, 293.66, 349.23, 440),
          "Dsus4": (146.83, 220, 293.66, 392), "Asus2": (110, 164.81, 220, 246.94, 329.63),
          "G5": (98, 146.83, 196), "A5 high": (220, 329.63, 440)}


# TRLC-LINKS: REQ-SND-836
def allowed(semitones):
    """dB beside the wanted lines. A guitar's own noise and beating lie near -25 dB: small shifts, where the
    ear compares with the known sound, must reach it. A fifth more is a new colour that hides 5 dB more, and
    an octave, where partials lie half or twice as far apart, 7 dB. Fixed before anything was measured."""
    return -25 if abs(semitones) <= 4 else -20 if abs(semitones) <= 7 else -18


# TRLC-LINKS: REQ-SND-836
def shifted(rig, x, semitones):
    """Spectra of three overlapping seconds of a shifted sound."""
    y = rig.play(x, **{"Shift 1": semitones})[0]
    return [Spectrum(y, 1 + 0.5 * k, 2 + 0.5 * k) for k in range(3)]


# TRLC-LINKS: REQ-SND-836
def chords(semitones):
    """A check of every chord moved by so many semitones, as steady partials and as plucked strings."""
    ratio, limit = 2 ** (semitones / 12), allowed(semitones)

    def check(rig):
        for name, notes in CHORDS.items():
            wanted = [f * ratio for f in notes]
            parts = shifted(rig, tone(notes, 3, 0.05), semitones)
            worst = max(s.beside(wanted, 5, (30, 20000)) for s in parts)
            yield worst < limit, f"{name}, steady, by {semitones:+d}: {worst:.1f} dB beside the notes"
            levels = [parts[1].band(f - 5, f + 5) - db(0.05) + 3 for f in wanted]
            yield max(map(abs, levels)) < 4, f"{name} by {semitones:+d}: notes at {min(levels):.1f} to {max(levels):.1f} dB"
            strings = [f * k for f in wanted for k in range(1, 40)]
            worst = max(s.beside(strings, 5, (30, 1500 * ratio)) for s in shifted(rig, plucked(notes, 3), semitones))
            yield worst < limit, f"{name}, plucked, by {semitones:+d}: {worst:.1f} dB beside the notes"
    return check


# TRLC-LINKS: REQ-SND-836
def prompt(rig):
    """The shifted sound is up within 50 ms, and at high notes within 30."""
    for (f, most), up in itertools.product(((110, 50), (440, 45), (1500, 30)), (-12, 2, 12)):
        y = rig.play(silence(0.5) + tone([f], 0.5), **{"Shift 1": up})[0]
        e = envelope(y, 0.002)
        half = max(e) - 6
        late = 2 * next((i for i, v in enumerate(e) if v > half), len(e)) - 500
        yield late <= most, f"{f} Hz at half level after {late} ms"


# TRLC-LINKS: REQ-SND-835
def note_at(rig, moved, **values):
    """(frequency found, dB of the rest beside its partials) for each side, of a note with three partials;
    moved: (its frequency, the semitones by which it should be shifted)."""
    f, semitones = moved
    want = f * 2 ** (semitones / 12)
    sides = [Spectrum(y, 1) for y in rig.play(tone([f, 2 * f, 3 * f], 2.5, 0.07), **values)]
    return [(s.top(want / 1.04, want * 1.04), s.beside([want * k for k in (1, 2, 3)], 5, (30, 12000))) for s in sides]


# TRLC-LINKS: REQ-SND-835, REQ-SND-836
def moves(shifts, control, **values):
    """A check that single notes come out at every shift within 5 cents, 25 dB over what lies beside."""
    def check(rig):
        for semitones in shifts:
            for f in (82.41, 146.83, 329.63, 659.26):
                got, rest = note_at(rig, (f, semitones), **{control: semitones, **values})[0]
                want = f * 2 ** (semitones / 12)
                yield near(got, want, 5) and rest < -25, \
                    f"{f:.0f} Hz by {semitones:+g}: {1200 * math.log2(got / want):+.0f} cents, {rest:.0f} dB beside"
    return check


# TRLC-LINKS: REQ-SND-836
def light(rig):
    """A shifter that splices notes says in its description that chords belong to the big one."""
    yield "Chord Shifter" in rig.sound.meta["description"], "the description points to the Chord Shifter for chords"


# TRLC-LINKS: REQ-SND-836
def every_splice(rig):
    """Notes of five periods in 540, 604 ... 988 samples: their best splice is the last lag of one of the eight
    groups that are searched in turn."""
    for lag in range(540, 1000, 64):
        f = 5 * FS / lag
        got, rest = note_at(rig, (f, 7), Shift=7, Tracking=0)[0]
        yield near(got, f * 2 ** (7 / 12), 5) and rest < -25, f"splices of {lag} samples: {rest:.0f} dB beside"


# TRLC-LINKS: REQ-SND-839
def rests(**values):
    """A check that the sound passes unchanged with these settings."""
    def check(rig):
        x = tone([110, 277, 1760], 1.5, 0.05)
        y = rig.play(x, **values)[0]
        off = rms([a - b for a, b in zip(x, y, strict=True)], 1)
        yield off < -80, f"{values} differs from the input by {off:.0f} dBFS"
    return check


# TRLC-LINKS: REQ-SND-836
def two_at_once(rig):
    """Both voices move a chord: every note of both is there, and little beside them."""
    for name, semitones in itertools.product(("G5", "Am", "Dm"), ((7, -5), (3, 12), (-12, 4))):
        notes = [[f * 2 ** (s / 12) for f in CHORDS[name]] for s in semitones]
        y = rig.play(tone(CHORDS[name], 3, 0.03), Spread=100, **{"Shift 1": semitones[0], "Shift 2": semitones[1], "Level 1": 100, "Level 2": 100})
        for side, wanted, moved in zip(y, notes, semitones, strict=True):
            s = Spectrum(side, 1)
            levels = [s.band(f - 3, f + 3) - db(0.03) + 3 for f in wanted]
            yield max(levels) - min(levels) < 6, f"{name} by {moved:+d} beside the other: notes within {max(levels) - min(levels):.1f} dB"
            yield s.beside(wanted, 5, (30, 20000)) < allowed(moved), f"{name} by {moved:+d}: {s.beside(wanted, 5, (30, 20000)):.0f} dB beside the notes"


# TRLC-LINKS: REQ-SND-836
def bass(rig):
    """The lowest strings of a bass keep their fundamental: it stands as loud against its octave as it was played."""
    for f, semitones in itertools.product((30.87, 41.2, 55), (-5, 2, 12)):
        want = f * 2 ** (semitones / 12)
        s = Spectrum(rig.play(tone([f, 2 * f, 3 * f], 2.5, 0.07), **{"Shift 1": semitones})[0], 1)
        lost = s.band(2 * want - 2, 2 * want + 2) - s.band(want - 2, want + 2)
        yield abs(lost) < 1, f"{f:g} Hz by {semitones:+d}: the fundamental lacks {lost:.1f} dB"
        yield near(s.top(want / 1.1, want * 1.1), want, 10) and s.beside([want, 2 * want, 3 * want], 3, (15, 2000)) < -25, "at its place and alone"


# TRLC-LINKS: REQ-SND-835
def fine(rig):
    """Fine moves by the cents it shows."""
    for cents in (-50, 50):
        got, _ = note_at(rig, (330, cents / 100), Shift=0, Fine=cents)[0]
        yield near(got, 330 * 2 ** (cents / 1200), 3), f"Fine {cents}: {1200 * math.log2(got / 330):+.1f} cents"


# TRLC-LINKS: REQ-SND-836
def steady(y, start=1.0):
    """How many dB the level of a sound moves."""
    e = envelope(y[round(start * FS):], 0.02)[:-1]
    return max(e) - min(e)


# TRLC-LINKS: REQ-SND-836
def detunes(rig):
    """Left goes down and right up by the cents shown; each copy is as steady as the note it copies."""
    for f, cents in itertools.product((110, 330, 990), (9, 50)):
        for y, wanted in zip(rig.play(tone([f], 4), Detune=cents, **WET), (-cents, cents), strict=True):
            got = 1200 * math.log2(Spectrum(y, 1).top(f / 1.05, f * 1.05) / f)
            yield abs(got - wanted) < 1.5, f"{f} Hz, Detune {cents}: {got:+.1f} cents, wanted {wanted:+d}"
            yield steady(y) < 3, f"{f} Hz, Detune {cents}: the copy fades by {steady(y):.1f} dB"
    y = rig.play(silence(0.5) + tone([500], 0.5), Delay=40, Detune=0, **WET)[0]
    e = envelope(y, 0.002)
    late = 2 * next(i for i, v in enumerate(e) if v > max(e) - 6) - 500
    yield 28 <= late <= 62, f"Delay 40: the copy comes after {late} ms"


# TRLC-LINKS: REQ-SND-836
def added(rig, x, **values):
    """What the second strings add to x: the sound less the same sound without them."""
    right = rig.play(x, **values)[1]
    plain = rig.play(x, **{**values, "Octave": 0, "Unison": 0})[0]
    return [r - p for r, p in zip(right, plain, strict=True)]


# TRLC-LINKS: REQ-SND-836
def pairs(rig):
    """Low strings get an octave and nothing else, high ones a unison out of tune; both are steady."""
    y = added(rig, tone([110], 3), Octave=100, Unison=0, Tuning=10, Split=300)
    s = Spectrum(y, 1)
    want = 220 * 2 ** (10 / 1200)
    yield near(s.top(60, 1000), want, 4), f"110 Hz gets {s.top(60, 1000):.1f} Hz, wanted {want:.1f}"
    yield s.beside([want], 5, (40, 5000)) < -20, f"{s.beside([want], 5, (40, 5000)):.0f} dB beside the octave"
    for f in (660, 990):
        y = added(rig, tone([f], 4), Octave=0, Unison=100, Tuning=10, Split=300)
        got = 1200 * math.log2(Spectrum(y, 1).top(f / 1.05, f * 1.05) / f)
        yield abs(got - 10) < 2, f"{f} Hz gets a partner {got:+.1f} cents off, wanted +10"
        yield steady(y) < 3, f"the partner of {f} Hz fades by {steady(y):.1f} dB"
    late = []
    for strum in (0, 30):
        e = envelope(added(rig, silence(0.5) + tone([660], 0.5), Octave=0, Unison=100, Strum=strum), 0.001)
        late.append(next(i for i, v in enumerate(e) if v > max(e) - 6) - 500)
    yield 27 <= late[1] - late[0] <= 33, f"Strum 30 strikes {late[1] - late[0]} ms later"


# TRLC-LINKS: REQ-SND-835
def pedal(rig):
    """The pedal goes from Heel to Toe, half way at half; Jump goes to Toe while held; Glide takes its time."""
    for at, heel, toe in ((0, -5, 12), (100, 0, 12), (100, 0, -24), (50, 0, 12), (25, -12, 0)):
        want = heel + (toe - heel) * at / 100
        got, _ = note_at(rig, (330, want), Pedal=at, Heel=heel, Toe=toe, **WET)[0]
        yield near(got, 330 * 2 ** (want / 12), 5), f"Pedal {at} from {heel} to {toe}: {12 * math.log2(got / 330):+.2f} st"
    y = rig.play(tone([330], 3), [(FS, {"Jump": 1}), (2 * FS, {"Jump": 0})], Pedal=0, Toe=7, Glide=5, **WET)[0]
    held, back = Spectrum(y, 1.3, 1.9).top(200, 800), Spectrum(y, 2.3, 2.9).top(200, 800)
    yield near(held, 330 * 2 ** (7 / 12), 5) and near(back, 330, 2), f"Jump: {held:.0f} Hz, then {back:.0f}"
    places = []
    for glide in (20, 500):
        y = rig.play(tone([330], 3), [(FS, {"Pedal": 100})], Pedal=0, Toe=12, Glide=glide, **WET)[0]
        places.append(12 * math.log2(Spectrum(y, 1.2, 1.35).top(300, 700) / 330))
    yield places[0] > 11.5 and 3 < places[1] < 8, f"after 0.27 s Glide 20 is at {places[0]:.1f}, 500 at {places[1]:.1f} st"


# TRLC-LINKS: REQ-SND-835
def sequence(rig):
    """Each pattern plays its four intervals in turn, at Speed or on the beat; Length cuts the steps."""
    x = tone([330], 3.2)
    for number, wanted in enumerate(PATTERNS):
        y = rig.play(x, Pattern=number, Speed=2, Glide=1, Length=100, **WET)[0]
        got = [round(12 * math.log2(Spectrum(y, 0.5 * k + 0.12, 0.5 * k + 0.48).top(70, 760) / 330), 1) for k in range(4)]
        yield all(abs(g - w) < 0.15 for g, w in zip(got, wanted, strict=True)), f"pattern {number} plays {got}, wanted {wanted}"
    y = rig.play(x, Pattern=6, Speed=2, Glide=1, Length=100, **WET)[0]
    got = [12 * math.log2(Spectrum(y, 0.5 * k + 0.12, 0.5 * k + 0.48).top(100, 2000) / 330) for k in range(6)]
    yield all(abs((g + 12) / 5 - round((g + 12) / 5)) < 0.05 for g in got) and len({round(g) for g in got}) > 2, \
        f"Random plays {[round(g, 1) for g in got]}, fourths apart"
    y = rig.play(x, Pattern=1, Sync=9, tempo=150, Glide=1, Length=100, **WET)[0]
    got = 12 * math.log2(Spectrum(y, 0.5, 0.78).top(300, 700) / 330)
    yield abs(got - 7) < 0.2, f"the second quarter at 150 bpm is at {got:.1f} st"
    y = rig.play(x, Pattern=0, Speed=1, Length=50, **WET)[0]
    yield rms(y, 1.1, 1.45) > rms(y, 1.6, 1.95) + 40, "Length 50 leaves half of a step silent"


# TRLC-LINKS: REQ-SND-837
def melody(notes, length=0.35):
    """The notes (MIDI) one after the other, with three partials."""
    x = []
    for n in notes:
        f = 440 * 2 ** ((n - 69) / 12)
        part = tone([f, 2 * f, 3 * f], length, 0.06)
        fade = 240
        x += [v * min(1, i / fade, (len(part) - i) / fade) for i, v in enumerate(part)]
    return x


# TRLC-LINKS: REQ-SND-837
def harmony(steps, menu, voice):
    """A check of one voice, `steps` of the scale away from every note of every scale, in two keys."""
    def check(rig):
        for number, (scale, places) in enumerate(SCALES.items()):
            root = 57 + (number * 5) % 12  # another key for each scale
            notes = [root + p for p in places]
            wanted = [places[(d + steps) % 7] + 12 * ((d + steps) // 7) - places[d] for d in range(7)]
            other = 3 - voice
            y = rig.play(melody(notes), Key=root % 12, Scale=number, Direct=0, Glide=1, Spread=0,
                         **{f"Voice {voice}": menu, f"Level {voice}": 100, f"Level {other}": 0})[0]
            got = []
            for k, (n, w) in enumerate(zip(notes, wanted, strict=True)):
                f = 440 * 2 ** ((n - 69) / 12)
                s = Spectrum(y, 0.35 * k + 0.14, 0.35 * k + 0.34)
                got.append(max(range(w - 2, w + 3), key=lambda q, f=f, s=s: s.band(f * 2 ** ((q - 0.4) / 12), f * 2 ** ((q + 0.4) / 12))))
            yield got == wanted, f"voice {voice}, {steps:+d} steps in {scale} on {root % 12}: {got}, wanted {wanted}"
    return check


# TRLC-LINKS: REQ-SND-835
def divides(rig):
    """One and two octaves below every note of guitar and bass, from the low E of a bass on."""
    for f in (41.2, 55, 82.41, 196, 392):
        for label, down in (("Octave 1", 2), ("Octave 2", 4)):
            y = rig.play(tone([f, 2 * f, 3 * f], 3, 0.07), Direct=0, Shape=0, Tone=500,
                         **{"Octave 1": 0, "Octave 2": 0, label: 100})[0]
            s, want = Spectrum(y, 1), f / down
            rest = s.beside([want * k for k in range(1, round(3000 / want))], 0.3 * want, (5, 3000))
            yield s.line(want) > s.band(5, 3000) - 12 or want < 25, f"{label} of {f:g} Hz: {want:.1f} Hz is there"
            yield rest < -25, f"{label} of {f:g} Hz: {rest:.0f} dB beside the harmonics of {want:.1f} Hz"
    round_, square = (Spectrum(rig.play(tone([196], 2), Direct=0, Shape=s, Tone=3000, **{"Octave 1": 100, "Octave 2": 0})[0], 1)
                      for s in (0, 100))
    third, fifth = (square.line(98 * k) - square.line(98) for k in (3, 5))
    yield abs(third + 9.5) < 3 and abs(fifth + 14) < 4, f"Shape 100 is a square: harmonics at {third:.0f} and {fifth:.0f} dB"
    # sin 2x turned over at every second wave: cos x (1 + 1/3) and cos 3x (1 - 1/5), 4.4 dB less
    step = round_.line(294) - round_.line(98)
    yield abs(step + 4.4) < 1, f"Shape 0 is the string turned over where it crosses zero: harmonic 3 at {step:.1f} dB, wanted -4.4"


# TRLC-LINKS: REQ-SND-835
def synthesizes(rig):
    """The oscillators play the note, in the octave chosen, a few cents apart, and follow its loudness."""
    base = {**WET, "Detune": 0, "Wave": 0, "Filter": 6000, "Touch": 0, "Glide": 2}
    for f, octave in ((41.2, 0), (82.41, -1), (196, -2), (196, 1), (440, 0)):
        got = Spectrum(rig.play(tone([f, 2 * f, 3 * f], 2.5, 0.07), Octave=octave, **base)[0], 1)
        want = f * 2 ** octave
        level = got.line(want)
        yield level > -40 and near(got.top(0.7 * want, 1.4 * want), want, 10), \
            f"{f:g} Hz, octave {octave}: {got.top(0.7 * want, 1.4 * want):.1f} Hz, wanted {want:.1f}"
        below = got.band(0.2 * want, 0.8 * want)
        yield below < level - 15, f"below the note {below - level:.0f} dB"
    x = tone([196, 392], 2, 0.07)
    saw, square = (Spectrum(rig.play(x, **{**base, "Octave": 0, "Wave": w})[0], 1) for w in (0, 100))
    yield square.line(392) < saw.line(392) - 15, "Wave 100 is a square without even harmonics"
    pair = Spectrum(rig.play(tone([196, 392], 5, 0.07), **{**base, "Octave": 0, "Detune": 50})[0], 1)
    f = 196 * 2 ** (50 / 1200)
    yield pair.band(f - 1, f + 1) > pair.band(195, 197) - 6, "Detune 50 puts the second oscillator 50 cents up"
    soft, loud = (rms(rig.play(tone([196, 392], 1.5, a), **base)[0], 1) for a in (0.01, 0.1))
    yield 14 < loud - soft < 26, f"20 dB louder playing gives {loud - soft:.0f} dB"
    yield rms(rig.play(tone([196], 1) + silence(1.5), **base)[0], 2) < -70, "silent when the string is"
    y = pitch_track(rig.play(tone([196], 1) + tone([392], 1), **{**base, "Octave": 0, "Glide": 400})[0], 280)
    early = 280 * 2 ** (y[215] / 1200)
    yield early < 340, f"Glide 400 is at {early:.0f} Hz after 75 ms, on the way from 196 to 392"


# TRLC-LINKS: REQ-SND-835
def octaves(rig):
    """Up, Down and Down 2 set the level of their own octave."""
    for label, semitones in (("Up", 12), ("Down", -12), ("Down 2", -24)):
        values = {"Up": 0, "Down": 0, "Down 2": 0, "Direct": 0, "Tone": 12, "Tracking": 0}
        got, rest = note_at(rig, (220, semitones), **{**values, label: 100})[0]
        yield near(got, 220 * 2 ** (semitones / 12), 5) and rest < -20, f"{label}: {got:.1f} Hz, {rest:.0f} dB beside"


# TRLC-LINKS: REQ-SND-835
def two_voices(rig):
    """Each voice has its interval, fine tuning and level, and its side."""
    off = {"Direct": 0, "Level 1": 0, "Level 2": 0, "Fine 1": 0, "Fine 2": 0, "Tracking": 0, "Tone": 16}
    for voice, side in ((1, 0), (2, 1)):
        for semitones in (-24, -12, -5, 7, 24):
            got, _ = note_at(rig, (220, semitones), **{**off, f"Level {voice}": 100, f"Shift {voice}": semitones})[side]
            yield near(got, 220 * 2 ** (semitones / 12), 5), f"voice {voice} by {semitones:+d}: {got:.1f} Hz"
        got, _ = note_at(rig, (220, 7.5), **{**off, f"Level {voice}": 100, f"Shift {voice}": 7, f"Fine {voice}": 50})[side]
        yield near(got, 220 * 2 ** (7.5 / 12), 5), f"Fine {voice} adds half a semitone"
        y = rig.play(tone([220], 1), **{**off, f"Level {voice}": 100, "Spread": 100})
        yield rms(y[side], 0.5) > rms(y[1 - side], 0.5) + 40, f"voice {voice} goes to side {side}"


# TRLC-LINKS: REQ-SND-836
def places(rig):
    """Spread puts the voices of the chord shifter to the sides, Direct lets the note itself through at once."""
    base = {"Shift 1": 7, "Shift 2": -5, "Level 1": 100, "Level 2": 100, "Spread": 100}
    y = rig.play(tone([330], 2), **base)
    up, down = 330 * 2 ** (7 / 12), 330 * 2 ** (-5 / 12)
    left, right = (Spectrum(c, 1) for c in y)
    yield left.line(up) > left.line(down) + 30 and right.line(down) > right.line(up) + 30, "voice 1 left, voice 2 right"
    y = rig.play(tone([330], 1), **{"Level 1": 0, "Level 2": 0, "Direct": 100})
    yield abs(rms(middle(y), 0.01, 0.05) - rms(tone([330], 1), 0.01, 0.05)) < 0.5, "Direct has no delay"
    for voice in (1, 2):
        got, _ = note_at(rig, (330, 0.5), **{"Level 1": 0, "Level 2": 0, f"Level {voice}": 100, f"Shift {voice}": 0, f"Fine {voice}": 50})[0]
        yield near(got, 330 * 2 ** (0.5 / 12), 3), f"Fine {voice} adds half a semitone"


# TRLC-LINKS: REQ-SND-835
def howls(rig):
    """After Rise the chosen harmonic of the note sounds, as loud as the note was; it ends with the note unless
    Hold is on."""
    x = silence(0.2) + tone([196, 392], 3.3, 0.1)
    base = {"Direct": 0, "Vibrato": 0, "Grit": 0, "Feedback": 100, "Sens": 6}
    for harmonic in (1, 2, 3, 4, 5):
        s = Spectrum(rig.play(x, Harmonic=harmonic, Rise=200, **base)[0], 1.5)
        got = s.top(100, 1500)
        yield near(got, 196 * harmonic, 5) and -40 < s.line(196 * harmonic) < -12, f"Harmonic {harmonic}: {got:.0f} Hz"
    slow, quick = (envelope(rig.play(x, Harmonic=2, Rise=r, **base)[0], 0.02) for r in (3000, 100))
    yield quick[40] > slow[40] + 12, f"0.6 s into the note Rise 3000 is {quick[40] - slow[40]:.0f} dB lower than 100"
    x = silence(0.2) + tone([196, 392], 1.3, 0.1) + silence(3)
    for hold in (0, 1):
        y = rig.play(x, Harmonic=1, Rise=200, Hold=hold, **base)[0]
        held = rms(y, 3.5, 4.4)
        yield (held > -35) if hold else (held < -70), f"Hold {hold}: {held:.0f} dBFS 2 s after the string"
    pure, dirty = (Spectrum(rig.play(x, Harmonic=1, Rise=100, Hold=1, **{**base, "Grit": g})[0], 2) for g in (0, 100))
    yield dirty.line(588) - dirty.line(196) > -25 > pure.line(588) - pure.line(196), "Grit adds harmonics"
    y = rig.play(x, Harmonic=1, Rise=100, Hold=1, **{**base, "Vibrato": 40})[0]
    got = swing(pitch_track(y, 196)[400:800])
    yield 30 < got < 48, f"Vibrato 40 wavers by {got:.0f} cents"
    yield abs(rms(rig.play(x, Feedback=0, Direct=100)[0], 0.5, 1.4) - rms(x, 0.5, 1.4)) < 1.2, "Feedback 0 leaves the note"


SMALL = (-5, -3, -2, -1, 1, 2, 3, 5)
# TRLC-LINKS: REQ-SND-849
def forgets(rig):
    """A chord that comes when the last one has died away sounds as the first did: nothing is kept of the last remains,
    which rounding decides."""
    apart = 1 << 18  # samples: a whole number of steps of every range
    chord = [v * min(1.0, (apart / 4 - i) / 4800) for i, v in enumerate(plucked([110, 164.8, 220, 277.2], apart / 4 / FS))]
    y = rig.play([*chord, *[0.0] * (apart - len(chord)), *chord], Direct=0)[0]
    first, second = y[:len(chord)], y[apart:]
    beside = db(math.dist(first, second) / math.hypot(*first))
    yield beside < -80, f"a chord after a pause is {beside:.0f} dB beside the first"


# TRLC-LINKS: REQ-SND-836
def reads_its_own(rig):
    """Nothing that lies behind the spectrum of a voice reaches the sound (chord_shifter_test.c)."""
    test = rig.sound.dir / "chord_shifter_test"
    sounds.must("gcc", ["gcc", "-O1", "-I", sounds.HERE, "-I", sounds.LIB / "lib", "-I", sounds.ABI,
                        sounds.HERE / "chord_shifter_test.c", "-o", test, "-lm"])
    done = sounds.run([test])
    yield done.returncode == 0, done.stdout.strip().replace("\n", "; ")


TABLE = {
    "pitch/analog_octaver": [divides],
    "pitch/capo": [moves((-12, -7, *SMALL, 7, 12), "Shift", Tracking=0), every_splice, fine, light, rests(Shift=0, Fine=0)],
    "pitch/chord_shifter": [*(chords(s) for s in range(-12, 13)), bass, two_at_once, prompt, places, forgets, reads_its_own],
    "pitch/detune": [detunes],
    "pitch/dual_shifter": [two_voices, light],
    "pitch/feedback_sustainer": [howls],
    "pitch/follow_synth": [synthesizes],
    "pitch/pitch_pedal": [pedal, light, rests(Pedal=0, Heel=0, Mix=100)],
    "pitch/octave_stack": [octaves, light],
    "pitch/scale_harmony": [harmony(2, 2, 1), harmony(4, 4, 2), harmony(5, 5, 1), harmony(3, 3, 2), harmony(-2, -2, 1),
                            harmony(-3, -3, 2), harmony(7, 7, 1), harmony(-7, -7, 2), harmony(-4, -4, 1),
                            harmony(-5, -5, 2)],
    "pitch/step_shifter": [sequence, light],
    "pitch/twelve_string": [pairs, light],
}

if __name__ == "__main__":
    sys.exit(main(TABLE, sys.argv[1:]))
