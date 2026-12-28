#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
"""Checks library/lib/guitar.lib against analytic references: the tone network against a nodal
analysis of its circuit, filters against their design points, the antialiased waveshapers against
numerical integration of their curves. Needs Faust and gcc, as check.py."""
import cmath
import itertools
import math
import sys
import tempfile
from dataclasses import dataclass
from pathlib import Path

import sounds

MAIN = r"""
#include <stdio.h>
#include <math.h>
#include <stdlib.h>
#define FAUSTFLOAT float
typedef struct { void *uiInterface; void (*openVerticalBox)(void*,const char*);
 void (*closeBox)(void*); void (*declare)(void*,float*,const char*,const char*);
 void (*addHorizontalSlider)(void*,const char*,float*,float,float,float,float);
 void (*addNumEntry)(void*,const char*,float*,float,float,float,float); } UIGlue;
typedef struct { void *metaInterface; void (*declare)(void*,const char*,const char*); } MetaGlue;
static inline int max(int a,int b){return a<b?b:a;} static inline int min(int a,int b){return a<b?a:b;}
#include "snd.c"
int main(void){ snd *d=calloc(1,sizeof *d); initsnd(d,48000); int no=getNumOutputssnd(d);
 static float x[N]; float *o[64]; for(int i=0;i<no;i++)o[i]=calloc(N,4);
 INPUT float *in[1]={x}; computesnd(d,N,in,o);
 for(int c=0;c<no;c++){for(int i=0;i<N;i++)printf("%.9g ",o[c][i]);printf("\n");} }
"""
IMPULSE = "x[0]=1;"
SCATTER = ("srand(3);for(int i=0;i<N;i++){float m[4]={0.01f,1,10,100};"
           "x[i]=m[i%4]*(rand()/(float)RAND_MAX*2-1);}")
CURVES = {"gl.softX": lambda v: v / math.sqrt(1 + v * v),
          "gl.asymX(0.8,3)": lambda v: v / math.sqrt(1 + (v / (.8 if v > 0 else 3)) ** 2),
          "gl.hardX": lambda v: max(-1, min(1, v)), "gl.absX": abs,
          "gl.halfX": lambda v: max(0, v),
          "gl.triodeX(1, 0.2)": lambda v: -v / math.sqrt(1 + (v / (.94 if v > 0 else 2.72)) ** 2),
          "gl.crossX(0.95, 0.15)": lambda v: v * (1 - .95 / math.sqrt(1 + (v / .15) ** 2) ** 3),
          "gl.triodeX(1, 1)": lambda v: -v / math.sqrt(1 + (v / (1.9 if v > 0 else .8)) ** 2)}
RATES = (2, 4, 8)  # the lanes that a sound may ask for
LIBRARIES = 'gl = library("guitar.lib");\n' + "".join(
    f'gl{n} = library("guitar.lib")[OS = {n};];\n' for n in RATES)
LANES = (1, 0.37, -0.6, 0.05, 1.4, 0.9, -0.2, 0.5)  # the samples of a test group against the first one
# A filter and its gain (frequency, dB) at the design frequency and far from it.
FILTERS = {
    # Half a sample is the mean of two: cos(w / 2).
    "gl.fdel(64, 10.5)": [(8000, -1.25), (16000, -6.02)],
           "gl.belldb(1000,1,12)": [(1000, 12), (30, 0)],
           "gl.belldb(1000,1,-12)": [(1000, -12), (18000, 0)],
           "gl.bell(1000,1,4)": [(1000, 12.04), (30, 0)],
           "gl.bell(1000,1,0.25)": [(1000, -12.04), (18000, 0)],
           "gl.loshelf(300,0.7,2)": [(30, 6.02), (300, 3.01), (10000, 0)],
           "gl.hishelf(3000,0.7,2)": [(30, 0), (3000, 3.01), (20000, 6.02)],
           "gl.lpq(1000,0.7071)": [(1000, -3.01), (100, 0)],
           "gl.hpq(1000,0.7071)": [(1000, -3.01), (100, -40)],
           "gl.lo1(1000,2,1)": [(20, 6.02), (15000, 0)],
           "_+gl.mode(1000,3,1)": [(1000, 6.02), (50, 0)],
           }
