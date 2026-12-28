#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
"""Fits the loudness of a sound, so that turning up its gain changes the sound and not the level.

  python3 library/test/level_fit.py TARGET FILE.dsp ...

rewrites one of two lines of each file so that the guitar chord comes out at TARGET dBFS RMS:

  comp = gl.levelled(VAR, C0, C1, C2)...    over the whole range of the control VAR
  trim = C0;                                at the default setting

It makes the level even over the range of a gain. How loud an amplifier or a cabinet is among all other sounds is
measured by chain.py: a shift of C0 by what it says is missing there is the last step."""
import json
import re
import sys
import tempfile
from pathlib import Path

import sounds

POINTS = [0, .2, .4, .6, .8, 1]
NUM = r"-?[\d.]+"
CURVE = re.compile(rf"gl\.levelled\((\w+), ({NUM}), ({NUM}), ({NUM})\)")
TRIM = re.compile(rf"^trim = ({NUM});", re.M)
ROUNDS, CLOSE = 4, 0.3


# TRLC-LINKS: REQ-SND-806
def place(text, var):
    """Index of the control VAR: the number in its order prefix or in its gl.*Knob call."""
    return int(re.search(rf"^{var} = \D*(\d+)", text, re.M)[1]) - 1


# TRLC-LINKS: REQ-SND-806
def levels(path, index=None):
    """dBFS RMS of the chord at the default, or at each point of the control's range."""
    with tempfile.TemporaryDirectory() as work:
        s = sounds.load(path, work)
        rows = []
        for p in POINTS if index is not None else [0]:
            v = [c.init for c in s.controls]
            if index is not None:
                c = s.controls[index]
                v[index] = c.lo + (c.hi - c.lo) * p
            rows.append((f"p{p}", v))
        return [r["guitar"]["rms"] for r in json.loads(s.run(rows, "check", "fx"))]


# TRLC-LINKS: REQ-SND-806
def quadratic(y):
    """Least squares of c0 + c1 x + c2 x^2 over POINTS."""
    a = [[sum(x ** (i + j) for x in POINTS) for j in range(3)] +
         [sum(v * x ** i for x, v in zip(POINTS, y, strict=True))] for i in range(3)]
    for i in range(3):
        a[i] = [v / a[i][i] for v in a[i]]
        for r in {0, 1, 2} - {i}:
            a[r] = [p - a[r][i] * q for p, q in zip(a[r], a[i], strict=True)]
    return [r[3] for r in a]


# TRLC-LINKS: REQ-SND-806
def fit_trim(path, target):
    text = path.read_text()
    old = float(TRIM.search(text)[1])
    got = levels(path)[0]
    path.write_text(TRIM.sub(f"trim = {old + target - got:.1f};", text))
    return levels(path)


# TRLC-LINKS: REQ-SND-806
def fit_curve(path, target):
    for _ in range(ROUNDS):
        text = path.read_text()
        m = CURVE.search(text)
        got = levels(path, place(text, m[1]))
        step = quadratic([target - v for v in got])
        if max(abs(sum(c * x ** i for i, c in enumerate(step))) for x in POINTS) < CLOSE:
            break
        new = ", ".join(f"{float(m[i + 2]) + c:.1f}" for i, c in enumerate(step))
        path.write_text(text.replace(m[0], f"gl.levelled({m[1]}, {new})"))
    return got


# TRLC-LINKS: REQ-SND-806
def main(argv):
    target = float(argv[0])
    for path in map(Path, argv[1:]):
        fit = fit_trim if TRIM.search(path.read_text()) else fit_curve
        got = fit(path, target)
        print(f"{path.stem:16} " + " ".join(f"{v:6.1f}" for v in got) +
              f"   off by up to {max(abs(v - target) for v in got):.1f} dB", flush=True)


if __name__ == "__main__":
    main(sys.argv[1:])
