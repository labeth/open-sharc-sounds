#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
"""The rigs on both simulated DSPs: what the unit sends them is played by the engine image, with a guitar or a bass
at the input. Compared with this computer and with what the unit reckons: the loudness of every snapshot, the load
of both DSPs, and that nothing is refused or late; and its tone, octave by octave, which loudness does not show.

  python3 library/test/rig_played.py OUT [NAME ...]

SOUNDC, DSP_RENDER and ENGINE_LDR as in needs.py; open-helixlt-firmware is beside this repository. Each rig that
is done leaves OUT/NAME.json, and the next run goes on with the others: a new image or sound needs a new OUT."""
import json
import re
import statistics
import struct
import sys
import tempfile
from dataclasses import asdict, dataclass
from pathlib import Path

import complete
import loudness
import numpy as np
import on_unit
import rig_unit
import rigs
import sounds
from rig import FS
from rig_player import HEARD, OCTAVES, bands

LOADED, PRESS = 2000, 400  # ms: `ohfw-xtask rig` steps on the first footswitch then, and on the next one so much later
HOLD = 1200  # ms that a snapshot is played here
BRIEF = 100  # ms after a switch of the rig's own: only the load is read
SETTLE = 400  # ms of them that are not compared: the ramps, and what is left of the snapshot before
EMPTY = 20  # ms for a footswitch without a snapshot
ROUND = 10  # footswitches 1 to 5 and 7 to 11
NEAR = 2  # dB from the loudness on this computer, once what all rigs have in common is taken out
TONE = 3  # dB in any octave from 62.5 Hz to 8 kHz that is heard: a turn of a tone control that everybody notices
LEVEL = 1  # dB that all rigs have in common, at most: a digital way at unity gain
VOLUME = 0x0A  # the message with the volume of the outputs: a factor and the time to reach it (dsp-protocol.md)
SILENT = -120  # LUFS
LOAD, PEAK = 4, 3  # the report of a DSP and its word with the longest block in % (dsp-protocol.md)
COUNTS = {"overruns": 4, "messages lost": 7, "blocks missed": 8, "graphs late": 11, "blocks not sent": 12,
          "messages late": 13, "blocks late": 14}


@dataclass
class Played:
    """What the unit did with a rig: LUFS and dBFS in the octaves of each snapshot there, at full volume, and here, % of
    each DSP, and what went wrong."""
    unit: list
    computer: list
    unit_tone: list
    computer_tone: list
    load: list
    reckoned: list
    wrong: list


# TRLC-LINKS: REQ-SND-143
def steps(snapshots):
    """The ms at which each footswitch is stepped on here, and the end."""
    lengths = [HOLD if k < snapshots else EMPTY for k in range(rigs.ROW)] + [BRIEF] * (ROUND - rigs.ROW)
    return [LOADED + sum(lengths[:k]) for k in range(ROUND + 1)]


# TRLC-LINKS: REQ-SND-143
def retimed(script, snapshots):
    """The script of the first round, with time to hear every snapshot."""
    begins, lines = steps(snapshots), []
    for text in script.splitlines():
        ms, rest = text.split(" ", 1)
        step, after = divmod(int(ms) - LOADED, PRESS)
        if int(ms) < LOADED:
            lines.append(text)
        elif step < ROUND:
            lines.append(f"{min(begins[step] + after, begins[step + 1])} {rest}")
    return "\n".join(lines) + "\n"


# TRLC-LINKS: REQ-SND-143
def reports(log):
    """[(ms, DSP, words)] of the load reports."""
    for text in log.splitlines():
        ms, dsp, *words = text.split()
        if int(words[0], 16) == LOAD:
            yield float(ms), dsp, words


# TRLC-LINKS: REQ-SND-143
def loads(log):
    """The longest block of each DSP in %, from the first footswitch on."""
    peaks = {"dsp1": 0.0, "dsp2": 0.0}
    for ms, dsp, words in reports(log):
        if ms > LOADED:
            peaks[dsp] = max(peaks[dsp], struct.unpack(">f", bytes.fromhex(words[PEAK]))[0])
    return list(peaks.values())


# TRLC-LINKS: REQ-SND-143
def counted(log, name, place):
    """The highest count in this word of the reports of a DSP."""
    return max((int(words[place], 16) for _, dsp, words in reports(log) if dsp == name), default=0)


