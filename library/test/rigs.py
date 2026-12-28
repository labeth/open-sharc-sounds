#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
"""The rigs of library/rigs: whole presets for guitar and bass, ready to play.

  python3 library/test/rigs.py [NAME...]             prints how loud every snapshot is, and what is wrong
  python3 library/test/rigs.py --export DIR [NAME...]  writes them as the unit reads them (preset-format.md §5)

A rig names its sounds and their controls as the player sees them, so that it stays right when a control gets
another number. Footswitches 1 to 5 choose its snapshots and 7 to 11 are its `switches`; 6 and 12 are the unit's
own. A snapshot says what is `off` and what is `set` differently from `chain`, and by how much it is meant to be
`louder` than the others. `plays` is the phrase that it is for."""

import functools
import json
import math
import sys
import tempfile
from concurrent import futures as cf
from pathlib import Path

import chain
import loudness
import rig as measuring
import sounds

HOME = sounds.LIB / "rigs"
NAME, BLOCKS, ROW, SOUNDS = 24, 12, 5, "org.openhelix."
EVEN, PEAK = 2, -1  # dB from the loudness meant, dBFS
LOUDER = 4  # dB that a lead may be louder at most
ACTIONS = {"block", "tap", "tuner", "preset_up", "preset_down", "play"}  # of the unit; the other ones need numbers
QUARTER = 0.25
LINE = (220, 261.63, 293.66, 329.63, 392, 329.63, 440, 392, 329.63, 293.66, 261.63, 220)
SINGLE = -30  # dBFS RMS: one string is 6 dB softer than the chord of six


# TRLC-LINKS: REQ-SND-094
def line():
    """Single notes of a solo."""
    x = measuring.plucks(LINE, 2 * QUARTER, SINGLE)
    gain = 10 ** ((SINGLE - measuring.power(x)) / 20)
    return [gain * v for v in x]


@functools.cache
# TRLC-LINKS: REQ-SND-094
def phrases():
    """What is played, by the word in `plays`."""
    return {"chords": chain.phrase("guitar"), "line": line(), "bass": chain.phrase("bass")}


# TRLC-LINKS: REQ-SND-093
def source(name):
    """The file of a sound by its class and name, "amp/chime"."""
    found = [p for p in (sounds.LIB / f"{name}.dsp", sounds.LIB / f"{name}.c") if p.exists()]
    if not found:
        raise KeyError(f"there is no sound {name}")
    return found[0]


class Rigs:
    """The sounds of the rigs, each built once, in the directory work."""

    # TRLC-LINKS: REQ-SND-094
    def __init__(self, work):
        self.work, self.built, self.phrases = Path(work), {}, phrases()

    # TRLC-LINKS: REQ-SND-094
    def sound(self, name):
        """The Rig of a sound by its class and name, "amp/chime"."""
        if name not in self.built:
            place = self.work / name.replace("/", "-")
            place.mkdir()
            self.built[name] = measuring.Rig(source(name), place)
        return self.built[name]

    # TRLC-LINKS: REQ-SND-094
    def through(self, name, channels, values):
        """Both sides of a sound; one that has a single input plays the mean of the two, as on the unit."""
        rig = self.sound(name)
        if rig.sound.inputs == 1 and len(channels) == 2:
            channels = [[(a + b) / 2 for a, b in zip(*channels, strict=True)]]
        elif rig.sound.inputs == 2 and len(channels) == 1:
            channels = channels * 2
        y = rig.run("render", channels, values)
        return [y[k::rig.sound.outputs] for k in range(rig.sound.outputs)]

    # TRLC-LINKS: REQ-SND-094
    def play(self, rig, snapshot, x):
        """What comes out of a snapshot for x, one or two channels."""
        channels = [x]
        for step in rig["chain"]:
            if step["sound"] not in snapshot.get("off", ()):
                channels = self.through(step["sound"], channels, setting(rig, step, snapshot))
        return channels


# TRLC-LINKS: REQ-SND-094
def setting(rig, step, snapshot):
    """The controls of a sound that are not at their defaults, in a snapshot; the tempo is the rig's."""
    values = {**step.get("set", {}), **snapshot.get("set", {}).get(step["sound"], {})}
    return {**values, "tempo": rig["tempo"]} if "Sync" in values else values


# TRLC-LINKS: REQ-SND-094
def load(names=()):
    """{name: rig} of the files, or of those named."""
    files = [HOME / f"{n}.json" for n in names] or sorted(HOME.glob("*.json"))
    return {p.stem: json.loads(p.read_text()) for p in files}


