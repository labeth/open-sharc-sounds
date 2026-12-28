#!/usr/bin/env python3
# ENGMODEL-OWNER-UNIT: FU-SND-GUITAR-MIDI
# SPDX-License-Identifier: GPL-3.0-or-later
"""Prints how well guitar-to-midi.c does on synthetic strings; proof.py takes real recordings.

  report.py [--seed N] [--bass] [--log] [index=value ...]

index=value sets a parameter of the module; --log lists every fault. Needs numpy and scipy.
"""
import argparse
import tempfile
from itertools import chain

import cases
import numpy as np
from pluck import BASS, GUITAR
from scoring import Converter, Score, bend_error


# TRLC-LINKS: REQ-SND-862
def scored(played):
    s = Score()
    for c, ev in played:
        s.add(c.name, ev, c.truth)
    return s


# TRLC-LINKS: REQ-SND-861, REQ-SND-862, REQ-SND-863, REQ-SND-868
def synthetic(converter, a):
    strings = BASS if a.bass else GUITAR
    sets = {n: [(c, converter.events(c.x)) for c in cases.make(n, a.seed, strings)]
            for n in cases.SETS}
    for name, played in sets.items():
        print(scored(played).line(name))
    total = scored(chain.from_iterable(sets.values()))
    print(total.line('all'))
    cents = [bend_error(ev, c) for c, ev in sets['bend']]
    if a.bass:
        neck = scored(sets['neck'])
        print('missed or wrong over the neck: %.1f %%, limit 5 %% (REQ-SND-868)' % (100 * (neck.missed + neck.wrong) / neck.n))
    print('pitch while bending: median %.1f cents, 95 %% within %.0f cents' % (
        np.nanmedian(cents), np.nanpercentile(cents, 95)))
    for name in ('neck', 'solo', 'staccato', 'fast', 'soft', 'tap'):
        for i, o in enumerate(strings):
            print(scored(p for p in sets[name] if p[0].string == i).line('%s, open %d' % (name, o)))
    return total.log


# TRLC-LINKS: REQ-SND-862
def main():
    ap = argparse.ArgumentParser(description=__doc__,
                                 formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument('--seed', type=int, default=1)
    ap.add_argument('--bass', action='store_true')
    ap.add_argument('--log', action='store_true')
    ap.add_argument('params', nargs='*')
    a = ap.parse_args()
    params = {1: 1.0} if a.bass else {}
    params.update((int(k), float(v)) for k, v in (p.split('=') for p in a.params))
    with tempfile.TemporaryDirectory() as tmp:
        print(Score.HEAD)
        log = synthetic(Converter(tmp, params), a)
    if a.log:
        print('\n'.join(log))


if __name__ == '__main__':
    main()
