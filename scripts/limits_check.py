#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
# ENGMODEL-OWNER-UNIT: FU-SND-POLICY
"""Compares the limits that tests hold with the numbers of the requirements (REQ-SND-081).

  python3 scripts/limits_check.py [ROOT]     exit 1 and one line for each difference

A requirement states its limits in its verificationCriteria, in one sentence for each source:

  Limits in library/test/cost.py: BUDGET drive 12, amp 22; CODE_LIMIT 3000.
  Limits of single sounds: modulation/stage_phaser cycles 9; cab/radio level -34 to -20.

The first form names a constant of a Python file, or of a table of numbers by its keys; a table must be
the same in both places, without a key more or less. The second names the limits that a sound sets for
itself with `declare helix_test`; every number there must stand in a requirement.

A sound that plans its work with `#define CYCLES` has to plan with the cycles that
crates/soundpack/abi/limits.toml gives a sound of its size and class."""
import ast
import contextlib
import importlib.util
import re
import sys
import tomllib
from pathlib import Path

NUMBER = r"-?\d+(?:\.\d+)?"
VALUE = re.compile(rf"^(?:([A-Za-z][\w/]*) )?({NUMBER})(?: to ({NUMBER}))?$")
SENTENCE = re.compile(r"Limits (?:in (\S+\.py)|of (single sounds)): (.+?)\.(?= |$)")
BEGUN = re.compile(r"\bLimits (?:in \S+\.py|of single sounds)\b")
OVERRIDE = re.compile(r'declare helix_test "([^"]*)"')
SIZE = re.compile(r'declare helix_size "(?:large|unit)"')
PLANNED = re.compile(r"^\s*#\s*define\s+CYCLES\s+(\d+)", re.M)
ABI = "crates/soundpack/abi/limits.toml"
SOUNDS = "single sounds"


# TRLC-LINKS: REQ-SND-081
def value(words):
    """(name or None, number or pair) of `drive 12`, `drive -26 to -18` or `3000`."""
    m = VALUE.match(words.strip())
    if not m:
        raise ValueError(f"no limit in {words!r}")
    low, high = float(m[2]), m[3]
    return m[1], low if high is None else (low, float(high))


# TRLC-LINKS: REQ-SND-081
def table(entry):
    """(name, limit or {key: limit}) of one entry: `CODE_LIMIT 3000` or `BUDGET drive 12, amp 22`."""
    name, _, rest = entry.strip().partition(" ")
    found = [value(words) for words in rest.split(",")]
    keys = [key for key, _ in found]
    if keys == [None]:
        return name, found[0][1]
    if None in keys or len(set(keys)) < len(keys):
        raise ValueError(f"neither one limit nor a table of them (names are parted by ;) in {entry.strip()!r}")
    return name, dict(found)


# TRLC-LINKS: REQ-SND-081
def merge(limits, name, limit):
    """Adds a limit; the keys of one table may stand in several requirements, each with one number."""
    before = limits.setdefault(name, limit)
    if isinstance(before, dict) and isinstance(limit, dict):
        limits[name] = {**before, **limit}
        before = {key: number for key, number in before.items() if key in limit}
        limit = {key: limit[key] for key in before}
    if before != limit:
        raise ValueError(f"{name} is stated twice: {before} and {limit}")


# TRLC-LINKS: REQ-SND-081
def stated(root):
    """{source: {name: limit or table}} of all requirements; a source is a file, or SOUNDS."""
    out = {}
    models = sorted((root / "model").glob("requirements*.yml"))
    text = " ".join(" ".join(path.read_text().split()) for path in models)
    sentences = SENTENCE.findall(text)
    if len(sentences) != len(BEGUN.findall(text)) or not sentences:
        raise ValueError(f"{len(BEGUN.findall(text))} sentences begin with limits, {len(sentences)} can be read")
    for file, sounds, entries in sentences:
        for name, limit in map(table, entries.split(";")):
            merge(out.setdefault(file or sounds, {}), name, limit)
    return out


# TRLC-LINKS: REQ-SND-081
def plain(limit):
    """A limit of a test as the model writes it: floats, pairs, tables of them."""
    if isinstance(limit, dict):
        return {k: plain(v) for k, v in limit.items()}
    return tuple(map(float, limit)) if isinstance(limit, tuple) else float(limit)