# TRLC-LINKS: REQ-SND-093
def places(rig):
    """[(what, sound, controls)] of all that names a sound of the rig."""
    for step in rig["chain"]:
        yield "chain", step["sound"], step.get("set", {})
    for s in rig["snapshots"]:
        yield from ((s["name"], sound, {}) for sound in s.get("off", ()))
        yield from ((s["name"], sound, values) for sound, values in s.get("set", {}).items())
    yield from ((s["about"], s["sound"], {}) for s in rig["switches"] if s["do"] == "block")
    pedal = rig["pedal"]
    yield from (("pedal", pedal["sound"], {pedal["control"]: pedal[end]}) for end in ("heel", "toe"))


# TRLC-LINKS: REQ-SND-093
def refused(controls, values):
    """What a sound with these controls has no place for."""
    for label, value in values.items():
        control = controls.get(label)
        if control is None:
            yield f"has no control {label}"
        elif value not in dict(control.choices or ()) if isinstance(value, str) else not control.lo <= value <= control.hi:
            yield f"{label} cannot be {value}"


# TRLC-LINKS: REQ-SND-093
def misnamed(rig, library):
    """Sounds and controls that are not there, and values that a control does not have."""
    chosen = {step["sound"] for step in rig["chain"]}
    for what, sound, values in places(rig):
        faults = refused(library.sound(sound).controls, values) if sound in chosen else ["is not in the chain"]
        yield from (f"{what}: {sound} {fault}" for fault in faults)


# TRLC-LINKS: REQ-SND-093
def too_many(rig):
    """What the unit has no room for."""
    chosen = [step["sound"] for step in rig["chain"]]
    counts = {"sounds": (len(chosen), 1, BLOCKS), "snapshots": (len(rig["snapshots"]), 2, ROW),
              "switches": (len(rig["switches"]), 1, ROW), "sounds of one kind": (len(chosen) - len(set(chosen)), 0, 0)}
    yield from (f"{n} {what}, not {lo} to {hi}" for what, (n, lo, hi) in counts.items() if not lo <= n <= hi)
    names = [rig["name"], *(s["name"] for s in rig["snapshots"])]
    yield from (f"a switch cannot do {s['do']}" for s in rig["switches"] if s["do"] not in ACTIONS)
    yield from (f"{s['name']} is {s['louder']} dB louder, at most {LOUDER}" for s in rig["snapshots"]
                if not 0 <= s.get("louder", 0) <= LOUDER)
    yield from (f"the name {n!r} is longer than {NAME}" for n in names if len(n) > NAME)


# TRLC-LINKS: REQ-SND-093
def unexplained(rig):
    """What a player finds under a foot without being told what it is for."""
    parts = [("the rig", rig), ("the pedal", rig["pedal"]), *((s["name"], s) for s in rig["snapshots"]),
             *((f"switch {k + ROW + 2}", s) for k, s in enumerate(rig["switches"]))]
    yield from (f"{name} is not explained by a sentence" for name, p in parts if not p.get("about", "").endswith("."))
    if rig["snapshots"][0].get("set"):
        yield "the first snapshot is not the chain as it stands"


# TRLC-LINKS: REQ-SND-093
def untied(rig):
    """A switch to tap the tempo in a rig where nothing follows it: a sound does if its Sync names a note."""
    follows = any("Sync" in step.get("set", {}) for step in rig["chain"])
    if not follows and any(s["do"] == "tap" for s in rig["switches"]):
        yield "no sound follows the tempo that is tapped"


# TRLC-LINKS: REQ-SND-093
def faults(rig, library):
    """What is wrong with a rig before it is played."""
    return [*too_many(rig), *unexplained(rig), *untied(rig), *misnamed(rig, library)]


# TRLC-LINKS: REQ-SND-094
def measured(rig, library):
    """[(snapshot, LUFS, peak in dBFS)]. The peak is also that of a chord in a snapshot for single notes: it is
    set louder, and nobody takes the foot off it in time."""
    for s in rig["snapshots"]:
        plays = s.get("plays", rig["plays"])
        out = library.play(rig, s, library.phrases[plays])
        hard = library.play(rig, s, measuring.strum()) if plays == "line" else []
        yield s, loudness.loudness(out[0] if len(out) == 1 else out), max(map(measuring.peak, [*out, *hard]))


# TRLC-LINKS: REQ-SND-094
def uneven(rows):
    """Snapshots that are louder or softer than they are meant to be, or leave no room."""
    for s, lufs, peak in rows:
        want = loudness.TARGET + s.get("louder", 0)
        if not abs(lufs - want) <= EVEN:
            yield f"{s['name']} plays at {lufs:.1f} LUFS, not {want:.1f}"
        if not peak <= PEAK:
            yield f"{s['name']} peaks at {peak:+.1f} dBFS"