# What works on the lanes has the same response at every rate, close to its analogue model.
LANE_FILTERS = {"_": [(100, 0), (1000, 0), (10000, 0), (19000, 0)],
                "gl.lpX(3000)": [(100, 0), (3000, -3.01), (12000, -12.3)],
                "gl.hpX(300)": [(30, -20.04), (300, -3.01), (8000, 0)],
                "gl.loX(500, 2, 1)": [(20, 6.02), (10000, 0)],
                "gl.lpqX(4000, 2)": [(100, 0), (4000, 6.02), (6000, -3.27)],
                "gl.bellX(1000, 1, 4)": [(1000, 12.04), (50, 0)],
                "gl.loshelfX(300, 0.7, 2)": [(20, 6.02), (300, 3.01), (9000, 0)],
                "gl.hishelfX(3000, 0.7, 2)": [(50, 0), (3000, 3.01), (18000, 6.02)]}


@dataclass
class Network:
    """Component values of a treble/middle/bass tone network, kohm and nF."""
    treble: float
    bass: float
    middle: float
    slope: float
    c1: float
    c2: float
    c3: float

    # TRLC-LINKS: REQ-SND-809
    def branches(self, position, f):
        """(node, node, admittance): x input, T top of treble, W wiper (the output), L lower end
        of treble, S slope, P top of the middle control, Q its wiper."""
        t, m, b = position
        s, e = 2j * math.pi * f * 1e-6, 1e-9
        taper = math.exp((b - 1) * 3.4)
        return [("x", "T", s * self.c1), ("T", "W", 1 / (self.treble * (1 - t) + e)),
                ("W", "L", 1 / (self.treble * t + e)), ("x", "S", 1 / self.slope),
                ("S", "L", s * self.c2), ("L", "P", 1 / (self.bass * taper + e)),
                ("P", "Q", 1 / (self.middle * (1 - m) + e)),
                ("Q", "ground", 1 / (self.middle * m + e)), ("S", "Q", s * self.c3)]


STACKS = {"stackClean": Network(250, 250, 10, 100, .25, 100, 47),
          "stackLead": Network(250, 250, 25, 100, .25, 100, 47),
          "stackEarly": Network(250, 1000, 25, 56, .25, 20, 20),
          "stackCrunch": Network(220, 1000, 25, 33, .47, 22, 22),
          "stackChime": Network(1000, 1000, 10, 100, .056, 22, 22),
          "stackModern": Network(250, 1000, 25, 47, .5, 22, 22),
          "stackLoud": Network(250, 500, 25, 100, .25, 47, 22)}
POSITIONS = [(.5, .5, .5), (1, 0, 0), (0, 1, 1), (.8, .2, .9), (.1, .9, .3)]


# TRLC-LINKS: REQ-SND-809
def on_lanes(process, lanes):
    """The expression with functions for so many lanes instead of two."""
    return process.replace("gl.", f"gl{lanes}.")


# TRLC-LINKS: REQ-SND-809
def outputs(process, n, signal):
    """n samples of each output of a Faust expression; signal is C code that fills x[N]."""
    with tempfile.TemporaryDirectory() as work:
        t = Path(work)
        (t / "x.dsp").write_text(f"{LIBRARIES}process = {process};\n")
        sounds.must("faust", [sounds.FAUST, "-lang", "c", "-single", "-cn", "snd", "-I",
                              sounds.LIB / "lib", "-O", t, "-o", "snd.c", t / "x.dsp"])
        (t / "m.c").write_text(MAIN.replace("INPUT", signal))
        sounds.must("gcc", ["gcc", "-O1", "-w", f"-DN={n}", t / "m.c", "-o", t / "m", "-lm"])
        out = sounds.must("run", [t / "m"])
    return [[float(v) for v in ln.split()] for ln in out.splitlines()]


# TRLC-LINKS: REQ-SND-809
def gain(x, f):
    """Gain in dB at f of the impulse response x."""
    w, z, s = cmath.exp(-2j * math.pi * f / 48000), 1, 0
    for v in x:
        s += v * z
        z *= w
    return 20 * math.log10(abs(s) + 1e-12)


# TRLC-LINKS: REQ-SND-809
def solve(a, b):
    """Gauss-Jordan elimination with row pivoting."""
    n = len(b)
    a = [[*r, v] for r, v in zip(a, b, strict=True)]
    for i in range(n):
        p = max(range(i, n), key=lambda r: abs(a[r][i]))
        a[i], a[p] = a[p], a[i]
        for r in set(range(n)) - {i}:
            f = a[r][i] / a[i][i]
            a[r] = [x - f * y for x, y in zip(a[r], a[i], strict=True)]
    return [a[i][n] / a[i][i] for i in range(n)]


