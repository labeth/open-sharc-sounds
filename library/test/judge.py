# SPDX-License-Identifier: GPL-3.0-or-later
# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
"""Verdicts on the harness's measurements, one function per quality.

Each judge yields the errors of one setting. A setting is `named` when a user meets it as such: the
default and the presets. The others (minimum, maximum, random) must be safe, not beautiful."""

# dBFS RMS of the default setting; the guitar chord goes in at -24. A sound with a dry path is
# within 4 dB of that. An amplifier stays there too, and a drive little above it. A cabinet is lower: it brings
# the chain to the loudness of all other sounds, which chain.py measures as the ear hears it. The synth is the one
# that listens to a guitar; how loud instruments and kits are, library/test/inst/test_levels.py hears.
LEVEL = {"drive": (-26, -18), "amp": (-28, -20), "cab": (-31, -21), "synth": (-32, -9)}
OTHER_LEVEL = (-28, -20)
# dB off the harmonics of a 1.25 and a 4.2 kHz tone, under 20 kHz. Behind distortion the harmonics of the tone
# itself cover what lies 55 dB under them; the other classes add next to nothing and have nothing to cover it.
ALIAS = {"drive": (-55, -45), "amp": (-55, -45), **dict.fromkeys(("cab", "dynamics", "eq"), (-65, -60))}
SIGNALS = ("silence", "impulse", "sweep", "noise", "tail1", "tail2", "guitar")
PHASES = ("on", "rel1", "rel2", "retrig")
PEAK_NAMED, PEAK_ANY = 14.0, 40.0


# TRLC-LINKS: REQ-SND-801
def named(r):
    return r["name"].startswith(("default", "preset"))


# TRLC-LINKS: REQ-SND-801
def highest(r, limits):
    """The highest allowed peak under this setting, dBFS."""
    return limits.get("peak", PEAK_NAMED) if named(r) else PEAK_ANY


# TRLC-LINKS: REQ-SND-801
def safe(what, m, peak):
    """Finite samples and a bounded peak."""
    if m["bad"]:
        yield f"{what}: {m['bad']} samples not finite"
    if m["peak"] > peak:
        yield f"{what}: peak {m['peak']:.1f} dBFS"


# TRLC-LINKS: REQ-SND-802
def quiet(r, limits):
    if r["silence"]["peak"] > -70 and "silent" not in limits:
        yield f"{r['silence']['peak']:.0f} dBFS from silence"


# TRLC-LINKS: REQ-SND-801
def tail(r, limits):
    a, b = r["tail1"]["rms"], r["tail2"]["rms"]
    if b > a + 1 and b > -40:
        yield f"grows after the input stops ({b:.0f} dBFS)"
    if named(r) and b > limits.get("tail", -40):
        yield f"{b:.0f} dBFS left after noise"


# TRLC-LINKS: REQ-SND-803
def offset(r, limits):
    for k in ("noise", "guitar"):
        allowed = max(limits.get("dc", 0.01), 0.03 * 10 ** (r[k]["rms"] / 20))
        if abs(r[k]["dc"]) > allowed:
            yield f"{k}: DC {r[k]['dc']:.3f}"


# TRLC-LINKS: REQ-SND-804
def loudness(value, cls, limits):
    lo, hi = limits.get("level", LEVEL.get(cls, OTHER_LEVEL))
    if not lo <= value <= hi:
        yield f"level {value:.1f} dBFS outside {lo:g}..{hi:g}"


# TRLC-LINKS: REQ-SND-805
def aliasing(r, cls, limits):
    if cls not in ALIAS or not named(r) or "noalias" in limits:
        return
    bounds = (limits.get("alias", ALIAS[cls][0]), limits.get("alias4", ALIAS[cls][1]))
    for got, limit, tone in zip(r["alias"], bounds, ("1.25", "4.2"), strict=True):
        if got > limit:
            yield f"{got:.0f} dB off the harmonics of a {tone} kHz tone (limit {limit:g})"


# TRLC-LINKS: REQ-SND-801
def effect(r, cls, limits):
    """Errors of an effect under one setting."""
    for k in SIGNALS:
        yield from safe(k, r[k], highest(r, limits))
    yield from quiet(r, limits)
    yield from tail(r, limits)
    yield from offset(r, limits)
    yield from aliasing(r, cls, limits)
    if r["name"] == "default":
        yield from loudness(r["guitar"]["rms"], cls, limits)


# TRLC-LINKS: REQ-SND-816
def heard(what, e):
    """A note under a named setting sounds."""
    if e["on"]["peak"] < -50:
        yield f"{what}: no sound ({e['on']['peak']:.0f} dBFS)"


# TRLC-LINKS: REQ-SND-816
def ended(what, e, limits):
    """A note under a named setting ends after its key."""
    if e["rel2"]["peak"] > limits.get("release", -40):
        yield f"{what}: {e['rel2']['peak']:.0f} dBFS 2 s after note off"


# TRLC-LINKS: REQ-SND-816
def name_of(r, i):
    return f"note {r['notes'][i]['id'] or i}"


# TRLC-LINKS: REQ-SND-816
def note(r, i, limits):
    """Errors of one note (or drum) of an instrument, whatever the setting."""
    e, what = r["notes"][i], name_of(r, i)
    for k in PHASES:
        yield from safe(f"{what} {k}", e[k], highest(r, limits))
    if abs(e["on"]["dc"]) > limits.get("dc", 0.02):
        yield f"{what}: DC {e['on']['dc']:.3f}"
    if named(r):
        yield from heard(what, e)


# TRLC-LINKS: REQ-SND-816
def tuning(r, limits):
    if "nopitch" in limits:
        return
    for i, e in enumerate(r["notes"]):
        if abs(e["cents"]) > limits.get("cents", 15):
            yield f"note {i}: {e['cents']:+.0f} cents off"


# TRLC-LINKS: REQ-SND-816
def instrument(r, cls, limits):
    """Errors of an instrument under one setting."""
    yield from quiet(r, limits)
    for i in range(len(r["notes"])):
        yield from note(r, i, limits)
        if cls != "drums" and named(r):  # a drum has no key to let go: library/test/inst/test_kits.py hears it end
            yield from ended(name_of(r, i), r["notes"][i], limits)
    if r["name"] == "default" and cls != "drums":
        yield from tuning(r, limits)


# TRLC-LINKS: REQ-SND-801
def judge(results, cls, limits):
    """All errors, each with the name of its setting."""
    kind = instrument if "notes" in results[0] else effect
    return [f"{r['name']}: {e}" for r in results for e in kind(r, cls, limits)]
