# SPDX-License-Identifier: GPL-3.0-or-later
# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
"""Times that are meant as a whole number of samples are that number, and halves are the next one, also where the
arithmetic comes out a hair beside it: the unit divides fast and not exactly (fx_line.lib, `whole` and `sized`)."""
import math
import re
import sys
import tempfile
from fractions import Fraction
from itertools import pairwise, product
from pathlib import Path

import fx_rig
from fx_checks import apart_by
from fx_signal import FS, plucked, tone

LONGEST = 2000  # ms, MAXMS of fx_line.lib
TEMPOS = (40, 60, 75, 90, 96, 100, 120, 125, 128, 144, 150, 160, 180, 200, 240, 300)
BEATS = [Fraction(n, d) * 2 ** octave / 4 for octave in range(5) for n, d in ((2, 3), (3, 4), (1, 1))]
LINES = (211, 257, 311, 379, 521, 887, 1607, 3203)  # lengths of lines of the reverbs
STRETCH = 3200  # samples of one setting: a new time is taken within 30 ms and read after 30 more
# The unit divides fast, up to 3 steps of a 32-bit number beside the true value: some more than that, either way.
HAIRS = (1 - 4.0e-7, 1, 1 + 4.0e-7)
EIGHTH = {"Sync": 6, "tempo": 120}  # 12000 samples
PART = 200  # settings: the harness plays up to 14 s
PROBE = """fx = library("fx_line.lib");
sync = fx.syncMenu(11); size = hslider("Size", 100, 30, 150, 1) * 0.01; line = nentry("Line", 211, 1, 9000, 1);
time = fx.ms2s(fx.syncMs(sync, 500, fx.MAXMS));
process(x) = attach(float(fx.whole(time)), x), fx.timeS(sync, 500), (fx.hop(time) : !, float, !),
  float(fx.sized(line, size));
"""

CLOCK = """fx = library("fx_osc.lib"); sync = fx.syncMenu(11);
hz = fx.syncHz(sync, 1.0);
process(x) = (fx.steps(8, hz * 0.25) : (float : attach(_, x)), _), fx.beat(hz);
"""


INTERVAL = """fx = library("fx_osc.lib");
process(x) = attach(fx.semis(nentry("Interval", 0, -24, 48, 1)), x) <: _, _;
"""
PITCH = """fx = library("fx_pitch.lib");
process(x) = fx.pitchof(8192.0 * x) <: _, _;
"""
HALVES = range(56, 2701)  # the periods that `track` finds, in half samples
GLIDE = """fx = library("fx_line.lib"); goal = nentry("Goal", 20640, 1, 96000, 1);
process(x) = attach(fx.motor(80, goal), x), fx.motors(60, goal);
"""
GOALS = (96000, 24000, 20640, 4800, 9600, 38400, 48000)  # samples: times that a player turns to, one after the other


# TRLC-LINKS: REQ-SND-832
def synced(division, tempo):
    """Samples of a division, exactly; halved until it fits the line."""
    samples = BEATS[division - 1] * 60 * FS / tempo
    while samples > LONGEST * FS // 1000:
        samples /= 2
    return samples


# TRLC-LINKS: REQ-SND-851
def late(rig, changes):
    """Samples from the beat to the last step that a clock begins in 13 s. changes: [(second, division, tempo)], the
    first at 0; two steps to a cycle of the division, as in a song that goes on in the new tempo from where it is."""
    settings = [(round(at * FS), {"Sync": d, "tempo": t}) for at, d, t in changes]
    y = rig.play([0.0] * (13 * FS), settings[1:], **settings[0][1])[0]
    starts = [i for i, (before, now) in enumerate(pairwise(y), 1) if now != before]
    ends = [at for at, _ in settings[1:]] + [starts[-1]]
    steps = sum(Fraction(end - at, FS) * 2 * Fraction(t) / (60 * BEATS[d - 1])
                for end, (at, _), (_, d, t) in zip(ends, settings, changes, strict=True))
    return float((steps - len(starts)) * 60 * BEATS[changes[-1][1] - 1] * FS / (2 * Fraction(changes[-1][2])))


# TRLC-LINKS: REQ-SND-851
def clock(work):
    """The counters of the synced movements by themselves: the step, the way through it, and the place in a cycle."""
    path = Path(work) / "clock.dsp"
    path.write_text(CLOCK)
    return fx_rig.Rig(path, work)


# TRLC-LINKS: REQ-SND-850
def intervals(work):
    """The ratio of an interval in semitones by itself."""
    path = Path(work) / "interval.dsp"
    path.write_text(INTERVAL)
    return fx_rig.Rig(path, work)


# TRLC-LINKS: REQ-SND-850, REQ-SND-851
def rounded(probe):
    """The lines in which a probe divides or takes a power: the unit rounds these differently, and it would add up."""
    with tempfile.TemporaryDirectory(prefix="fx-") as work:
        code = re.sub(r"/\*.*?\*/|//[^\n]*", "", probe(work).sound.code, flags=re.DOTALL)
    return [line.strip() for line in code.split("void compute", 1)[1].splitlines() if re.search(r"/|\bpowf?\(", line)]


