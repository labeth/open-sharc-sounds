#!/usr/bin/env python3
# ENGMODEL-OWNER-UNIT: FU-SND-GUITAR-MIDI
# SPDX-License-Identifier: GPL-3.0-or-later
"""Measures guitar-to-midi.c on real recordings; see recordings.py, electric.py and ADR-SND-MIDI-PROOF-SET.

  proof.py acoustic DIR [index=value ...]       the proof: players 04 and 05 of GuitarSet, totals only
  proof.py electric DIR [index=value ...]       the proof: players 2 and 3 of Guitar-TECHS, by kind of playing
  proof.py SET DIR --development [--log]        the recordings that may be looked at

It fails when a limit is broken, for any kind of playing or any string of it by itself, or a recording
is missing. Only notes
that sound alone count. The latency has a limit for the notes after a gap (the level fell by 8 dB in the
60 ms before them) and the same one for joined notes; what is a gap is measured in the recording.
Until 2026-12-23 one limit held for all of them: "together" is that figure.

A note is judged by the first note on from 5 ms before its onset to 100 ms after it, or to the next
onset: right, wrong, or missed when there is none. The right note on that follows a wrong one within
the note belongs to the same fault. Every further note on is extra, when it comes within such a note
or in the 100 ms before it; the others are printed as "elsewhere": in silence, or where several
strings sound. Until 2026-12-23 the right note after its wrong start also counted as extra. The rule
was changed after the first measurement, because one fault counted twice. "extra, old" is the old count.
"""
import argparse
import sys
import tempfile
from collections import Counter
from collections.abc import Callable
from concurrent.futures import ThreadPoolExecutor
from dataclasses import dataclass, field, replace
from pathlib import Path

import electric
import numpy as np
import recordings
from scoring import LATEST, Converter

WINDOW = 0.1
NAMES = ('low E', 'A', 'D', 'G', 'B', 'high E')
LATENCY = {'%s, %s' % (kind, name): ((s,), gap) for kind, gap in (('gap', True), ('joined', False))
           for s, name in enumerate(NAMES)}
WRONG, MISSED, EXTRA = 2, 5, 3  # % of the played notes: REQ-SND-862, REQ-SND-869, REQ-SND-889
VELOCITY = 0.9                  # correlation with the level of the pick: REQ-SND-864
LIMITS = {'wrong %': WRONG, 'missed %': MISSED, 'extra %': EXTRA} | {
    name: list(LATEST.values())[strings[0]] for name, (strings, _) in LATENCY.items()}
ANY = range(-1, 6)            # strings; -1 where the labels name none


