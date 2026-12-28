#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
"""Automatic checks of the sound library (docs/sound-modules.md §4).

  python3 library/test/check.py [FILE.dsp|FILE.c|DIR ...]     default: the whole library
      --sharc          also cycles per block and code size on the simulated DSP (Faust sounds)
      --json OUT       all measurements as JSON
      --render DIR     a WAV of the default and of every preset, for listening
      --in FILE.wav    input of --render instead of the built-in phrase (a WAV made by --render)
      --random N       random settings per sound (default 6)
      -j N             sounds at a time (default 2)
      -v               levels, aliasing and response of every setting

A sound may override a limit, with the reason in a comment beside it:
  declare helix_test "level=-30:-8,dc=0.02,alias=-30";
Keys: level=LO:HI (dBFS RMS of the default setting, guitar or note), dc, alias and alias4 (dB, 1.25
and 4.2 kHz tone), peak (dBFS, default and presets), release (dBFS peak left 2 s after note off),
cents, tail (dBFS RMS left 2 s after noise; 9 to 13 s for delays and reverbs), cycles (percent of a
DSP), code (instructions), noalias, nopitch, silent (sound without input is intended)."""
import argparse
import concurrent.futures as cf
import functools
import json
import random
import re
import sys
import tempfile
from pathlib import Path

import cost
import judge
import lint
import sounds

DRIVEN = {"freq", "gain", "gate", "tempo"}  # set by the harness or by the transport
HEAD = (f"{'sound':32} {'% DSP':>5} {'code':>5} {'state':>5} {'ext':>6} {'table':>5} {'level':>6} "
        f"{'alias':>8} {'ctl':>3} {'pre':>3}")


# TRLC-LINKS: REQ-SND-801
def draw(c, rnd):
    """A random value of a control on its grid."""
    if c.choices:
        return rnd.choice(c.choices)[1]
    if c.kind == "checkbox":
        return float(rnd.randint(0, 1))
    step = c.step or (c.hi - c.lo) / 100
    return min(c.hi, c.lo + step * round(rnd.random() * (c.hi - c.lo) / step))


# TRLC-LINKS: REQ-SND-801
def value(c, setting, rnd):
    """The value of a control in a setting that is not a preset."""
    if c.label in DRIVEN or c.trigger:
        return c.init
    fixed = {"default": c.init, "min": c.lo, "max": c.hi}
    return fixed[setting] if setting in fixed else draw(c, rnd)


# TRLC-LINKS: REQ-SND-801
def settings(sound, presets, n):
    """Default, minimum, maximum, n random settings (the same on every run) and the presets."""
    rnd = random.Random(sound.path.stem)

    names = ["default", "min", "max", *(f"random{i}" for i in range(n))]
    out = [(name, [value(c, name, rnd) for c in sound.controls]) for name in names]
    return out + [("preset:" + re.sub(r"\s", "_", name)[:50], v) for name, v in presets]


# TRLC-LINKS: REQ-SND-801
def kind(sound):
    if sound.cls in sounds.INSTRUMENTS:
        return "inst"
    return "long" if sound.cls in ("delay", "reverb") else "fx"


# TRLC-LINKS: REQ-SND-821
def render(sound, table, args):
    out = Path(args.render)
    out.mkdir(parents=True, exist_ok=True)
    for row, (name, _) in enumerate(table):
        if name == "default" or name.startswith("preset:"):
            label = re.sub(r"[^A-Za-z0-9]+", "-", name.removeprefix("preset:"))
            sound.run(table, "render", str(row), args.input or "-",
                      out / f"{sound.path.stem}.{label}.wav")


# TRLC-LINKS: REQ-SND-801
def examine(sound, args, report):
    """Fills the report of one loaded sound."""
    err, report["warn"] = lint.check(sound)
    presets, faults = lint.presets(sound)
    table = settings(sound, presets, args.random)
    out = sound.run(table, "check", kind(sound))
    results = json.loads(re.sub(r"-?\b(nan|inf)\b", "999", out))
    report.update(results=results, controls=len(sound.controls), presets=len(presets))
    report.update(cls=sound.cls, limits=sound.limits, conventions=err, preset_faults=faults)
    report["err"] += err + faults + judge.judge(results, sound.cls, sound.limits)
    if args.render:
        render(sound, table, args)
    if sound.path.suffix == ".dsp":
        report["state"] = cost.state(sound.code)
    if args.sharc:
        report["cycles"], report["code"] = cost.measure(sound)
        report["err"] += cost.judge(report["cycles"], report["code"], sound)