# TRLC-LINKS: REQ-SND-835
def wrong_pitches():
    """The periods, in half samples, whose frequency is not the next step of 1/1024 Hz below the exact one."""
    with tempfile.TemporaryDirectory(prefix="fx-") as work:
        path = Path(work) / "pitch.dsp"
        path.write_text(PITCH)
        got = fx_rig.Rig(path, work).play([h / 2 / 8192 for h in HALVES])[0]
    return [h for h, hz in zip(HALVES, got, strict=False) if hz != 1024 * 2 * FS // h / 1024]


# TRLC-LINKS: REQ-SND-850
def cents_beside():
    """{interval in semitones: how far its ratio is from the exact one, in cents}, two octaves down to four up."""
    with tempfile.TemporaryDirectory(prefix="fx-") as work:
        rig = intervals(work)
        ratios = {n: rig.play([0.0] * FS, Interval=n)[0][-1] for n in range(-24, 49)}
    return {n: abs(1200 * math.log2(ratio) - 100 * n) for n, ratio in ratios.items()}


# TRLC-LINKS: REQ-SND-851
def off_the_beat():
    """(how many songs were compared, a line for each in which the last step is 1 ms or more beside the beat)."""
    songs = [[(0, d, t)] for t in TEMPOS[::3] for d in range(1, 16)]
    songs += [[(0, 6, 90), (3.21, 6, 131), (5.03, 6, 77.7), (8.4, 4, 160)], [(0, 9, 140), (4.0004, 9, 100)]]
    with tempfile.TemporaryDirectory(prefix="fx-") as work:
        rig = clock(work)
        found = [(song, late(rig, song)) for song in songs]
    return len(songs), [f"{song}: {samples:.0f} samples" for song, samples in found if abs(samples) >= 0.001 * FS]


# TRLC-LINKS: REQ-SND-832
def astray():
    """(how many times were compared, a line for each that a glide has not reached to the sample 4 s after the turn)."""
    found = []
    with tempfile.TemporaryDirectory(prefix="fx-") as work:
        path = Path(work) / "glide.dsp"
        path.write_text(GLIDE)
        rig = fx_rig.Rig(path, work)
        for start, goal in pairwise(GOALS):
            y = rig.play([0.0] * (5 * FS), [(FS, {"Goal": goal})], Goal=start)
            found += [(start, goal, name, side[-1]) for name, side in zip(("motor", "motors"), y, strict=True)]
    return len(found), [f"{name} from {start} to {goal}: {got:g}" for start, goal, name, got in found if got != goal]


# TRLC-LINKS: REQ-SND-832
def rows(rig, settings):
    """[value of each output] at the end of each setting."""
    moves = [(STRETCH * i, s) for i, s in enumerate(settings) if i]
    y = rig.play([0.0] * (STRETCH * len(settings)), moves, **settings[0])
    return [[int(channel[STRETCH * i - 1]) for channel in y] for i in range(1, len(settings) + 1)]


# TRLC-LINKS: REQ-SND-832
def played(settings):
    """The rows of all settings, in parts that the harness can hold."""
    with tempfile.TemporaryDirectory(prefix="fx-") as work:
        path = Path(work) / "probe.dsp"
        path.write_text(PROBE)
        rig = fx_rig.Rig(path, work)
        parts = [settings[k:k + PART] for k in range(0, len(settings), PART)]
        return [row for part in parts for row in rows(rig, part)]


# TRLC-LINKS: REQ-SND-832
def cases():
    """[(settings, the values that they are meant to give)], each time and size also a hair beside."""
    whole = [(d, t) for t in TEMPOS for d in range(1, 16) if synced(d, t).denominator < 3]
    found = []
    for hair, (i, (division, tempo)) in product(HAIRS, enumerate(whole)):
        line, percent = LINES[i % len(LINES)], 30 + i % 121
        values = {"Sync": division, "tempo": tempo * hair, "Size": percent * hair, "Line": line}
        found.append((values, [math.ceil(synced(division, tempo))] * 3 + [line * percent // 100]))
    return found


# TRLC-LINKS: REQ-SND-832
def faults():
    """(how many settings were compared, a line for each one that does not give the values that it is meant to)."""
    meant = cases()
    got = played([values for values, _ in meant])
    return len(meant), [f"{values}: {g}, meant {want}" for (values, want), g in zip(meant, got, strict=True) if g != want]


# TRLC-LINKS: REQ-SND-832
def exact(**values):
    """A check: a time that is a hair beside, as the unit may compute it, changes nothing in 12 s."""
    knob = "tempo" if "tempo" in values else next(iter(values))

    def check(rig):
        x = plucked([196], 1) * 12
        plain = rig.play(x, **values)
        for hair in HAIRS:
            if hair != 1:
                beside = apart_by(plain, rig.play(x, **{**values, knob: values[knob] * hair}))
                yield beside < -75, f"{knob} times {hair}: the sound differs by {beside:.0f} dB"
    return check


# TRLC-LINKS: REQ-SND-832
def turned(label, value, **values):
    """A check: once a time that was turned has arrived, the sound is the one that has had it from the start."""
    def check(rig):
        x = [0.0] * (6 * FS) + plucked([196, 1250], 1) + [0.0] * (3 * FS)
        there = rig.play(x, **values, **{label: value})
        beside = apart_by(there, rig.play(x, [(FS, {label: value})], **values))
        yield beside < -60, f"{label} turned to {value}: {beside:.0f} dB beside the same time from the start"
    return check


# TRLC-LINKS: REQ-SND-851
def on_the_beat(rig):
    """After 13 s the gate opens where the song is, also at a tempo whose steps are no whole number of samples."""
    y = rig.play(tone([6000], 13), Sync=6, tempo=140, Pattern=0, Length=50, Depth=100, Soft=1)[0]
    half = 0.5 * max(y)
    loud = [i for i, v in enumerate(y) if abs(v) > half]
    opens = [i for before, i in pairwise(loud) if i - before > 480]
    beside = opens[-1] - opens[0] - (len(opens) - 1) * 30 * FS / 140 / 2
    yield len(opens) > 50 and abs(beside) < 24, f"opening {len(opens)} is {beside:.0f} samples beside the beat"


# TRLC-LINKS: REQ-SND-851
def keeps_time(quarters=1, **values):
    """A check: a cycle of a synced movement comes about 10 s later at the same place in the song, within 0.2 ms: what
    ran away would be past 1 ms within a minute."""
    def check(rig):
        cycle = round(quarters * 60 * FS / 40)
        later = (12 * FS - cycle) // cycle * cycle  # both are heard within 2 to 14 s
        y = rig.play(tone([440], 14), **{"Sync": 9, "tempo": 40, **values})[0]
        at = range(2 * FS, 2 * FS + cycle)
        moved, half = (sum((y[i] - y[i + lag]) ** 2 for i in at) for lag in (later, cycle // 2))
        # beside by a part p of a cycle, a sine differs by pi p of what it does half a cycle away
        beside = 1000 * math.sqrt(moved / max(half, 1e-9)) / math.pi * cycle / FS
        yield half > 1e-3 and beside < 0.2, f"after {later / FS:g} s the movement is {beside:.2f} ms beside the beat"
    return check


TABLE = {
    "delay/bucket_delay": [turned("Time", 731)],
    "delay/digital_delay": [exact(**EIGHTH)],
    "delay/dual_delay": [exact(**EIGHTH)],
    "delay/filter_delay": [turned("Time", 1200)],
    "delay/glass_grains": [exact(Grain=200), turned("Time", 731)],
    "delay/grain_cloud": [exact(Grain=120)],
    "delay/ping_pong_delay": [exact(**EIGHTH)],
    "delay/pitch_delay": [turned("Time", 1200)],
    "delay/pulse_delay": [exact(Time=250, Pulse=0)],
    "delay/reverse_delay": [exact(Time=400)],
    "delay/rhythm_taps": [exact(**EIGHTH), turned("Time", 1200)],
    "delay/smear_delay": [turned("Time", 1200)],
    "delay/stutter": [exact(Slice=125, Auto=1)],
    "delay/tape_echo": [turned("Time", 731)],
    "delay/three_head_echo": [turned("Time", 151)],
    "filter/auto_wah": [keeps_time()],
    "filter/comb_filter": [keeps_time(Sweep=3)],
    "filter/filter_bank": [exact(**EIGHTH)],
    "filter/ladder_filter": [keeps_time(Sweep=2, Touch=0)],
    "filter/step_filter": [exact(**EIGHTH)],
    "filter/twin_filter": [keeps_time(Move=2, Motion=0)],
    "filter/vowel_filter": [keeps_time(Move=100, Touch=0)],
    "modulation/auto_pan": [keeps_time()],
    "modulation/barber_phaser": [keeps_time(1.25, Sync=3), keeps_time(1.25, Sync=3, Speed=-1)],
    "modulation/bias_tremolo": [keeps_time()],
    "modulation/bucket_chorus": [keeps_time()],
    "modulation/classic_chorus": [keeps_time()],
    "modulation/classic_flanger": [keeps_time()],
    "modulation/four_stage_phaser": [keeps_time()],
    "modulation/harmonic_tremolo": [keeps_time()],
    "modulation/lamp_phaser": [keeps_time()],
    "modulation/optical_tremolo": [keeps_time()],
    "modulation/pattern_tremolo": [exact(**EIGHTH), on_the_beat],
    "modulation/pitch_vibrato": [keeps_time()],
    "modulation/stage_phaser": [keeps_time()],
    "modulation/tape_flanger": [keeps_time(Wow=0)],
    "modulation/touch_tremolo": [keeps_time(**{"Touch Speed": 0, "Touch Depth": 0})],
    "pitch/step_shifter": [exact(**EIGHTH)],
    "reverb/echo_room": [turned("Time", 731)],
    "reverb/hall": [turned("Pre Delay", 120)],
    "reverb/reverse_reverb": [turned("Time", 1200)],
}

if __name__ == "__main__":
    sys.exit(fx_rig.main(TABLE, sys.argv[1:]))
