# ENGMODEL-OWNER-UNIT: FU-SND-GUITAR-MIDI
# SPDX-License-Identifier: GPL-3.0-or-later
"""The played test cases for guitar to MIDI, on the strings of pluck.py."""
from dataclasses import dataclass, replace
from functools import cache, partial
from itertools import product

import numpy as np
from pluck import FS, Case, Line, Note, Touch, finish, scrape
from scipy.signal import lfilter

LEVELS = (0.05, 0.16, 0.5)


# TRLC-LINKS: REQ-SND-860
def loose(rng, touch):
    """A pluck as hands vary it."""
    return replace(touch, noise=rng.uniform(0.03, 0.3), damp_ms=rng.uniform(1.5, 6),
                   where=rng.uniform(0.06, 0.25), pickup=rng.choice([0.06, 0.12, 0.24]),
                   bright=rng.uniform(0.5, 1.3), length=0.5)


# TRLC-LINKS: REQ-SND-860
def climb(rng, touch, frets):
    """Fret by fret up one string, some notes damped before the next, some run together."""
    line, t = Line(rng, 0.7 + 0.4325 * frets), 0.25
    for f in range(frets):
        line.pluck(t, touch.open_note + f, loose(rng, touch))
        line.truth.append(Note(t, touch.open_note + f, 'pluck', touch.level))
        if rng.random() < 0.4:
            line.damp(t + 0.33)
        t += 0.42 + rng.uniform(0, 0.0125)
    return line


# TRLC-LINKS: REQ-SND-860
def neck(rng, strings, frets):
    """Every fret of every string at three levels."""
    cases = []
    for (s, o), level in product(enumerate(strings), LEVELS):
        line = climb(rng, Touch(o, level), frets)
        cases.append(Case('neck s%d %.2f' % (s, level), finish(rng, line.x), line.truth, s))
    return cases


# TRLC-LINKS: REQ-SND-869
def repeats(rng, strings, _frets):
    """One note picked again every 160 or 100 ms."""
    cases = []
    for (s, o), gap in product(enumerate(strings), (0.16, 0.1)):
        line, t, n = Line(rng, 3.0), 0.25, o + int(rng.integers(0, 13))
        while t < 2.7:
            level = rng.uniform(0.15, 0.35)
            line.pluck(t, n, Touch(o, level, noise=rng.uniform(0.08, 0.3), length=0.3,
                                   damp_ms=rng.uniform(3, 8), where=rng.uniform(0.06, 0.2)))
            line.truth.append(Note(t, n, 'repeat', level))
            t += gap * rng.uniform(0.95, 1.05)
        cases.append(Case('repeat s%d %.2f' % (s, gap), finish(rng, line.x), line.truth, s))
    return cases


# TRLC-LINKS: REQ-SND-878
def legatos(rng, strings, _frets):
    """A pluck, a hammer-on of 1 to 4 frets and the pull-off."""
    cases = []
    for (s, o), up in product(enumerate(strings), (1, 2, 3, 4)):
        line, n = Line(rng, 1.6), o + int(rng.integers(1, 12))
        line.pluck(0.25, n, Touch(o, 0.3))
        line.legato(0.6, n + up, Touch(o, 0.18, where=0.4))
        line.legato(0.95, n, Touch(o, 0.15, where=0.35))
        truth = [Note(0.25, n, 'pluck'), Note(0.6, n + up, 'hammer'), Note(0.95, n, 'pull-off')]
        cases.append(Case('legato s%d +%d' % (s, up), finish(rng, line.x), truth, s))
    return cases


# TRLC-LINKS: REQ-SND-878
def phrases(rng, strings, _frets):
    """Notes picked one after the other on one string, up to four frets apart, soft and hard."""
    cases = []
    for (s, o), part in product(enumerate(strings), range(3)):
        line, t, n = Line(rng, 4.0), 0.25, o + int(rng.integers(3, 10))
        while t < 3.7:
            line.pluck(t, n, loose(rng, Touch(o, rng.uniform(0.08, 0.45))))
            line.truth.append(Note(t, n, 'pluck'))
            n = int(np.clip(n + rng.choice([-4, -3, -2, -1, 1, 2, 3, 4]), o, o + 14))
            t += rng.uniform(0.12, 0.45)
        cases.append(Case('phrase s%d %d' % (s, part), finish(rng, line.x), line.truth, s))
    return cases


# TRLC-LINKS: REQ-SND-861, REQ-SND-862, REQ-SND-864, REQ-SND-868, REQ-SND-869
def solos(rng, strings, _frets):
    """As people play: soft and hard picks on a string that rings on, some on the same fret again, and
    three notes of ten hammered on or pulled off."""
    return three_each('solo', strings, partial(solo, rng))


