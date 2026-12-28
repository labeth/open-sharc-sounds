# SPDX-License-Identifier: GPL-3.0-or-later
# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
"""Loading and building library sounds: Faust sources and C modules (docs/sound-modules.md §4).

``load`` turns a source file into a Sound: metadata, controls in the order of the module's
parameters, and C code with Faust's interface under the class name ``snd``. ``Sound.run`` runs the
test harness (harness.c) built around that code. Both kinds of source look the same afterwards.

Tools: the environment variables FAUST, FAUST_SIR, FAUST_LIBS, SOUNDC (the module
builder, for costs) and SOUND_ABI (block.h), else the places below; and gcc."""
import json
import os
import re
import subprocess
from dataclasses import dataclass, field
from pathlib import Path

HERE = Path(__file__).resolve().parent
LIB = HERE.parent
WS = Path.home() / "ws"
SIR = WS / "open-sharc-toolchain/target/faust-sir/bin"
FAUST = os.environ.get("FAUST", str(SIR / "faust"))
FAUST_SIR = os.environ.get("FAUST_SIR", str(SIR / "faust-sir"))
FAUST_LIBS = os.environ.get("FAUST_LIBS", str(SIR.parent / "share/faust"))
SOUNDC = Path(os.environ.get("SOUNDC", str(LIB.parent / "target/release/soundc")))
ABI = Path(os.environ.get("SOUND_ABI", str(LIB.parent / "crates/soundpack/abi")))
# The sounds that soundc does not prove yet, by their paths in the repository.
UNPROVEN = {line for line in (LIB / "unproven.txt").read_text().splitlines() if not line.startswith("#")}
INSTRUMENTS = ("synth", "keys", "drums")
SATURATING = ("drive", "amp")


class BuildError(Exception):
    """A sound does not compile, or its harness does not run; the text says why."""


# TRLC-LINKS: REQ-SND-800
def run(cmd, **where):
    pipes = {"stdout": subprocess.PIPE, "stderr": subprocess.PIPE}
    # must() turns a failure into a BuildError
    return subprocess.run([str(c) for c in cmd], text=True, timeout=600, check=False, **{**pipes, **where})


# TRLC-LINKS: REQ-SND-800
def must(what, cmd, **where):
    """The output of a command (where: its cwd and env); BuildError with the end of its messages if it fails."""
    r = run(cmd, **where)
    if r.returncode:
        raise BuildError(f"{what}: {(r.stderr or r.stdout).strip()[-400:] or r.returncode}")
    return r.stdout


# TRLC-LINKS: REQ-SND-073
def build(source, module):
    """All that soundc says while it builds the module; one that is not proven yet is built as experimental."""
    env = {**os.environ, "FAUST": str(FAUST_SIR)}
    path = Path(source).resolve()
    known = path.is_relative_to(LIB.parent) and path.relative_to(LIB.parent).as_posix() in UNPROVEN
    return must("soundc", [SOUNDC, "build", path, "-o", module, *["--experimental"][:known]],
                env=env, stderr=subprocess.STDOUT)


@dataclass
class Control:
    label: str
    kind: str  # Faust's widget type
    lo: float
    hi: float
    init: float
    step: float
    meta: dict

    # TRLC-LINKS: REQ-SND-800
    @classmethod
    def of(cls, item):
        meta = {k: v for d in item.get("meta", []) for k, v in d.items()}
        num = [float(item.get(k, d)) for k, d in (("min", 0), ("max", 1), ("init", 0), ("step", 1))]
        return cls(item["label"], item["type"], *num, meta)

    @property
    # TRLC-LINKS: REQ-SND-800
    def switch(self):
        return self.kind in ("button", "checkbox")

    @property
    # TRLC-LINKS: REQ-SND-816
    def trigger(self):
        """A button, or any 0..1 control with [midi:key N] (a drum)."""
        return self.kind == "button" or self.meta.get("midi", "").startswith("key")

    @property
    # TRLC-LINKS: REQ-SND-800
    def choices(self):
        """[(name, value)] of a menu or radio control, None for another."""
        style = self.meta.get("style", "")
        if not style.startswith(("menu", "radio")):
            return None
        return [(a, float(b)) for a, b in re.findall(r"'([^']*)'\s*:\s*(-?[\d.]+)", style)]


