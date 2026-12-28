# SPDX-License-Identifier: GPL-3.0-or-later
# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
"""Plays a module in the simulated DSP, and the same C built by gcc on the PC (alike.py compares the two).

  python3 library/test/on_dsp.py [--long] [--keep DIR] SOURCE...

prints for each sound how far apart they are. A sound that differs gets the lines that its owner and the owner of
the compiler need: the sound and its commit, the block in which it starts, and the settings and the length of the
shortest performance that still shows it, whose files --keep leaves in a directory of the sound's name.

Environment: SOUNDC, and as for sounds.py. A play takes about as long as the sound; its build a minute."""
import argparse
import json
import os
import shutil
import struct
import sys
import tempfile
import time
from dataclasses import dataclass, field
from pathlib import Path

import alike
import numpy as np
import sounds
from alike import BLOCK, FS

CHANNELS = 4
SECOND = FS // BLOCK        # blocks
RAMP = 30                   # blocks in which the engine moves a control: 20 ms
TOUCH = 75                  # blocks at each end of a control in the long performance: 50 ms
CHORD = (82.41, 123.47, 164.81, 207.65, 246.94, 329.63)
CHORDS = 2                  # chords to a setting: the last of them has the same notes as the first
HELD = CHORDS * alike.AGAIN * alike.STEP    # blocks of a setting


@dataclass
class Built:
    """A module, the program of gcc from the same C, and what the performance needs to know of the sound."""
    path: Path
    module: Path
    host: Path
    controls: list
    presets: list

    @property
    # TRLC-LINKS: REQ-SND-933
    def kind(self):
        return self.path.parent.name


@dataclass
class Performance:
    """The input (channels, samples), and what is done while it plays: (block, None) for a reset, else
    (block, (index of the control, value)). `holds` are the settings that stay for a while, in their order."""
    x: np.ndarray
    script: list
    holds: list = field(default_factory=list)

    # TRLC-LINKS: REQ-SND-933
    def text(self):
        """The script for both players, which read it line by line and so need it in the order of the blocks."""
        at = [b for b, _ in self.script]
        if at != sorted(at):
            raise ArithmeticError("the script is not in the order of its blocks")
        lines = (f"{b} set {a[0]} {a[1]:.9g}" if a else f"{b} reset" for b, a in self.script)
        return "".join(f"{line}\n" for line in lines)

    # TRLC-LINKS: REQ-SND-933
    def cut(self, first, last):
        """The blocks first..last-1; what was done before them is done at their start."""
        kept = [(max(0, b - first), a) for b, a in self.script if b < last]
        return Performance(self.x[:, first * BLOCK:last * BLOCK], kept)


# TRLC-LINKS: REQ-SND-933
def build(path, work, source=None):
    """`source` instead of the sound's own file gives the module another C than the one that gcc builds."""
    module, soundc = work / "module.ohx", sounds.SOUNDC
    env = {**os.environ, "FAUST": str(sounds.FAUST_SIR)}
    sounds.must("soundc", [soundc, "build", path, "-o", module, "--keep", work, "--experimental"], env=env)
    generated = Path(source or work / f"{path.stem}.gen.c")
    host = work / "host"
    sounds.must("gcc", ["gcc", "-O2", "-w", "-march=x86-64-v2", "-fwrapv", "-ffp-contract=off", "-I", sounds.ABI,
                        "-I", sounds.LIB.parent / "crates/soundc/c", generated, sounds.HERE / "unit_host.c",
                        "-o", host, "-lm"])
    sound = sounds.load(path, work)
    beside = path.with_suffix(".presets.json")
    presets = json.loads(beside.read_text())["presets"] if beside.exists() else []
    return Built(path, module, host, sound.controls, [p["params"] for p in presets])


# TRLC-LINKS: REQ-SND-933
def chords(blocks):
    """Four channels: a chord that is struck every AGAIN stretches, 0.8 s, damped after 0.5 s and then silent; the strings of each
    channel are a little apart from those of the others."""
    n = np.arange(blocks * BLOCK)
    since = n % (alike.AGAIN * alike.STEP * BLOCK)
    t = since / FS
    pick = np.random.default_rng(1).uniform(-1, 1, len(n)) * np.exp(-since / 100) * 0.1
    held = np.clip((0.5 - t) / 0.01, 0, 1)
    # TRLC-LINKS: REQ-SND-933
    def channel(c):
        strings = sum(np.sin(2 * np.pi * f * h * (1 + c / 1000) * t) * np.exp(-t * h) / h
                      for f in CHORD for h in range(1, 7))
        return (strings * 0.06 + pick) * held
    return np.stack([channel(c) for c in range(CHANNELS)]).astype(np.float32)


# TRLC-LINKS: REQ-SND-933
def usable(controls):
    """(index, control) of those that a player moves; the number of an item of the user's library is not one."""
    return [(i, c) for i, c in enumerate(controls) if "resource" not in c.meta]


