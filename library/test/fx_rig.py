# SPDX-License-Identifier: GPL-3.0-or-later
# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
"""Playing one effect with chosen and moving controls, and what the fx_*_test.py files measure.

A test file has a table {sound: [check]}; a check takes a Rig and yields (holds, what it is)."""
import array
import concurrent.futures as cf
import itertools
import math
import re
import tempfile
from pathlib import Path

import sounds
from fx_signal import FS, db, magnitude, tone

RAMP = 30  # blocks: the engine ramps a turned knob over 20 ms
# A failure that says how a check stopped instead of what it measured: no proof that it saw a fault.
CRASHED = re.compile(r"\b\w*(Error|Exception|Expired|Traceback)\b|: compared nothing$")


class Rig:
    """One effect with its harness."""

    # TRLC-LINKS: REQ-SND-831
    def __init__(self, path, work):
        self.sound = sounds.load(path, work)
        self.controls = {c.label: c for c in self.sound.controls}

    # TRLC-LINKS: REQ-SND-831
    def row(self, values):
        unknown = values.keys() - self.controls.keys()
        if unknown:
            raise KeyError(f"{self.sound.path.stem} has no control {sorted(unknown)}")
        return [values.get(c.label, c.init) for c in self.sound.controls]

    # TRLC-LINKS: REQ-SND-831
    def play(self, x, moves=(), **values):
        """The output channels for the input x (one list, or one per channel). moves: (sample,
        {label: value}) in ascending order; each adds to what was set before."""
        rows = [("0", self.row(values))]
        for at, change in moves:
            values = {**values, **change}
            rows.append((str(at), self.row(values)))
        channels = x if isinstance(x[0], (list, tuple)) else [x]
        source, result = self.sound.dir / "in.wav", self.sound.dir / "out.wav"
        source.write_bytes(wav(channels))
        self.sound.run(rows, "play", source, result)
        y = array.array("f", result.read_bytes()[44:])
        if not all(map(math.isfinite, y)):
            raise ValueError("a sample is not finite")  # every comparison with it would say nothing
        return [y[c::self.sound.outputs] for c in range(self.sound.outputs)]


# TRLC-LINKS: REQ-SND-831
def wav(channels):
    """A 32-bit float WAV as the harness reads it."""
    n, size = len(channels), 4 * len(channels) * len(channels[0])
    head = array.array("I", [0x46464952, 36 + size, 0x45564157, 0x20746D66, 16, 3 | n << 16, FS,
                             4 * n * FS, 4 * n | 32 << 16, 0x61746164, size])
    frames = itertools.chain.from_iterable(zip(*channels, strict=True))
    return head.tobytes() + array.array("f", frames).tobytes()


# TRLC-LINKS: REQ-SND-840
def gains(rig, freqs, **values):
    """dB of the first channel at each frequency, from steady tones soft enough to stay linear; all at once, for an
    effect may even out the level of what it lets through."""
    y = rig.play(tone(freqs, 2, 0.01), **values)[0][FS:]
    return [db(100 * magnitude(y, f)) for f in freqs]


# TRLC-LINKS: REQ-SND-830
def outcome(check, rig):
    """[(holds, text)] of one check. A sound that is broken may leave nothing to measure: that fails, and so
    does a check that has compared nothing."""
    name = getattr(check, "__qualname__", "check").split(".")[0]
    try:
        return [(bool(ok), text) for ok, text in check(rig)] or [(False, f"{name}: compared nothing")]
    except (sounds.BuildError, ArithmeticError, LookupError, RuntimeError, ValueError) as e:
        return [(False, f"{name}: {type(e).__name__}: {e}")]


# TRLC-LINKS: REQ-SND-830
def examine(path, checks):
    """[(holds, text)] of one sound."""
    name = f"{path.parent.name}/{path.stem}"
    with tempfile.TemporaryDirectory(prefix="fx-") as work:
        try:
            rig = Rig(path, work)
        except sounds.BuildError as e:
            return [(False, f"{name}: {e}")]
        return [(ok, f"{name}: {text}") for check in checks for ok, text in outcome(check, rig)]


# TRLC-LINKS: REQ-SND-830
def source(name):
    """The Faust or C file of "category/sound"."""
    path = sounds.LIB / f"{name}.dsp"
    return path if path.exists() else path.with_suffix(".c")


# TRLC-LINKS: REQ-SND-830
def results(table):
    """[(holds, text)] of all checks of a table {"category/sound": [check]}."""
    with cf.ThreadPoolExecutor(3) as pool:
        return list(itertools.chain.from_iterable(pool.map(examine, map(source, table), table.values())))


# TRLC-LINKS: REQ-SND-830
def main(table, argv):
    """Runs the checks of a table; argv may name some sounds."""
    chosen = {name: c for name, c in table.items() if not argv or Path(name).name in argv}
    rows = results(chosen)
    for ok, text in rows:
        print("ok  " if ok else "FAIL", text)
    bad = sum(not ok for ok, _ in rows)
    print(f"{len(rows)} qualities of {len(chosen)} sounds, {bad} failing")
    return int(bad > 0 or not rows)