@dataclass
class Sound:
    path: Path
    meta: dict
    inputs: int
    outputs: int
    controls: list
    meters: list
    code: str
    dir: Path
    limits: dict = field(default_factory=dict)
    linked: list = field(default_factory=list)  # C files beside the harness

    @property
    # TRLC-LINKS: REQ-SND-800
    def cls(self):
        return self.meta.get("helix_class", "")

    # TRLC-LINKS: REQ-SND-801
    def run(self, settings, *args):
        """Writes the settings [(name, values)], builds the harness if need be and runs it;
        returns its standard output."""
        rows = [("triggers", [int(c.trigger) for c in self.controls]), *settings]
        table = self.dir / "settings"
        table.write_text("".join(f"{n} {' '.join(f'{x:.9g}' for x in v)}\n" for n, v in rows))
        exe = self.dir / "harness"
        if not exe.exists():
            must("gcc", ["gcc", "-O2", "-w", "-march=x86-64-v2", "-ffp-contract=off", "-I", HERE, "-I", LIB / "lib",
                         "-I", ABI,
                         f"-DDSP_C=\"{self.dir / 'snd.c'}\"", HERE / "harness.c", *self.linked,
                         "-o", exe, "-lm"])
        return must("harness", [exe, args[0], table, *args[1:]])

    # TRLC-LINKS: REQ-SND-801
    def measured(self, settings, what):
        """What a mode of the harness with its own signals measures under each setting."""
        return json.loads(self.run(settings, what))


# TRLC-LINKS: REQ-SND-800
def includes(path):
    """Include flags for Faust, which looks in the last directory first: the library of the file's own worktree goes
    before the one of these tests."""
    return ["-I", LIB / "lib", "-I", path.parent.parent / "lib", "-I", path.parent]


# TRLC-LINKS: REQ-SND-800
def walk(items):
    """The widgets of a Faust UI tree, in order."""
    for i in items:
        if "items" in i:
            yield from walk(i["items"])
        else:
            yield i


# TRLC-LINKS: REQ-SND-800
def split_widgets(ui):
    widgets = list(walk(ui))
    meters = [i for i in widgets if i["type"].endswith("bargraph")]
    return [Control.of(i) for i in widgets if i not in meters], [m["label"] for m in meters]


# TRLC-LINKS: REQ-SND-800
def overrides(meta):
    """The limits a sound sets for itself with `declare helix_test`."""
    out = {}
    for kv in filter(None, meta.get("helix_test", "").replace(" ", "").split(",")):
        k, _, v = kv.partition("=")
        out[k] = tuple(map(float, v.split(":"))) if ":" in v else float(v or 1)
    return out


# TRLC-LINKS: REQ-SND-800
def load_faust(path, work):
    must("faust", [FAUST, "-lang", "c", "-single", "-cn", "snd", "-json", *includes(path), "-I",
                   FAUST_LIBS, "-O", work, "-o", "snd.c", path])
    js = json.loads(next(work.glob("*.json")).read_text())
    meta = {}
    for d in js["meta"]:
        for k, v in d.items():
            meta.setdefault(k, v)
    controls, meters = split_widgets(js["ui"])
    return Sound(path, meta, int(js["inputs"]), int(js["outputs"]), controls, meters,
                 (work / "snd.c").read_text(), work)


# TRLC-LINKS: REQ-SND-813
def load_c(path, work):
    """A C module behind Faust's interface, which cmodule.h gives it, linked beside the harness."""
    text = path.read_text()
    meta = dict(re.findall(r'declare (\w+) "([^"]*)";', text))
    controls, meters = split_widgets(json.loads(path.with_suffix(".ui.json").read_text())["ui"])
    zones = "\n".join(f'    ui->addNumEntry(ui->uiInterface, "{c.label}", &d->v[{i}], {c.init}f, '
                      f"{c.lo}f, {c.hi}f, {c.step}f);" for i, c in enumerate(controls))
    drums = " ".join(f"{c.meta['midi'].split()[1]}," for c in controls if c.trigger)
    code = (f'#define DRUM_KEYS {drums}\n#include "cmodule.h"\n'
            f"void buildUserInterfacesnd(snd *d, UIGlue *ui)\n{{\n{zones}\n}}\n")
    (work / "snd.c").write_text(code)
    parts = [LIB / "lib" / name for name in re.findall(r'#include "([\w-]+\.h)"', text)]
    whole = text + "".join(p.read_text() for p in parts if p.exists())
    ports = dict(re.findall(r"\.(n_in|n_out) = (\d+)", whole))  # C leaves what is not named at 0
    return Sound(path, meta, int(ports.get("n_in", 0)), int(ports.get("n_out", 0)), controls,
                 meters, code, work, linked=[path])


# TRLC-LINKS: REQ-SND-800
def load(path, work):
    """The Sound of a .dsp or .c file, built in the directory work, which holds one sound: run() keeps its harness."""
    path = Path(path).resolve()
    if (Path(work) / "snd.c").exists():
        raise BuildError(f"{path.name}: {work} holds another sound")
    sound = (load_c if path.suffix == ".c" else load_faust)(path, Path(work))
    sound.limits = overrides(sound.meta)
    return sound
