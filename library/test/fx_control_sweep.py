#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
"""Is every control of every effect held by a test of its own? Plays each effect with one control that is
dead, and then with one that turns the wrong way, and runs the checks that set that control.

  python3 library/test/fx_control_sweep.py [SOUND ...]

The fault sits between the check and the sound, so nothing is built again, and what a check plays without
touching the control is played once. The default setting stays as it is under both faults: only a check that
turns the control can notice them. The test of the presets does not count, as it sees only that something
changed, and a check that stops with an exception has measured nothing."""
import collections
import concurrent.futures as cf
import hashlib
import sys
import tempfile
from pathlib import Path

import fx_frame_test
import fx_rig
import test_effects

COARSE = ("fx_preset_test.py", "fx_move_test.py")  # a difference, or a smooth way, is all they ask for


# TRLC-LINKS: REQ-SND-842
def dead(control, _):
    return control.init


# TRLC-LINKS: REQ-SND-842
def backwards(control, value):
    """The other end for each end; the default stays."""
    if value == control.init:
        return value
    if control.init in (control.lo, control.hi):
        return control.lo + control.hi - value
    end, other = (control.hi, control.lo) if value > control.init else (control.lo, control.hi)
    return control.init + (value - control.init) / (end - control.init) * (other - control.init)


FAULTS = {"dead": dead, "backwards": backwards}


class FaultyRig(fx_rig.Rig):
    """A Rig with one control that does not do what it is told, which remembers what it played."""

    # TRLC-LINKS: REQ-SND-842
    def __init__(self, path, work):
        super().__init__(path, work)
        self.label = self.fault = None
        self.turned = set()
        self.played = {}

    # TRLC-LINKS: REQ-SND-842
    def row(self, values):
        self.turned |= {label for label, value in values.items() if label in self.controls and value != self.controls[label].init}
        if self.label in values:
            values = {**values, self.label: self.fault(self.controls[self.label], values[self.label])}
        return super().row(values)

    # TRLC-LINKS: REQ-SND-842
    def play(self, x, moves=(), **values):
        moves, state, rows = list(moves), values, [tuple(self.row(values))]
        for at, change in moves:
            state = {**state, **change}
            rows += [at, tuple(self.row(state))]
        key = (hashlib.sha256(fx_rig.wav(x if isinstance(x[0], (list, tuple)) else [x])).digest(), *rows)
        if key not in self.played:
            self.played[key] = super().play(x, moves, **values)
        return self.played[key]


# TRLC-LINKS: REQ-SND-842
def fine_checks(name):
    """The checks of a sound that say what a control does."""
    tests = (t for t in test_effects.EVERY if Path(t.__file__).name not in COARSE)
    return [check for test in tests for check in test.TABLE.get(name, [])]


# TRLC-LINKS: REQ-SND-842
def users(rig, checks):
    """{control: the checks that turn it}, from a run without a fault, and what fails then already."""
    found, failing = collections.defaultdict(list), []
    for check in checks:
        rig.turned = set()
        failing += [text for ok, text in fx_rig.outcome(check, rig) if not ok]
        for label in rig.turned:
            found[label].append(check)
    return found, failing


# TRLC-LINKS: REQ-SND-842
def notices(rig, checks):
    return any(not ok and not fx_rig.CRASHED.search(text) for check in checks for ok, text in fx_rig.outcome(check, rig))


# TRLC-LINKS: REQ-SND-842
def sweep(name):
    """[(control, fault, whether a check notices it)] of a sound."""
    with tempfile.TemporaryDirectory(prefix="fx-sweep-") as work:
        rig = FaultyRig(fx_rig.source(name), work)
        found, failing = users(rig, fine_checks(name))
        if failing:
            return [(failing[0], "without a fault", False)]
        rows = []
        for label in rig.controls:
            for fault, change in FAULTS.items():
                rig.label, rig.fault = label, change
                rows.append((label, fault, notices(rig, found[label])))
        return rows


# TRLC-LINKS: REQ-SND-842
def told(name, rows):
    """Prints the faults of a sound that no check notices; how many of them are noticed."""
    missed = [f"THROUGH {name}: {label} {fault}" for label, fault, noticed in rows if not noticed]
    print("\n".join([*missed, f"{name}: {len(rows) - len(missed)} of {len(rows)}"]), flush=True)
    return len(rows) - len(missed)


# TRLC-LINKS: REQ-SND-842
def main(argv):
    names = [n for n in fx_frame_test.TABLE if not argv or Path(n).name in argv]
    total = noticed = 0
    with cf.ProcessPoolExecutor(3) as pool:
        for name, rows in zip(names, pool.map(sweep, names), strict=True):
            total += len(rows)
            noticed += told(name, rows)
    print(f"{noticed} of {total} faults in the controls of {len(names)} sounds noticed")
    return int(noticed < total or not total)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