# TRLC-LINKS: REQ-SND-809
def nodal(branches):
    """dB at node W for 1 V at x: Kirchhoff's current law at each inner node."""
    nodes = "WTLSPQ"
    a = [[0] * len(nodes) for _ in nodes]
    b = [0] * len(nodes)
    for p, q, g in [*branches, *((q, p, g) for p, q, g in branches)]:
        i, k = nodes.find(p), nodes.find(q)
        if i < 0:
            continue
        a[i][i] += g
        if k >= 0:
            a[i][k] -= g
        b[i] += g * (q == "x")
    return 20 * math.log10(abs(solve(a, b)[0]) + 1e-12)


# TRLC-LINKS: REQ-SND-809
def mean(f, a, b):
    """Mean of f over a..b by Simpson's rule in a variable that is dense near zero."""
    steps = 400
    lo, hi = math.asinh(a * 50), math.asinh(b * 50)
    total = weight = 0
    for q in range(steps + 1):
        u = lo + (hi - lo) * q / steps
        k = (1 if q in (0, steps) else 4 if q % 2 else 2) * math.cosh(u)
        total += k * f(math.sinh(u) / 50)
        weight += k
    return total / weight


# TRLC-LINKS: REQ-SND-809
def stacks():
    """(what, measured, expected, tolerance) of the tone networks over their controls."""
    for name, net in STACKS.items():
        # The chime network has no middle control: its middle resistor is fixed.
        places = [(t, 1, b) for t, _, b in POSITIONS] if name == "stackChime" else POSITIONS
        knobs = [(t, b) if name == "stackChime" else (t, m, b) for t, m, b in places]
        rows = outputs("_<:" + ",".join(f"(gl.upX:gl.{name}{k}:gl.dnX)" for k in knobs), 16384, IMPULSE)
        for x, p in zip(rows, places, strict=True):
            points = [(f, nodal(net.branches(p, f))) for f in (30, 100, 400, 1000, 3000, 8000)]
            yield from ((f"{name}{p} {f} Hz", gain(x, f), want, .4)
                        for f, want in points if want > -50)