# TRLC-LINKS: REQ-SND-864
def solo(rng, open_note):
    line, notes = Line(rng, 4.0), [Note(0.25, open_note + int(rng.integers(3, 10)), 'pluck', rng.uniform(0.08, 0.45))]
    while (t := notes[-1].t + rng.uniform(0.12, 0.45)) < 3.7:
        notes.append(follow(rng, replace(notes[-1], t=t), open_note))
    level = 0
    for n in notes:
        level = n.level or level
        if n.kind == 'pluck':
            line.pluck(n.t, n.note, loose(rng, Touch(open_note, level)))
        else:
            line.legato(n.t, n.note, Touch(open_note, level * rng.uniform(0.4, 0.8), where=0.4))
    return finish(rng, line.x), notes


# TRLC-LINKS: REQ-SND-864
def follow(rng, last, open_note):
    """The next note at the time of `last`, up to four frets away from it."""
    n = int(np.clip(last.note + rng.integers(-4, 5), open_note, open_note + 14))
    if n != last.note and rng.random() < 0.3:
        return Note(last.t, n, 'hammer' if n > last.note else 'pull-off')
    return Note(last.t, n, 'pluck', rng.uniform(0.08, 0.45))


# TRLC-LINKS: REQ-SND-878
def slides(rng, strings, _frets):
    """A slide over 2 to 7 frets, 22 to 50 ms each; the frets between may sound."""
    cases = []
    for (s, o), way in product(enumerate(strings), (2, 5, -3, 7)):
        n, step, sign = o + int(rng.integers(4, 12)), rng.uniform(0.022, 0.05), int(np.sign(way))
        t = np.arange(int(1.3 * FS)) / FS
        fret = np.clip(np.floor((t - 0.4) / step) + 1, 0, abs(way))
        pitch = n + sign * lfilter([0.02], [1, -0.98], fret)          # a fret takes about 1 ms
        line = Line(rng, 1.6)
        line.pluck(0.25, pitch, Touch(o, 0.3))
        between = tuple(n + sign * i for i in range(1, abs(way)))
        truth = [Note(0.25, n, 'pluck'),
                 Note(0.65 + step * (abs(way) - 1), n + way, 'slide', allow=between)]
        cases.append(Case('slide s%d %+d' % (s, way), finish(rng, line.x), truth, s))
    return cases


# TRLC-LINKS: REQ-SND-863
def bend_curve(rng, semitones):
    """Up within 90 to 250 ms, held, and back, in semitones over 1.7 s."""
    t, rise = np.arange(int(1.7 * FS)) / FS, rng.uniform(0.09, 0.25)
    c = np.interp(t, [0.3, 0.3 + rise, 0.9, 0.9 + rise], [0, 1, 1, 0])
    return semitones * 0.5 * (1 - np.cos(np.pi * c))


# TRLC-LINKS: REQ-SND-863
def vibrato_curve(_rng, semitones):
    """5.5 Hz above the note, as fingers do it, from 250 ms on."""
    t = np.arange(int(1.7 * FS)) / FS
    return semitones * np.clip((t - 0.25) / 0.2, 0, 1) * 0.5 * (1 - np.cos(2 * np.pi * 5.5 * t))


# TRLC-LINKS: REQ-SND-863
def bends(rng, strings, _frets):
    cases = []
    shapes = ((bend_curve, 1), (bend_curve, 2), (vibrato_curve, 0.25), (vibrato_curve, 0.6))
    for (s, o), (shape, depth) in product(enumerate(strings), shapes):
        n = o + int(rng.integers(5, 13))
        pitch = n + shape(rng, depth)
        line = Line(rng, 2.0)
        line.pluck(0.25, pitch, Touch(o, 0.3))
        name = '%s s%d %.2f' % (shape.__name__, s, depth)
        cases.append(Case(name, finish(rng, line.x), [Note(0.25, n, 'pluck')], s, pitch))
    return cases


# TRLC-LINKS: REQ-SND-866
def overlaps(rng, strings, _frets):
    """Melodies whose notes ring 50 to 150 ms into the next one on another string."""
    cases = []
    for c in range(8):
        x, truth, t, s = np.zeros(int(3.2 * FS)), [], 0.25, int(rng.integers(0, len(strings)))
        while t < 2.8:
            o, level = strings[s], rng.uniform(0.2, 0.4)
            n = o + int(rng.integers(0, 8))
            line = Line(rng, 3.2)
            line.pluck(t, n, Touch(o, level, noise=0.12, t60=2.5))
            line.damp(t + 0.3 + rng.uniform(0.05, 0.15), 120)
            x += line.x
            truth.append(Note(t, n, 'overlap', level))
            t += 0.3 * rng.uniform(0.9, 1.1)
            s = int(np.clip(s + rng.choice([-1, 1]), 0, len(strings) - 1))
        cases.append(Case('overlap %d' % c, finish(rng, x), truth))
    return cases