# TRLC-LINKS: REQ-SND-933
def moved(at, i, ends):
    """Control i on its way from one value to another, as the engine moves one."""
    start, end = ends
    return [(at + k, (i, start + (end - start) * (k + 1) / RAMP)) for k in range(RAMP)]


# TRLC-LINKS: REQ-SND-933
def away(controls):
    """The first control with a range and the first switch or menu, each to the end that is farther away."""
    ranged = [(i, c) for i, c in controls if not c.switch and not c.choices]
    switched = [(i, c) for i, c in controls if c.switch or c.choices]
    return [(i, c, c.hi if c.hi - c.init >= c.init - c.lo else c.lo) for i, c in (*ranged[:1], *switched[:1])]


# TRLC-LINKS: REQ-SND-933
def chosen(controls, preset):
    """What each control is after the preset was chosen: one that it does not name has its default."""
    return [(i, dict(c.choices or []).get(v, v)) for i, c in controls for v in [preset.get(c.label, c.init)]]


# TRLC-LINKS: REQ-SND-933
def touches(controls, at):
    """Every control for a while at both ends, one after the other, and back."""
    script = []
    for i, c in controls:
        for start, end in ((c.init, c.hi), (c.hi, c.lo)):
            script += [(at, (i, end))] if c.switch or c.choices else moved(at, i, (start, end))
            at += TOUCH
        script.append((at, (i, c.init)))
    return script, at


# TRLC-LINKS: REQ-SND-933
def settings(built, long):
    """(name, blocks, the changes that make it from the one before, whether it stays) of every part, from the defaults to the
    defaults: a control moved and one switched, and a preset. The long performance has three presets and every
    control at both ends as well."""
    controls = usable(built.controls)
    yield alike.DEFAULTS, HELD, [], True
    yield "controls moved", HELD, [change for i, c, end in away(controls) for change in
                                   ([(0, (i, end))] if c.switch or c.choices else moved(0, i, (c.init, end)))], True
    for k, preset in enumerate(built.presets[:3 if long else 1], 1):
        yield f"preset {k}", HELD, [(0, change) for change in chosen(controls, preset)], True
    back = [(0, change) for change in chosen(controls, {})]
    if long:
        ends, blocks = touches(controls, 0)
        yield "every control at both ends", blocks, back + ends, False
    yield alike.DEFAULTS, HELD, back, True


