# SPDX-License-Identifier: GPL-3.0-or-later
# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
"""A sound in C says its controls twice: in its file for the studio and the unit's screen, SOUND.ui.json, and in the
table `params` by which the engine limits and starts them. Both must say the same."""
import json
import subprocess
import tempfile
import unittest
from pathlib import Path

import sounds

PRINT = """#include <stdio.h>
#include "%s"
int main(void)
{
    for (unsigned i = 0; i < sizeof params / sizeof *params; i++)
        printf("%%.9g %%.9g %%.9g\\n", params[i].min, params[i].max, params[i].def);
    return 0;
}
"""
MANY = 7  # sounds with a table: with fewer the search has missed some


# TRLC-LINKS: REQ-SND-855
def tabled():
    """The sounds in C that have a table of their controls."""
    return sorted(p for p in sounds.LIB.glob("*/*.c") if p.parent != sounds.HERE and "blk_param params[" in p.read_text())


# TRLC-LINKS: REQ-SND-855
def table(path):
    """[(lowest, highest, first value)] of the table of a sound, as the compiler reads it."""
    with tempfile.TemporaryDirectory(prefix="snd-") as work:
        source, program = Path(work) / "print.c", Path(work) / "print"
        source.write_text(PRINT % path)
        # only the table is read, so nobody has to provide the engine that the sound calls
        sounds.must("gcc", ["gcc", "-w", "-I", sounds.LIB / "lib", "-I", sounds.ABI, "-Wl,--unresolved-symbols=ignore-all",
                            source, "-o", program, "-lm"])
        done = subprocess.run([program], capture_output=True, text=True, check=True)
    return [tuple(map(float, line.split())) for line in done.stdout.splitlines()]


# TRLC-LINKS: REQ-SND-855
def placed(item):
    """The controls of a user interface in their order, without the groups around them and without meters."""
    if "items" in item:
        return [control for part in item["items"] for control in placed(part)]
    return [item] if "init" in item or item["type"] in ("checkbox", "button") else []


# TRLC-LINKS: REQ-SND-855
def shown(path):
    """[(label, (lowest, highest, first value))] of the user interface of a sound."""
    ui = json.loads(path.with_suffix(".ui.json").read_text())
    found = [control for item in ui["ui"] for control in placed(item)]
    return [(c["label"], tuple(float(f"{float(c.get(k, v)):.9g}") for k, v in (("min", 0), ("max", 1), ("init", 0)))) for c in found]


# TRLC-LINKS: REQ-SND-855
def unlike(shows, holds):
    """What the two say differently, a line for each."""
    if len(shows) != len(holds):
        return [f"{len(shows)} controls are shown and {len(holds)} are in the table"]
    return [f"{label}: {want} is shown, the table has {got}" for (label, want), got in zip(shows, holds, strict=True)
            if any(abs(a - b) > 1e-6 * max(1, abs(a)) for a, b in zip(want, got, strict=True))]


class ParamTable(unittest.TestCase):
    # TRLC-LINKS: REQ-SND-855
    def test_the_table_and_the_user_interface_say_the_same(self):
        found = tabled()
        self.assertGreaterEqual(len(found), MANY)
        for path in found:
            with self.subTest(sound=f"{path.parent.name}/{path.stem}"):
                self.assertEqual(unlike(shown(path), table(path)), [])

    # TRLC-LINKS: REQ-SND-855
    def test_a_difference_is_named(self):
        shows = [("Low Cut", (20.0, 500.0, 80.0))]
        self.assertEqual(unlike(shows, [(20.0, 500.0, 80.0)]), [])
        self.assertEqual(len(unlike(shows, [(20.0, 300.0, 80.0)])), 1)
        self.assertEqual(len(unlike(shows, [(20.0, 500.0, 48.0)])), 1)
        self.assertEqual(len(unlike(shows, [])), 1)


if __name__ == "__main__":
    unittest.main()