# TRLC-LINKS: REQ-SND-865
def muted(rng, strings, _frets):
    """Dead notes, six per string: no pitch is meant, so every note on is a false one."""
    cases = []
    for s, o in enumerate(strings):
        x = np.zeros(2 * FS)
        for i in range(6):
            line = Line(rng, 2.0)
            line.pluck(0.25 + 0.28 * i, o + rng.uniform(0, 12),
                       Touch(o, 0.25, noise=0.5, t60=rng.uniform(0.02, 0.05), where=0.2))
            x += line.x
        cases.append(Case('muted s%d' % s, finish(rng, x), string=s))
    return cases


# TRLC-LINKS: REQ-SND-865
def handling(rng, _strings, _frets):
    """Ten string squeaks and touches."""
    x = np.zeros(2 * FS)
    for i in range(10):
        a = int((0.1 + 0.18 * i) * FS)
        y = scrape(rng, rng.uniform(0.01, 0.06), rng.uniform(5, 40))
        x[a:a + len(y)] += y
    return [Case('handling', finish(rng, x))]


@dataclass(frozen=True)
class Manner:
    """A way to play a line: seconds from note to note, peak levels, and seconds until the hand stops a note."""
    gaps: tuple
    levels: tuple = (0.1, 0.4)
    held: tuple = ()


# TRLC-LINKS: REQ-SND-861, REQ-SND-869
def staccatos(rng, strings, _frets):
    """Short notes that the hand stops after 50 to 90 ms, with a rest before the next one."""
    return three_each('staccato', strings, partial(line_of, rng, Manner((0.13, 0.25), held=(0.05, 0.09))))


# TRLC-LINKS: REQ-SND-861, REQ-SND-869
def fast(rng, strings, _frets):
    """Sixteenths at 160 to 210 beats a minute on one string, a third of them on the same fret again."""
    return three_each('fast', strings, partial(line_of, rng, Manner((0.07, 0.095))))


# TRLC-LINKS: REQ-SND-861, REQ-SND-862
def soft(rng, strings, _frets):
    """Fingertips: 18 to 30 dB under a hard pick from the first note to the last."""
    return three_each('soft', strings, partial(line_of, rng, Manner((0.15, 0.45), levels=(0.014, 0.055))))


# TRLC-LINKS: REQ-SND-861
def three_each(name, strings, play):
    """Three lines on each string; `play` gives the signal and the notes for an open note."""
    return [Case('%s s%d %d' % (name, s, part), *play(o), string=s)
            for (s, o), part in product(enumerate(strings), range(3))]


# TRLC-LINKS: REQ-SND-878
def taps(rng, strings, _frets):
    """Both hands on the neck: after one pick only hammer-ons 3 to 12 frets up and pull-offs back."""
    cases = []
    for s, o in enumerate(strings):
        line, low = Line(rng, 4.0), o + int(rng.integers(3, 8))
        line.pluck(0.25, low, Touch(o, 0.3))
        line.truth.append(Note(0.25, low, 'pluck', 0.3))
        for i, t in enumerate(np.arange(0.4, 3.7, 0.13)):
            n = low if i % 2 else low + int(rng.integers(3, 13))
            line.legato(t, n, Touch(o, rng.uniform(0.12, 0.25), where=0.4))
            line.truth.append(Note(float(t), n, 'pull-off' if i % 2 else 'tap'))
        cases.append(Case('tap s%d' % s, finish(rng, line.x), line.truth, s))
    return cases


# TRLC-LINKS: REQ-SND-861
def line_of(rng, manner, open_note):
    """Picked notes up to four frets apart on one string."""
    line, t, n = Line(rng, 4.0), 0.25, open_note + int(rng.integers(3, 10))
    while t < 3.7:
        level = rng.uniform(*manner.levels)
        line.pluck(t, n, loose(rng, Touch(open_note, level)))
        line.truth.append(Note(t, n, 'pluck', level))
        if manner.held:
            line.damp(t + rng.uniform(*manner.held))
        if rng.random() < 0.67:
            n = int(np.clip(n + rng.integers(-4, 5), open_note, open_note + 14))
        t += rng.uniform(*manner.gaps)
    return finish(rng, line.x), line.truth


SETS = {'neck': neck, 'repeat': repeats, 'legato': legatos, 'phrase': phrases, 'slide': slides, 'bend': bends,
        'overlap': overlaps, 'muted': muted, 'handling': handling, 'solo': solos,
        'staccato': staccatos, 'fast': fast, 'soft': soft, 'tap': taps}


# TRLC-LINKS: REQ-SND-860, REQ-SND-868
@cache
def make(name, seed, strings):
    """The cases of one set, the same for the same seed."""
    rng = np.random.default_rng([seed, list(SETS).index(name)])
    return SETS[name](rng, strings, 23 if len(strings) == 6 else 21)