# TRLC-LINKS: REQ-SND-093, REQ-SND-094
def examine(name, rig):
    """(what was measured, what is wrong) of a rig."""
    with tempfile.TemporaryDirectory(prefix="snd-") as work:
        library = Rigs(work)
        wrong = faults(rig, library)
        rows = [] if wrong else list(measured(rig, library))
        return name, rows, [f"{name}: {e}" for e in (*wrong, *uneven(rows))]


# TRLC-LINKS: REQ-SND-093
def position(control, value):
    """Where a value is on its control, 0 to 1, as the unit turns it."""
    lo, hi = control.lo, control.hi
    if control.meta.get("scale") == "log" and lo > 0:
        return math.log(value / lo) / math.log(hi / lo)
    return (value - lo) / (hi - lo)


class Writer:
    """One rig in the form of the unit, where sounds and controls are numbers."""

    # TRLC-LINKS: REQ-SND-093
    def __init__(self, rig, library):
        self.rig, self.library = rig, library
        self.order = [step["sound"] for step in rig["chain"]]

    # TRLC-LINKS: REQ-SND-093
    def at(self, sound):
        return ["guitar", self.order.index(sound)]

    # TRLC-LINKS: REQ-SND-093
    def number(self, sound, label):
        return list(self.library.sound(sound).controls).index(label)

    # TRLC-LINKS: REQ-SND-093
    def block(self, step):
        rig = self.library.sound(step["sound"])
        values = rig.setting(step.get("set", {}))
        hidden = [None if c.label == "tempo" else v for c, v in zip(rig.sound.controls, values, strict=True)]
        return {"module": SOUNDS + step["sound"].replace("/", "."), "version": rig.sound.meta["version"],
                "on": step["sound"] not in self.rig["snapshots"][0].get("off", ()), "values": hidden}

    # TRLC-LINKS: REQ-SND-093
    def snapshot(self, s):
        values = [[*self.at(sound), self.number(sound, label), self.library.sound(sound).setting({label: v})
                   [self.number(sound, label)]]
                  for sound, change in s.get("set", {}).items() for label, v in change.items()]
        return {"name": s["name"], "on": [self.at(n) for n in self.order if n not in s.get("off", ())],
                "tempo": 0, "values": values}

    # TRLC-LINKS: REQ-SND-093
    def switches(self):
        """All twelve: the snapshots, and in the second row the rig's own."""
        first = [{"do": "snapshot", "n": k} for k in range(len(self.rig["snapshots"]))]
        second = [{"do": "block", "at": self.at(s["sound"])} if s["do"] == "block" else {"do": s["do"]}
                  for s in self.rig["switches"]]
        return [s for row in (first, second) for s in row + [{"do": "none"}] * (ROW + 1 - len(row))]

    # TRLC-LINKS: REQ-SND-093
    def pedal(self):
        p = self.rig["pedal"]
        control = self.library.sound(p["sound"]).controls[p["control"]]
        ends = {end: round(position(control, p[end]), 4) for end in ("heel", "toe")}
        return {"do": "param", "at": self.at(p["sound"]), "param": self.number(p["sound"], p["control"]), **ends}

    # TRLC-LINKS: REQ-SND-093
    def preset(self):
        blocks = [self.block(step) for step in self.rig["chain"]]
        return {"v": 1, "name": self.rig["name"], "tempo": self.rig["tempo"], "snapshot": 0,
                "parts": {"guitar": {"level": 0, "pan": 0, "mute": False, "blocks": blocks}},
                "snapshots": [self.snapshot(s) for s in self.rig["snapshots"]],
                "footswitches": self.switches(), "pedals": [self.pedal()]}


# TRLC-LINKS: REQ-SND-093
def export(rigs, place):
    """Writes the rigs as presets of the unit."""
    place.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="snd-") as work:
        library = Rigs(work)
        for name, rig in rigs.items():
            (place / f"{name}.json").write_text(json.dumps(Writer(rig, library).preset(), ensure_ascii=False) + "\n")


# TRLC-LINKS: REQ-SND-094
def examined(rigs):
    """examine() of all of them, two at a time."""
    with cf.ProcessPoolExecutor(3) as pool:
        return list(pool.map(examine, rigs, rigs.values()))


if __name__ == "__main__":
    if sys.argv[1:2] == ["--export"]:
        export(load(sys.argv[3:]), Path(sys.argv[2]))
        sys.exit()
    results = examined(load(sys.argv[1:]))
    for title, table, _ in results:
        for shot, level, top in table:
            print(f"{title:20} {shot['name']:16} {level:6.1f} LUFS, peak {top:+6.1f} dBFS")
    faults = [e for _, _, errors in results for e in errors] if results else ["there are no rigs"]
    print(*faults, sep="\n")
    sys.exit(bool(faults))