@dataclass
class Tally:
    """Counts over any number of recordings, of the notes that sound alone and that `wanted` lets through."""
    wanted: Callable = lambda note: not note.slid
    n: Counter = field(default_factory=Counter)
    latency: list = field(default_factory=list)      # note, ms
    levels: list = field(default_factory=list)       # played, velocity
    repaired: list = field(default_factory=list)     # ms until the right note
    log: list = field(default_factory=list)

    # TRLC-LINKS: REQ-SND-862
    def counts(self, note):
        return note.alone and self.wanted(note)

    # TRLC-LINKS: REQ-SND-862, REQ-SND-869, REQ-SND-889
    def add(self, recording, events):
        ons = [e for e in events if e.kind == 'on']
        ends = [n.onset + 0.003 for n in recording.notes[1:]] + [np.inf]
        for note, end in zip(recording.notes, ends, strict=True):
            found = [e for e in ons if note.onset - 0.005 <= e.t <= min(note.onset + WINDOW, end)]
            mine = self.judge(note, found, ons) if self.counts(note) else self.skip(note, found, ons)
            ons = [e for e in ons if e not in mine]
        for e in ons:
            self.stray(recording, e)

    # TRLC-LINKS: REQ-SND-862
    def skip(self, note, found, ons):
        """A note that does not count takes its note on away, one from another fret all of them."""
        return [e for e in ons if note.onset <= e.t < note.end] if note.alone else found[:1]

    # TRLC-LINKS: REQ-SND-861, REQ-SND-862, REQ-SND-864, REQ-SND-869
    def judge(self, note, found, ons):
        """Returns the notes on that belong to the note."""
        self.n['notes'] += 1
        if not found:
            self.fault('missed', note)
            return []
        if abs(found[0].value - note.pitch) < 0.7:
            self.levels.append((note.level, found[0].velocity))
            if note.attack:
                self.latency.append((note, 1000 * (found[0].t - note.onset)))
            return found[:1]
        self.fault('wrong', note, found[0])
        later = [e for e in ons if found[0].t < e.t < note.end and abs(e.value - note.pitch) < 0.7][:1]
        self.repaired += [1000 * (e.t - found[0].t) for e in later]
        return found[:1] + later

    # TRLC-LINKS: REQ-SND-889
    def stray(self, recording, event):
        near = [n for n in recording.notes if n.onset - 0.1 <= event.t <= n.end]
        if any(self.counts(n) for n in near):
            self.fault('extra', near[-1], event)
        else:
            self.n['elsewhere'] += 1

    # TRLC-LINKS: REQ-SND-862
    def fault(self, kind, note, event=None):
        self.n[kind] += 1
        self.log.append((kind, note, event))

    # TRLC-LINKS: REQ-SND-861, REQ-SND-862, REQ-SND-869, REQ-SND-889
    def figures(self):
        part = 100 / self.n['notes']
        found = {k + ' %': part * self.n[k] for k in ('wrong', 'missed', 'extra')} | self.latencies()
        found['extra, old %'] = part * (self.n['extra'] + len(self.repaired))
        found['elsewhere %'] = part * self.n['elsewhere']
        found['repaired %'] = part * len(self.repaired)
        found |= {'wrong for ms, %d %%' % p: percentile(self.repaired, p) for p in (50, 95, 100)}
        found['velocity r'] = self.velocity()
        return found | {'notes': self.n['notes'], 'right, with an attack': len(self.latency)}

    # TRLC-LINKS: REQ-SND-861
    def late(self, strings=ANY, gaps=(True, False)):
        """The latencies in ms of the right notes on some strings, after a gap or joined."""
        return [ms for n, ms in self.latency if n.string in strings and n.gap in gaps]

    # TRLC-LINKS: REQ-SND-861
    def latencies(self):
        """Under the limits, over both kinds of notes, and of each kind on all strings."""
        found = {name: percentile(self.late(strings, (gap,)), 95) for name, (strings, gap) in LATENCY.items()}
        found['together, B, high E'] = percentile(self.late((4, 5)), 95)
        found['together, low E'] = percentile(self.late((0,)), 95)
        for name, gap in (('gap', True), ('joined', False)):
            late = self.late(gaps=(gap,))
            found |= {name + ', median': percentile(late, 50), name + ', p95': percentile(late, 95), name + ', notes': len(late)}
        return found

    # TRLC-LINKS: REQ-SND-864
    def velocity(self):
        if len(self.levels) < 3:
            return float('nan')
        level, velocity = np.array(self.levels).T
        return float(np.corrcoef(np.log(level + 1e-6), velocity)[0, 1])


# TRLC-LINKS: REQ-SND-861
def percentile(values, percent):
    return float(np.percentile(values, percent)) if values else float('nan')


# TRLC-LINKS: REQ-SND-862
def broken(found):
    """The names of the figures that miss their limit. A kind of note that is not there breaks none."""
    over = [k for k, most in LIMITS.items() if found[k] > most]
    return over if found['velocity r'] >= VELOCITY else [*over, 'velocity r']


# TRLC-LINKS: REQ-SND-862
def tally(results, wanted=Tally.wanted):
    t = Tally(wanted)
    for recording, events in results:
        t.add(recording, events)
    return t


# TRLC-LINKS: REQ-SND-862
def report(columns, rows=None):
    """A line per figure; the columns are its value in different tallies."""
    print('%-22s %8s' % ('', 'limit') + ''.join('%13s' % c for c in columns))
    for k in rows or next(iter(columns.values())):
        print('%-22s %8s' % (k, LIMITS.get(k, '')) + ''.join('%13.2f' % c[k] for c in columns.values()))
    print()