# TRLC-LINKS: REQ-SND-800
def check(path, args):
    report = {"file": str(path), "err": [], "warn": []}
    with tempfile.TemporaryDirectory(prefix="snd-") as work:
        try:
            sound = sounds.load(path, work)
            report["module"] = sound.meta.get("helix_module")
            examine(sound, args, report)
        except sounds.BuildError as e:
            report["err"].append(str(e))
    return report


# TRLC-LINKS: REQ-SND-800
def level_of(result):
    if "notes" in result:
        return max(e["on"]["rms"] for e in result["notes"])
    return result["guitar"]["rms"]


# TRLC-LINKS: REQ-SND-800
def line(r):
    first = (r.get("results") or [None])[0]
    level = f"{level_of(first):6.1f}" if first else "     -"
    alias = "/".join(f"{x:.0f}" for x in (first or {}).get("alias", []))
    share = f"{r['cycles'] / cost.ONE_PERCENT:5.1f}" if "cycles" in r else "    -"
    inside, outside, tables = r.get("state", (0, 0, 0))
    name = "/".join(Path(r["file"]).with_suffix("").parts[-2:])
    return (f"{name:32} {share} {r.get('code', '-'):>5} {inside:5} {outside:6} {tables:5} {level} "
            f"{alias:>8} {r.get('controls', 0):3} {r.get('presets', 0):3} "
            f"{'FAIL' if r['err'] else 'ok'}")


# TRLC-LINKS: REQ-SND-800
def details(r):
    """One line per setting of an effect."""
    for q in r.get("results", []):
        if "resp" in q:
            g = q["guitar"]
            yield (f"    {q['name'][:28]:28} guitar {g['rms']:6.1f} pk {g['peak']:5.1f} noise "
                   f"{q['noise']['rms']:6.1f} alias {q['alias'][0]:.0f}/{q['alias'][1]:.0f} resp "
                   + " ".join(f"{x:.0f}" for x in q["resp"]))


# TRLC-LINKS: REQ-SND-800
def show(r, verbose):
    print(line(r), flush=True)
    for e in r["err"][:12]:
        print("    error:", e)
    if len(r["err"]) > 12:
        print(f"    ... {len(r['err']) - 12} more")
    for w in r["warn"]:
        print("    note: ", w)
    if verbose:
        print("\n".join(details(r)))


# What this harness, which plays audio through one module, cannot play; library/test/inst has their tests.
ELSEWHERE = {'declare helix_size "unit";': "a module in two parts",
             'declare helix_class "midi";': "a module that makes notes and no sound"}


# TRLC-LINKS: REQ-SND-800
def elsewhere(path):
    """Whether another test covers this module; says so."""
    text = path.read_text() if path.suffix == ".c" else ""
    why = [reason for line, reason in ELSEWHERE.items() if line in text]
    if why:
        print(f"{path.name}: {why[0]}, which library/test/inst plays", file=sys.stderr)
    return bool(why)


# TRLC-LINKS: REQ-SND-800
def sources(paths):
    """The sounds under the paths: .dsp files, and .c files with a .ui.json beside them. Those that only the tests play
    are no sounds of the library."""
    out = []
    for p in map(Path, paths or [f for f in sorted(sounds.LIB.iterdir()) if f.is_dir() and f.name != "test"]):
        out += sorted(p.rglob("*.dsp")) if p.is_dir() else [p]
        out += sorted(u.with_suffix("").with_suffix(".c") for u in p.rglob("*.ui.json"))
    return [p.resolve() for p in out if not elsewhere(p)]


# TRLC-LINKS: REQ-SND-800
def duplicate(seen, r):
    """Records the module name of a report; an error if another file has it."""
    name = r.get("module")
    if name and seen.setdefault(name, r["file"]) != r["file"]:
        r["err"].append(f"helix_module also used by {seen[name]}")


# TRLC-LINKS: REQ-SND-800
def arguments(argv):
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("paths", nargs="*")
    ap.add_argument("--sharc", action="store_true")
    ap.add_argument("--json")
    ap.add_argument("--render")
    ap.add_argument("--in", dest="input")
    ap.add_argument("--random", type=int, default=6)
    ap.add_argument("-j", type=int, default=2)
    ap.add_argument("-v", action="store_true")
    return ap.parse_args(argv)


# TRLC-LINKS: REQ-SND-800
def main(argv=None):
    args = arguments(argv)
    out, seen = [], {}
    print(HEAD)
    with cf.ThreadPoolExecutor(args.j) as pool:
        for r in pool.map(functools.partial(check, args=args), sources(args.paths)):
            duplicate(seen, r)
            show(r, args.v)
            out.append(r)
    if args.json:
        Path(args.json).write_text(json.dumps(out, indent=1))
    bad = sum(bool(r["err"]) for r in out)
    print(f"{len(out)} sounds, {bad} failing")
    return int(bad > 0)


if __name__ == "__main__":
    sys.exit(main())