# TRLC-LINKS: REQ-SND-081
def assigned(node):
    """[(name, value)] of an assignment to one name, or to as many names as there are values."""
    target = node.targets[0]
    values = ast.literal_eval(node.value)
    if isinstance(target, ast.Tuple):
        return zip((name.id for name in target.elts), values, strict=True)
    return [(target.id, values)]


# TRLC-LINKS: REQ-SND-081
def literals(path):
    """{name: value} of the constants of a Python file that are plain numbers, pairs or tables of them."""
    out = {}
    for node in ast.parse(path.read_text()).body:
        if isinstance(node, ast.Assign):
            with contextlib.suppress(AttributeError, TypeError, ValueError):
                out.update(assigned(node))
    return out


# TRLC-LINKS: REQ-SND-081
def run(path):
    """The names that a Python file defines when it runs, with the files beside it to import from."""
    spec = importlib.util.spec_from_file_location(f"limits_of_{path.stem}", path)
    module = importlib.util.module_from_spec(spec)
    sys.path.insert(0, str(path.parent))
    try:
        spec.loader.exec_module(module)
    finally:
        sys.path.remove(str(path.parent))
    return vars(module)


# TRLC-LINKS: REQ-SND-081
def constants(path, names):
    """The constants of a Python file; it runs only for those that it computes, because it may need numpy."""
    found = literals(path)
    return found if names <= found.keys() else run(path)


# TRLC-LINKS: REQ-SND-081
def own_limits(text):
    """{key: limit} of the numbers in the `helix_test` line of a sound."""
    found = OVERRIDE.search(text)
    pairs = (kv.partition("=") for kv in found[1].split(",")) if found else ()
    return {k.strip(): value(v.replace(":", " to "))[1] for k, _, v in pairs if v}


# TRLC-LINKS: REQ-SND-081
def single_sounds(library):
    """{class/name: {key: limit}} of the sounds that set limits for themselves."""
    files = (p for p in sorted(library.glob("*/*")) if p.suffix in (".dsp", ".c"))
    limits = {f"{p.parent.name}/{p.stem}": own_limits(p.read_text()) for p in files}
    return {name: own for name, own in limits.items() if own}


# TRLC-LINKS: REQ-SND-081
def compare(what, model, test):
    """The differences between a limit of the model and the one of the test."""
    if not (isinstance(model, dict) and isinstance(test, dict)):
        if model != test:
            yield f"{what}: the model says {model}, the test {test}"
        return
    for key in sorted(model.keys() | test.keys()):
        yield from compare(f"{what} {key}", model.get(key, "nothing"), test.get(key, "nothing"))


# TRLC-LINKS: REQ-SND-081
def room(path, text, module):
    """The cycles that a module of the sound's size and class may take."""
    if SIZE.search(text):  # large or unit: alone on its DSP
        return module["large_cycles"]
    return module["kit_cycles" if path.parent.name == "drums" else "normal_cycles"]


# TRLC-LINKS: REQ-SND-081
def plans(root):
    """The differences between the cycles that sounds plan with and those that they may take."""
    module = tomllib.loads((root / ABI).read_text())["module"]
    texts = {path: path.read_text() for path in sorted((root / "library").glob("*/*.c"))}
    planned = ((path, int(cycles), room(path, text, module))
               for path, text in texts.items() for cycles in PLANNED.findall(text))
    return [f"{path.relative_to(root)} plans with {cycles} cycles, {ABI} gives it {most}"
            for path, cycles, most in planned if cycles != most]


# TRLC-LINKS: REQ-SND-081
def differences(root):
    """One line for each limit that is not the same in the model and in the tests."""
    model = stated(root)
    sounds = model.pop(SOUNDS, {})
    yield from compare(SOUNDS, sounds, single_sounds(root / "library"))
    for file, limits in model.items():
        names = constants(root / file, limits.keys())
        test = {name: plain(names[name]) for name in limits if name in names}
        yield from compare(file, limits, test)


# TRLC-LINKS: REQ-SND-081
def main(arguments):
    root = Path(arguments[0] if arguments else Path(__file__).parent.parent).resolve()
    found = [*differences(root), *plans(root)]
    for line in found:
        print(f"limits: {line}")
    return 1 if found else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