# TRLC-LINKS: REQ-SND-861, REQ-SND-862, REQ-SND-869, REQ-SND-889
def by_string(results):
    """The figures of each string that has notes; -1 is a string that the labels do not name."""
    strings = {'string %s' % ('?' if s < 0 else 6 - s): tally(results, lambda n, s=s: not n.slid and n.string == s)
               for s in ANY}
    return {k: t.figures() for k, t in strings.items() if t.n['notes']}


# TRLC-LINKS: REQ-SND-861, REQ-SND-862, REQ-SND-869, REQ-SND-889
def report_strings(strings):
    report(strings, ('notes', 'wrong %', 'missed %', 'extra %', 'gap, median', 'gap, p95', 'gap, notes', 'joined, median', 'joined, p95',
            'joined, notes', 'velocity r'))


# TRLC-LINKS: REQ-SND-869
def by_level(results):
    """The share of missed notes from the quietest to the loudest quarter."""
    edges = np.quantile([n.level for r, _ in results for n in r.notes if n.alone], (0, 0.25, 0.5, 0.75))
    of = [tally(results, lambda n, q=q: not n.slid and np.searchsorted(edges, n.level, 'right') == q) for q in (1, 2, 3, 4)]
    print('missed, quietest quarter to loudest: ' + ', '.join('%.1f %%' % (100 * t.n['missed'] / max(1, t.n['notes'])) for t in of))


# TRLC-LINKS: REQ-SND-862
def label_rules(results):
    """What the rules for the labels did, and the figures under fewer of them."""
    done = [r.labels for r, _ in results]
    given, dropped, joined = (sum(getattr(d, k) for d in done) for k in ('given', 'dropped', 'joined'))
    print('labels: %d, dropped %d, joined %d; offsets %s ms' % (
        given, dropped, joined, ' '.join('%.0f' % (1000 * d.offset) for d in done)))
    rulers = {name: tally([(replace(r, notes=r.others[name]), e) for r, e in results]).figures()
              for name in results[0][0].others}
    if rulers:
        report(rulers | {'final rules': tally(results).figures()}, ('notes', 'wrong %', 'missed %', 'extra %'))


# TRLC-LINKS: REQ-SND-862
def columns(results):
    """The figures of a kind of playing; `slides in`: with the notes that begin on another fret."""
    found = {'all': tally(results).figures()}
    if any(n.slid for r, _ in results for n in r.notes):
        found['slides in'] = tally(results, lambda _: True).figures()
    return found


# TRLC-LINKS: REQ-SND-862
def arguments():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument('set', choices=SETS)
    ap.add_argument('directory', type=Path)
    ap.add_argument('--development', action='store_true')
    ap.add_argument('--log', action='store_true')
    ap.add_argument('params', nargs='*')
    a = ap.parse_args()
    if a.log and not a.development:
        ap.error('--log: nobody looks at single notes of the proof')
    return a


SETS = {'acoustic': recordings, 'electric': electric}


# TRLC-LINKS: REQ-SND-862
def main():
    a = arguments()
    source = SETS[a.set]
    kinds = source.files(a.directory, not a.development)
    missing = [p.name for paths in kinds.values() for p in paths if not p.exists()]
    if missing:
        sys.exit('missing: ' + ', '.join(missing))
    over = []
    with tempfile.TemporaryDirectory() as tmp, ThreadPoolExecutor(3) as pool:
        converter = Converter(tmp, {int(k): float(v) for k, v in (p.split('=') for p in a.params)})
        for kind, paths in kinds.items():
            heard = list(pool.map(source.load, paths))
            results = list(zip(heard, pool.map(lambda r: converter.events(r.x), heard), strict=True))
            print('==', kind)
            found = columns(results)
            report(found)
            strings = by_string(results)
            report_strings(strings)
            by_level(results)
            label_rules(results)
            if a.log:
                print(*tally(results).log, sep='\n')
            over += ['%s: %s' % (kind, k) for k in broken(found['all'])]
            over += ['%s, %s: %s' % (kind, name, k) for name, f in strings.items() for k in broken(f) if k != 'velocity r']
    if over:
        sys.exit('over the limit: ' + '; '.join(over))


if __name__ == '__main__':
    main()