# TRLC-LINKS: REQ-SND-809
def halves():
    """The half bands: what an oversampled signal has beside the sound itself, as far down as guitar.lib says."""
    for n in RATES:
        lanes = outputs(f"gl{n}.upX", 16384, IMPULSE)
        x = [v for step in zip(*lanes, strict=True) for v in step]
        # Around 48 kHz what folds below 16 kHz is 64 dB down; around its multiples 66 dB what folds below 22.
        for k, top in itertools.product(range(1, n // 2 + 1), (1000, 11000, 21900)):
            f = min(top, 15900) if k % 2 else top
            image = gain(x, (48000 * k - f) / n) - gain(x, f / n)
            yield f"image of {f} Hz at {48 * k} kHz, {n} times", max(image, -64), -64, 1


# TRLC-LINKS: REQ-SND-809
def filters():
    rows = outputs("_<:" + ",".join(f"({e})" for e in FILTERS), 16384, IMPULSE)
    for x, (name, points) in zip(rows, FILTERS.items(), strict=True):
        for f, want in points:
            yield f"{name} at {f} Hz", gain(x, f), want, .35 if f < 12000 else 1.2


# TRLC-LINKS: REQ-SND-809
def filtered(lanes):
    """The filters on so many lanes between the way up and the way down."""
    chains = ",".join(f"(gl.upX:{e}:gl.dnX)".replace(":_:", ":") for e in LANE_FILTERS)
    rows = outputs(on_lanes(f"_<:{chains}", lanes), 16384, IMPULSE)
    for x, (name, points) in zip(rows, LANE_FILTERS.items(), strict=True):
        yield from ((f"{name} on {lanes} lanes at {f} Hz", gain(x, f), want, .35 if f < 9500 else .8)
                    for f, want in points)


# TRLC-LINKS: REQ-SND-809
def lane_filters():
    return (row for lanes in RATES for row in filtered(lanes))


# TRLC-LINKS: REQ-SND-809
def shaped(lanes, name):
    """The output of a waveshaper is the mean of its curve between consecutive samples of its lanes."""
    group, f = LANES[:lanes], CURVES[name]
    split = ",".join(f"*({k})" for k in group)
    x, *y = outputs(on_lanes(f"_<:_,((_<:{split}):{name})", lanes), 800 // lanes, SCATTER)
    fed = [k * a for a in x for k in group]
    got = [v for step in zip(*y, strict=True) for v in step]
    for a, b, v in zip([0, *fed], fed, got, strict=False):
        yield f"{name} on {lanes} lanes, mean of {a:.4g}..{b:.4g}", v, mean(f, a, b), 2e-3 * max(1, abs(v))


# TRLC-LINKS: REQ-SND-809
def shapers():
    return (row for lanes in RATES for name in CURVES for row in shaped(lanes, name))


# TRLC-LINKS: REQ-SND-809
def neighbour():
    """A second cone 30 cm away, heard from 40 cm, arrives 10 cm later, weaker and duller; the power stays."""
    alone, pair = outputs("_<:gl.paths(0, 5000, 40),gl.paths(30, 5000, 40)", 400, IMPULSE)
    echo = pair[5:]
    first = next(i for i, v in enumerate(echo) if abs(v) > 1e-4) + 5
    yield "delay of the neighbouring cone", first, 0.1 / 343 * 48000, 1
    share = 0.6 * 40 / 50
    yield "level of the neighbouring cone", gain(echo, 100), 20 * math.log10(share * pair[0]), .1
    yield "the direct sound loses what the neighbour adds", (alone[0] / pair[0]) ** 2, 1 + share ** 2, .02


# TRLC-LINKS: REQ-SND-809
def inside():
    """A cabinet with several cones passes their distance on to the paths of the sound."""
    alone, pair = (outputs(f"gl.cabinet(0, 5, 40, 1, {apart}, 500, _)", 2000, "x[0]=1e-4;")[0] for apart in (0, 30))
    echo = [b * alone[0] / pair[0] - a for a, b in zip(alone, pair, strict=True)]
    want = 20 * math.log10(0.6 * 40 / 50 / math.hypot(1, 1000 / 2200))
    yield "neighbouring cone in a cabinet, 1 kHz", gain(echo, 1000) - gain(alone, 1000), want, .4


# TRLC-LINKS: REQ-SND-809
def blocking():
    """A coupling capacitor whose grid conducts stores charge: the wave after a burst sits lower."""
    burst = "for(int i=0;i<N;i++)x[i]=(i<4800?3:0.3)*sinf(i*0.13089969f);"
    runs = (outputs(f"_<:gl.coupleX(20, {b}):_,!", 6240, burst)[0] for b in (0, 1))
    free, blocked = (sum(x[4848:5328]) / 480 for x in runs)
    yield "offset after a burst without blocking", free, 0, .05
    yield "a blocked stage sits more than 0.3 lower", float(blocked < -0.3), 1, 0


# TRLC-LINKS: REQ-SND-809
def texture():
    """The break-up modes of a cone make its response uneven between their limits, and only there."""
    x = outputs("_:gl.cone(8, 1000, 5000, 5, 0.2, 7)", 8192, IMPULSE)[0]
    inside = [gain(x, 1000 * 5 ** (k / 60)) for k in range(61)]
    yield "a cone is uneven by 1 to 8 dB", float(1 < max(inside) - min(inside) < 8), 1, 0
    yield "a cone moves as a whole at 100 Hz", gain(x, 100), 0, .3


# TRLC-LINKS: REQ-SND-809
def resonance(f, centre, k):
    """s / (s * s + k * s + 1) of a filter at its centre frequency after the bilinear transform."""
    s = 1j * math.tan(math.pi * f / 48000) / math.tan(math.pi * centre / 48000)
    return s, 1 / (s * s + k * s + 1)


@dataclass
class Microphone:
    """Low corner, presence (Hz, damping, factor), high corner, factor of the bass up close."""
    low: float
    presence: tuple
    high: float
    warm: float
    gradient: float  # the share of the pressure gradient: 0 hears the pressure alone, 1 a figure of eight

    # TRLC-LINKS: REQ-SND-809
    def gain(self, f, d):
        """dB at f Hz and d cm: bass cut, warmth under 220 Hz, presence bell, treble cut and
        what a spherical wave does to the gradient against 4 cm."""
        centre, k, a = self.presence
        s, bell = resonance(f, centre, k)
        _, top = resonance(f, self.high, 1.3)
        low, shelf = 1j * f / self.low, 1j * f / 220
        return 20 * math.log10(abs(low / (1 + low) * (self.warm + shelf) / (1 + shelf)
                                   * (1 + k * (a - 1) * s * bell) * top)) + self.proximity(f, d)

    # TRLC-LINKS: REQ-SND-809
    def proximity(self, f, d):
        """dB against the place at 4 cm: near a small source the gradient of the pressure, p (1 + 1 / jkr) at
        the distance r, outgrows the pressure. The cone's radius keeps r from 0; the low corner limits it."""
        # TRLC-LINKS: REQ-SND-809
        def heard(place):
            r = math.hypot(place, 4)
            return 1 + self.low / (1j * f) + self.gradient * 34300 / (2j * math.pi * f * r)
        return 20 * math.log10(abs(heard(d) / heard(4)))


MICROPHONES = [Microphone(70, (5200, .75, 1.75), 13000, 1.68, .5),  # dynamic
               Microphone(28, (3600, 1.2, .82), 8500, 2.5, 1),     # ribbon
               Microphone(18, (9000, 1, 1.25), 19000, 1.6, .5),    # condenser
               Microphone(35, (420, .9, .5), 10000, 1.38, .35),      # large dynamic
               Microphone(45, (3000, 1.3, 1.12), 12500, 1.27, .2),  # broadcast dynamic
               Microphone(5, (1000, 1, 1), 20500, 1, 0)]         # measurement


# TRLC-LINKS: REQ-SND-809
def microphones():
    for d in (1, 4, 30, 100):
        rows = outputs("_<:" + ",".join(f"gl.mic({m},{d})" for m in range(6)), 16384, IMPULSE)
        for m, (x, mic) in enumerate(zip(rows, MICROPHONES, strict=True)):
            yield from ((f"microphone {m} at {d} cm, {f} Hz", gain(x, f), mic.gain(f, d), .5)
                        for f in (40, 100, 420, 1000, 3000, 5200, 9000, 13000))


# TRLC-LINKS: REQ-SND-809
def back():
    """The rear wave of an open box: a loss under 140 Hz and an echo 1.8 ms later, turned over."""
    for a, x in zip((0, 0.5, 1), outputs("_<:gl.openback(0),gl.openback(0.5),gl.openback(1)",
                                         8192, IMPULSE), strict=True):
        for f in (40, 140, 275, 550, 2000):
            s, turn = 1j * f / 140, cmath.exp(-2j * math.pi * f * 88 / 48000)
            want = (1 - 0.55 * a + s) / (1 + s) * (1 - 0.28 * a * turn / (1 + 1j * f / 900))
            yield f"open back {a} at {f} Hz", gain(x, f), 20 * math.log10(abs(want)), .4


# TRLC-LINKS: REQ-SND-809
def supply():
    """A supply gives in to a burst within 12 ms, and is back by 1 - 1/e after its time constant."""
    loud = "for(int i=0;i<N;i++)x[i]=((i<19200||i>=28800)?3:0)*(i%48<24?1:-1);"
    y = outputs("_<:gl.pushpullX(1,0.2,1):_,!", 30000, loud)[0]
    fresh, soon, tired, again = (max(y[a:a + 96]) for a in (0, 576, 19000, 28800))
    yield "a loud note squeezes the supply by 10 to 50 %", 1 - tired / fresh, .3, .2
    yield "how far it has given in after 12 ms", (fresh - soon) / (fresh - tired), .63, .12
    yield "recovery after one time constant", (again - tired) / (fresh - tired), .63, .12


# TRLC-LINKS: REQ-SND-809
def transformer():
    """The core cuts the bass at its corner, and much earlier once it saturates."""
    tone = "for(int i=0;i<N;i++)x[i]=%s*sinf(i*0.00523598776f);"  # 40 Hz
    levels = [20 * math.log10(max(x[-1200:]) / size) for size in (0.01, 2)
              for x in outputs("_<:gl.trafo(40,0),gl.trafo(40,0.5)", 24000, tone % size)]
    for what, got in zip(("plain, soft", "saturating, soft", "plain, loud"), levels, strict=False):
        yield f"transformer at its corner, {what}", got, -3.01, .2
    yield "a saturated core loses 1 dB more", float(levels[3] < -4), 1, 0


# TRLC-LINKS: REQ-SND-809
def main():
    parts = (stacks, halves, filters, lane_filters, shapers, neighbour, inside, blocking, texture, microphones,
             back, supply, transformer)
    checks = [c for part in parts for c in part()]
    bad = [c for c in checks if not abs(c[1] - c[2]) <= c[3]]
    for what, got, want, _ in bad:
        print(f"FAIL {what}: {got:.4f}, expected {want:.4f}")
    print(f"guitar.lib: {len(checks)} checks, {len(bad)} failing")
    return int(bool(bad))


if __name__ == "__main__":
    sys.exit(main())
