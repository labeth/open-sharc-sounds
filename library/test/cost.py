# SPDX-License-Identifier: GPL-3.0-or-later
# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
"""What a sound costs on the unit: state by memory, cycles per block, code size.

Cycles and code are those of the built module, from `soundc build` on the simulated DSP."""
import math
import re
import tomllib

import sounds

INTERNAL = 4096  # words a node may keep inside; soundc moves the largest arrays out
ONE_PERCENT = 3000  # cycles per 32-sample block
# Percent of one DSP per instance, by class, and for the other effects. Drives and amplifiers have the time to
# run at four times the sample rate, which keeps folded overtones out of high notes (REQ-SND-891): the dearest
# drive, amplifier and cabinet with a compressor and an equaliser take 48 % of one DSP together, of 70 that it
# has. An instrument is measured with all its voices and has a limit only if it declares one.
BUDGET = {"drive": 12, "amp": 22, "cab": 6, "modulation": 6, "delay": 6, "reverb": 22, "pitch": 15,
          **dict.fromkeys(sounds.INSTRUMENTS, 100)}
OTHER = 4
CODE_LIMIT = 3000
AMP_CODE = 5000  # three to five stages at the higher rate; the engine takes 8192 of a module in a chain
MODULE_CODE = tomllib.loads((sounds.ABI / "limits.toml").read_text())["module"]["normal_code"]
FIELD = re.compile(r"^\s*(?:int|float|FAUSTFLOAT)\s+(\w+)((?:\[\d+\])*);", re.M)
TABLE = re.compile(r"^static (?:const )?(?:int|float) (\w+)((?:\[\d+\])+)", re.M)


# TRLC-LINKS: REQ-SND-812
def sizes(pattern, code):
    """[(name, words)] of the declarations the pattern matches."""
    return [(m[1], math.prod(map(int, re.findall(r"\d+", m[2])))) for m in pattern.finditer(code)]


# TRLC-LINKS: REQ-SND-812
def state(code):
    """Words of internal state, external state and tables of Faust's C, by soundc's rule."""
    body = re.search(r"typedef struct \{((?:(?!typedef struct)[\s\S])*?)\} snd;", code)
    fields = sorted((n for _, n in sizes(FIELD, body[1])), reverse=True)
    inside = sum(fields)
    outside = 0
    for n in fields:
        if n < INTERNAL and inside <= INTERNAL:
            break
        inside -= n
        outside += n
    return inside, outside, sum(n for _, n in sizes(TABLE, code))


# TRLC-LINKS: REQ-SND-807
def measure(sound):
    """(cycles per block, instructions) of the module soundc builds, and which it can read back: the
    worst block while controls move."""
    module = sound.dir / "module.ohx"
    out = sounds.build(sound.path, module)
    sounds.must("soundc", [sounds.SOUNDC, "check", module])
    m = re.search(r" (\d+) cycles/block .*?code (\d+) instructions", out)
    if not m:
        raise sounds.BuildError(f"soundc: no figures in {out[-200:]!r}")
    return int(m[1]), int(m[2])


# TRLC-LINKS: REQ-SND-807
def code_limit(cls):
    return {**dict.fromkeys(sounds.INSTRUMENTS, MODULE_CODE), "amp": AMP_CODE}.get(cls, CODE_LIMIT)


# TRLC-LINKS: REQ-SND-807
def judge(cycles, code, sound):
    limit = sound.limits.get("cycles", BUDGET.get(sound.cls, OTHER))
    most = sound.limits.get("code", code_limit(sound.cls))
    err = []
    if cycles > limit * ONE_PERCENT:
        err.append(f"{cycles / ONE_PERCENT:.1f} % of a DSP (limit {limit:g})")
    if code > most:
        err.append(f"{code} instructions (limit {most:g})")
    return err
