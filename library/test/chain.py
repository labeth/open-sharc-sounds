#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
"""Whether a drive, an amplifier and a cabinet in a row are as loud as all other sounds (loudness.py) and leave
room under full scale.

  python3 library/test/chain.py          prints the loudness of every amplifier and cabinet in the usual chain,
                                         the loudest presets, and the chains with a drive that peak the highest

The input is the loudest thing a player does with an open guitar, a chord of six strings, and for a bass a line
of single notes, both at -24 dBFS RMS."""

import concurrent.futures as cf
import sys
import tempfile
from pathlib import Path

import character
import check
import loudness
import rig as measuring
import sounds

ROOM = -1  # dBFS that no combination with a drive goes over
CLEAR = -3  # dBFS that no setting of an amplifier or a cabinet goes over in the usual chain
EVEN, PRESETS_EVEN = 1.5, 2  # dB from loudness.TARGET there, at the default and at a preset
# The usual amplifier and cabinet: with them the others are measured. The loudness of a chain is that of its two
# parts to 0.6 dB on the average, so any others would do.
USUAL = {"guitar": ("smoothlead", "g112open"), "bass": ("bassmodern", "b410")}
BASSES = {"bassgrowl", "basslarge", "bassmodern", "basssmall", "b115", "b118", "b212", "b410", "b810"}
BASS_LINE = (41.2, 41.2, 61.74, 41.2, 55, 55, 82.41, 55, 49, 49, 73.42, 49, 61.74, 41.2, 82.41, 41.2)
NONE = "-"  # no drive
CLASSES = {"drive", "amp", "cab"}
DRIVES = 3  # so many of the drives go on to the cabinets


# TRLC-LINKS: REQ-SND-894
def through(path, inputs):
    """[(names so far and this one, output)] of a sound for each input."""
    with tempfile.TemporaryDirectory(prefix="snd-") as work:
        rig = measuring.Rig(path, Path(work))
        return [((*names, path.stem), rig.play(x)) for names, x in inputs]


# TRLC-LINKS: REQ-SND-894
def stage(cls, inputs):
    """Every sound of a class behind every input."""
    paths = sorted((sounds.LIB / cls).glob("*.dsp"))
    with cf.ThreadPoolExecutor(2) as pool:
        return [row for rows in pool.map(lambda p: through(p, inputs), paths) for row in rows]


# TRLC-LINKS: REQ-SND-894
def hardest(rows):
    """For each amplifier what it plays without a drive and behind the drives that make it peak the highest."""
    for name in sorted({names[1] for names, _ in rows}):
        own = [r for r in rows if r[0][1] == name]
        alone = [r for r in own if r[0][0] == NONE]
        yield from alone + sorted((r for r in own if r[0][0] != NONE), key=lambda r: -measuring.peak(r[1]))[:DRIVES]


# TRLC-LINKS: REQ-SND-894
def loudest():
    """[(peak in dBFS, (drive, amplifier, cabinet))], the loudest first."""
    strum = measuring.strum()
    driven = [((NONE,), strum), *stage("drive", [((), strum)])]
    played = stage("cab", list(hardest(stage("amp", driven))))
    return sorted(((measuring.peak(y), names) for names, y in played), reverse=True)


# TRLC-LINKS: REQ-SND-804
def phrase(kind):
    """What is played on a guitar or a bass, -24 dBFS RMS."""
    if kind == "guitar":
        return measuring.strum() * 4
    line = measuring.plucks(BASS_LINE, 0.25, -24)
    gain = 10 ** ((-24 - measuring.power(line)) / 20)
    return [gain * v for v in line]


# TRLC-LINKS: REQ-SND-804, REQ-SND-894
def settings(path, x):
    """{default or preset: output for x} of a sound."""
    with tempfile.TemporaryDirectory(prefix="snd-") as work:
        rig = measuring.Rig(path, Path(work))
        labels = [c.label for c in rig.sound.controls]
        return {name.removeprefix("preset:"): rig.play(x, **dict(zip(labels, row, strict=True)))
                for name, row in character.rows(rig.sound)}


# TRLC-LINKS: REQ-SND-804, REQ-SND-894
def usual(path):
    """[(names, setting, LUFS, peak)] of an amplifier or a cabinet in the usual chain."""
    amp, cab = USUAL["bass" if path.stem in BASSES else "guitar"]
    x = phrase("bass" if path.stem in BASSES else "guitar")
    if path.parent.name == "amp":
        names, first = (path.stem, cab), settings(path, x)
        out = through(sounds.LIB / f"cab/{cab}.dsp", [((setting,), y) for setting, y in first.items()])
        played = {setting: y for (setting, _), y in out}
    else:
        names, before = (amp, path.stem), settings(sounds.LIB / f"amp/{amp}.dsp", x)["default"]
        played = settings(path, before)
    return [(names, setting, loudness.loudness(y), measuring.peak(y)) for setting, y in played.items()]


# TRLC-LINKS: REQ-SND-804, REQ-SND-894
def usual_chains(paths=()):
    """usual() of every amplifier and cabinet under the paths, or of the library."""
    paths = [p for p in check.sources(paths or [sounds.LIB / "amp", sounds.LIB / "cab"])
             if p.parent.name in ("amp", "cab")]
    with cf.ThreadPoolExecutor(2) as pool:
        return [row for rows in pool.map(usual, paths) for row in rows]


# TRLC-LINKS: REQ-SND-804, REQ-SND-894
def uneven(rows):
    """Settings that are not as loud as the library or leave no room, of usual_chains()."""
    if not rows:
        yield "no chain was played"
    for names, setting, lufs, peak in rows:
        chain = " > ".join(names)
        if not abs(lufs - loudness.TARGET) <= (EVEN if setting == "default" else PRESETS_EVEN):
            yield f"{chain}, {setting}, plays at {lufs:.1f} LUFS"
        if not peak <= CLEAR:
            yield f"{chain}, {setting}, peaks at {peak:+.1f} dBFS"


# TRLC-LINKS: REQ-SND-894
def errors():
    """A figure that is not a number fails as well: every comparison with it is false."""
    chains = loudest()
    if not chains:
        return ["no chain was played"]
    return [f"{' > '.join(names)} peaks at {p:+.1f} dBFS" for p, names in chains if not p <= ROOM]


if __name__ == "__main__":
    played = usual_chains()
    for chain, preset, lufs, highest in sorted(played, key=lambda r: r[2]):
        print(f"{lufs:6.1f} LUFS, peak {highest:+6.1f} dBFS  {' > '.join(chain)}, {preset}")
    for highest, chain in loudest()[:20]:
        print(f"{highest:+6.1f} dBFS  {' > '.join(chain)}")
    wrong = [*uneven(played), *errors()]
    print(*wrong, sep="\n")
    sys.exit(bool(wrong))