# TRLC-LINKS: REQ-SND-143
def lost(log):
    """What a DSP counted that must not happen."""
    counts = {f"{name}: {what}": counted(log, name, place) for what, place in COUNTS.items() for name in ("dsp1", "dsp2")}
    return [f"{what}: {count}" for what, count in counts.items() if count]


# TRLC-LINKS: REQ-SND-143
def lufs(y):
    """The loudness; what is silent or not finite counts as SILENT."""
    try:
        return loudness.loudness(y)
    except ValueError:
        return SILENT


# TRLC-LINKS: REQ-SND-143
def tone(y):
    """dBFS in each octave, the mean power of the sides: one side counts as two that are alike. The ends are faded: cut off
    hard, a loud bass leaks into the treble, by up to 9 dB more or less when the same sound starts 10 ms later."""
    fade = np.hanning(len(y[0])) * (8 / 3) ** 0.5
    sides = [10 ** (bands(side * fade) / 10) for side in y]
    return (10 * np.log10(np.mean(sides, axis=0))).tolist()


# TRLC-LINKS: REQ-SND-143
def heard(y, snapshots):
    """What was played in each snapshot: y has a row for each side."""
    begins = [ms * FS // 1000 for ms in steps(snapshots)]
    return [y[:, begins[k] + SETTLE * FS // 1000 : begins[k + 1]] for k in range(snapshots)]


# TRLC-LINKS: REQ-SND-143
def here(rig, library, x):
    """The same on this computer."""
    begins = [ms * FS // 1000 for ms in steps(len(rig["snapshots"]))]
    for k, shot in enumerate(rig["snapshots"]):
        y = np.array(library.play(rig, shot, list(x[begins[k] : begins[k + 1]])))
        yield y[:, SETTLE * FS // 1000 :]


# TRLC-LINKS: REQ-SND-143
def both_sides(path):
    """The two channels that dsp-render writes, with 24 bits a sample."""
    raw = np.frombuffer(path.read_bytes()[44:], np.uint8)
    b = raw[: len(raw) // 6 * 6].reshape(-1, 2, 3).astype(np.int32)
    return ((b[..., 0] << 8 | b[..., 1] << 16 | b[..., 2] << 24) >> 8).T / on_unit.FULL


# TRLC-LINKS: REQ-SND-143
def volume(script):
    """The volume that the unit has set for the outputs of DSP 2; full, as dsp-render starts, without a message."""
    factor = 1.0
    for text in script.splitlines():
        _, dsp, kind, *words = text.split()
        if dsp in {"2", "both"} and kind == "raw" and int(words[0], 16) >> 24 == VOLUME:
            factor = struct.unpack(">f", bytes.fromhex(words[2]))[0]
    return max(factor, 1e-6)


# TRLC-LINKS: REQ-SND-143
def sent(rig, modules, work):
    """(the script of the unit for a rig, the load that it reckons with)"""
    (path,) = work.glob("*.json")
    told = sounds.must("rig", [*rig_unit.PLAY, path, work / "sent.txt", *(modules[s["sound"]] for s in rig["chain"])])
    text = (work / "sent.txt").read_text().replace("both load 250", "both load 100")
    return retimed(text, len(rig["snapshots"])), rig_unit.most(rig_unit.told(told))


# TRLC-LINKS: REQ-SND-143
def play(name, rig, modules):
    """A rig, played by the unit. The guitar comes in at the level that it has here (on_unit.BITS_LATE): a sound that
    distorts would show it, and not only at its output."""
    with tempfile.TemporaryDirectory(prefix="rig-") as place:
        work = Path(place)
        rig_unit.export({name: rig}, modules, work)
        script, reckoned = sent(rig, modules, work)
        library, shots = rigs.Rigs(work), len(rig["snapshots"])
        end = steps(shots)[-1]
        x = np.resize(library.phrases[rig["plays"]], end * FS // 1000)
        (work / "scene.txt").write_text(script)
        on_unit.write(work / "in.wav", x * on_unit.HEARD)
        done = sounds.run([on_unit.RENDER, "--ldr", on_unit.IMAGE, "--script", work / "scene.txt",
                           "--in", f"dsp1:13:7={work / 'in.wav'}", "--out", f"dsp2:18={work / 'out.wav'}:6,7",
                           "--time", f"{end}ms", "--log", work / "log.txt"])
        said = done.stdout + done.stderr
        if done.returncode:
            raise sounds.BuildError(f"dsp-render: {said[-400:]}")
        log = (work / "log.txt").read_text()
        refused = [f"refused messages: {n}" for n in re.findall(r"refused messages (\d+)$", said, re.M) if n != "0"]
        there, own = heard(both_sides(work / "out.wav") / (volume(script) * on_unit.HEARD), shots), list(here(rig, library, x))
        return Played(*([measure(y) for y in ys] for measure in (lufs, tone) for ys in (there, own)), loads(log),
                      list(reckoned), [*refused, *lost(log)])


# TRLC-LINKS: REQ-SND-143
def unlike(played, offset):
    """The snapshots that are not as loud as on this computer."""
    apart = [unit - computer - offset for unit, computer in zip(played.unit, played.computer, strict=True)]
    return [f"snapshot {k} is {d:+.1f} dB from this computer" for k, d in enumerate(apart, 1) if not abs(d) <= NEAR]


# TRLC-LINKS: REQ-SND-143
def recoloured(played, offset):
    """The snapshots with another tone than on this computer, and the octave that differs most of those that are heard."""
    for k, (unit, computer) in enumerate(zip(played.unit_tone, played.computer_tone, strict=True), 1):
        there, own = np.array(unit) - offset, np.array(computer)
        louder = np.maximum(there, own)
        apart = np.where(louder > louder.max() - HEARD, there - own, 0)
        worst = np.abs(apart).argmax()
        if not abs(apart[worst]) <= TONE:
            yield f"snapshot {k} has {apart[worst]:+.1f} dB at {OCTAVES[worst]:.0f} Hz"


# TRLC-LINKS: REQ-SND-143
def heavier(played):
    """The DSPs that need more than the unit reckons with."""
    both = enumerate(zip(played.load, played.reckoned, strict=True), 1)
    return [f"DSP {dsp} takes {load:.1f} %, the unit reckons with {most:.1f}" for dsp, (load, most) in both if not load <= most]


# TRLC-LINKS: REQ-SND-143
def faults(played, offset):
    """What is wrong with a rig on the unit; `offset` is the dB that all rigs have in common."""
    return [*played.wrong, *unlike(played, offset), *recoloured(played, offset), *heavier(played)]


# TRLC-LINKS: REQ-SND-143
def level(results):
    """dB that all rigs have in common: the middle of what lies between the unit and this computer."""
    return statistics.median(u - c for p in results for u, c in zip(p.unit, p.computer, strict=True))


# TRLC-LINKS: REQ-SND-143
def shifted(offset):
    """The fault that every rig has, and that the comparison of one with the others would not show."""
    return [] if abs(offset) <= LEVEL else [f"all rigs play {offset:+.1f} dB from this computer, at most {LEVEL}"]


# TRLC-LINKS: REQ-SND-143
def built(sound, out):
    """The module of a sound, built if OUT does not hold it."""
    module = out / f"{sound.replace('/', '-')}.ohx"
    if not module.exists():
        complete.build(rigs.source(sound), module)
    return module


# TRLC-LINKS: REQ-SND-143
def fill(out, chosen):
    """Plays the rigs that OUT does not hold yet."""
    left = {name: rig for name, rig in chosen.items() if not (out / f"{name}.json").exists()}
    for name, rig in left.items():
        played = play(name, rig, {s["sound"]: built(s["sound"], out) for s in rig["chain"]})
        (out / f"{name}.json").write_text(json.dumps(asdict(played)) + "\n")
        print(f"{name} is played", flush=True)


# TRLC-LINKS: REQ-SND-143
def main(out, names):
    """Plays what is missing and judges all of it; the number of rigs with a fault, and one for a fault of all."""
    chosen = rigs.load(names)
    out.mkdir(parents=True, exist_ok=True)
    fill(out, chosen)
    results = {name: Played(**json.loads((out / f"{name}.json").read_text())) for name in chosen}
    offset = level(results.values())
    common = shifted(offset)
    bad = len(common)
    print(f"in common: {offset:+.1f} dB  {''.join(common) or 'ok'}")
    for name, played in results.items():
        wrong = list(faults(played, offset))
        bad += bool(wrong)
        one, two = played.load
        print(f"{name:14} {one:5.1f} {two:5.1f} %  {'; '.join(wrong) or 'ok'}")
    return bad


if __name__ == "__main__":
    sys.exit(bool(main(Path(sys.argv[1]).resolve(), sys.argv[2:])))