# TRLC-LINKS: REQ-SND-933
def performance(built, long):
    """All settings; a gap as a bypass leaves it, which holds the module while the input goes on; a reset, and the
    beginning again."""
    script, holds, at = [], [], 0
    for name, blocks, changes, stays in settings(built, long):
        stretches = -(-blocks // (alike.AGAIN * alike.STEP)) * alike.AGAIN      # so that every setting begins with a chord
        script += [(at + k, action) for k, action in changes]
        holds.append(alike.Hold(name, at // alike.STEP, stretches, stays))
        at += stretches * alike.STEP
    gap, held = at * BLOCK, SECOND // 5 * BLOCK
    reset = at + SECOND // 4
    x = chords(reset + SECOND // 5)
    x = np.concatenate([x[:, :gap], x[:, gap + held:], x[:, :HELD // CHORDS * BLOCK]], axis=1)
    return Performance(x, sorted([*script, (reset, None)], key=lambda line: line[0]), holds)


# TRLC-LINKS: REQ-SND-933
def chunk(data):
    """The samples of a WAV file with 32-bit floats, as (channels, samples)."""
    at, channels = 12, 1
    while at < len(data):
        name, size = struct.unpack_from("<4sI", data, at)
        if name == b"fmt ":
            channels = struct.unpack_from("<H", data, at + 10)[0]
        if name == b"data":
            return np.frombuffer(data, "<f4", size // 4, at + 8).reshape(-1, channels).T
        at += 8 + size + size % 2
    raise ArithmeticError("a WAV file without samples")


# TRLC-LINKS: REQ-SND-933
def wav(x):
    """The other way."""
    body = x.T.astype("<f4").tobytes()
    head = struct.pack("<4sIHHIIHH", b"fmt ", 16, 3, len(x), FS, FS * 4 * len(x), 4 * len(x), 32)
    return b"RIFF" + struct.pack("<I", len(body) + 36) + b"WAVE" + head + b"data" + struct.pack("<I", len(body)) + body


# TRLC-LINKS: REQ-SND-933
def by_unit(built, played):
    """What the module gives in the simulated DSP."""
    source, script, sink = (built.module.with_name(n) for n in ("unit.wav", "script", "played.wav"))
    source.write_bytes(wav(played.x))
    script.write_text(played.text())
    sounds.must("soundc", [sounds.SOUNDC, "render", built.module, "-i", source, "-o", sink, "--play", script])
    return chunk(sink.read_bytes())


# TRLC-LINKS: REQ-SND-933
def by_pc(built, played, *fault):
    """What the program of gcc gives; with a fault (its name, a word of the state) of unit_host.c."""
    source, script, sink = (built.module.with_name(n) for n in ("in.f32", "script", "out.f32"))
    source.write_bytes(played.x.reshape(CHANNELS, -1, BLOCK).transpose(1, 0, 2).astype("<f4").tobytes())
    script.write_text(played.text())
    told = sounds.must("the PC", [built.host, script, source, sink, *fault])
    blocks = played.x.shape[1] // BLOCK
    y = np.frombuffer(sink.read_bytes(), "<f4").reshape(blocks, -1, BLOCK).transpose(1, 0, 2)
    return y.reshape(len(y), -1), told


@dataclass
class Compared:
    """What the comparison of one performance found."""
    stretches: np.ndarray
    faults: list
    first: int | None
    unseen: list        # where nobody has looked whether the difference grows


# TRLC-LINKS: REQ-SND-933
def compare(built, played):
    unit, (pc, _) = by_unit(built, played), by_pc(built, played)
    growing, unseen = alike.grown(unit, pc, played.holds)
    return Compared(alike.apart(unit, pc), alike.faults(unit, pc, built.kind) + growing,
                    alike.first_block(unit, pc, alike.bar(built.kind)), unseen)


# TRLC-LINKS: REQ-SND-933
def smallest(built, played, first):
    """The shortest performance that still differs: it ends soon after the first difference, and starts as late as
    halving finds."""
    last = min(first + 2 * alike.STEP, played.x.shape[1] // BLOCK)
    played, early, late = played.cut(0, last), 0, last - alike.STEP
    while late - early > alike.STEP:
        middle = (early + late) // 2
        shows = compare(built, played.cut(middle, last)).first is not None
        early, late = (middle, late) if shows else (early, middle)
    return played.cut(early, last)


# TRLC-LINKS: REQ-SND-933
def away_from_defaults(built, played):
    """The controls that are away from their defaults at the end of a performance, by name."""
    now = dict(a for _, a in played.script if a)
    names = {i: c.label for i, c in enumerate(built.controls) if abs(now.get(i, c.init) - c.init) > 1e-6}
    return ", ".join(f"{name} {now[i]:g}" for i, name in names.items()) or "the defaults"


# TRLC-LINKS: REQ-SND-933
def finding(built, played, found):
    """The lines for the owners of the sound and of the compiler; the shortest performance is left beside the module."""
    commit = sounds.run(["git", "-C", built.path.parent, "describe", "--always", "--dirty", "--abbrev=12"]).stdout.strip()
    lines = [f"{built.kind}/{built.path.stem} at commit {commit}", *found.faults,
             f"stretches of {alike.STEP} blocks, dB: {' '.join(f'{v:.0f}' for v in found.stretches)}"]
    if found.first is not None:
        least = smallest(built, played, found.first)
        again = compare(built, least)
        built.module.with_name("in.wav").write_bytes(wav(least.x))
        lines.append(f"smallest input: {least.x.shape[1] // BLOCK} blocks, differs from block {again.first}, "
                     f"with {away_from_defaults(built, least)}")
    return "\n  ".join(lines)


# TRLC-LINKS: REQ-SND-933
def keep_files(built, keep):
    """The shortest performance and the module, in a directory of the sound's name."""
    place = Path(keep) / f"{built.kind}-{built.path.stem}"
    place.mkdir(parents=True, exist_ok=True)
    for name in ("in.wav", "script", "module.ohx"):
        if built.module.with_name(name).exists():
            shutil.copy(built.module.with_name(name), place)


# TRLC-LINKS: REQ-SND-933
def examine(path, long=False, keep=None):
    """(the largest difference in dB, the finding or None, where growth was not looked at) for a sound of the library."""
    with tempfile.TemporaryDirectory(prefix="snd-") as work:
        built = build(path.resolve(), Path(work))
        played = performance(built, long)
        found = compare(built, played)
        wrong = finding(built, played, found) if found.faults else None
        if wrong and keep:
            keep_files(built, keep)
        return max(found.stretches), wrong, found.unseen


# TRLC-LINKS: REQ-SND-933
def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("sources", nargs="+", type=Path)
    ap.add_argument("--long", action="store_true", help="every control at both ends as well")
    ap.add_argument("--keep", help="a directory for the smallest performances")
    args = ap.parse_args()
    bad = 0
    for path in args.sources:
        started = time.monotonic()
        try:
            worst, wrong, unseen = examine(path, args.long, args.keep)
        except (sounds.BuildError, ArithmeticError) as e:
            worst, wrong, unseen = float("nan"), f"{path}: {e}", []
        bad += wrong is not None
        print(f"{'DIFFERS' if wrong else 'same   '} {worst:7.1f} dB  {time.monotonic() - started:4.0f} s  "
              f"{path.parent.name}/{path.stem}" + (f"\n  {wrong}" if wrong else "")
              + (f"\n  growth not looked at: {', '.join(unseen)}" if unseen else ""), flush=True)
    return bad != 0


if __name__ == "__main__":
    sys.exit(main())
