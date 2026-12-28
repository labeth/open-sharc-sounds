# SPDX-License-Identifier: GPL-3.0-or-later
# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
"""Every sound that is not an instrument plays in the simulated DSP what the same C plays on the PC (REQ-SND-933), and
the comparison notices what a wrong compiler does."""
import dataclasses
import os
import tempfile
import unittest
from pathlib import Path
from types import SimpleNamespace

import alike
import check
import needs
import numpy as np
import on_dsp
import sounds
import wrong_code

PATHS = os.environ.get("LIBRARY_PATHS", "").split()
TRIED = 8           # of the sums in a module, the last ones: soundc puts the loop over the samples behind the rest
STRETCH = alike.STEP * alike.BLOCK
SECOND = alike.FS // (alike.STEP * alike.BLOCK) * alike.STEP * alike.BLOCK


# TRLC-LINKS: REQ-SND-933
def tone(level, seconds=2):
    """A sine of 220 Hz in two channels, `level` dB below full scale."""
    t = np.arange(seconds * SECOND) / alike.FS
    return np.tile(np.sin(2 * np.pi * 220 * t) * 10 ** (level / 20), (2, 1)).astype(np.float32)


# TRLC-LINKS: REQ-SND-933
def settings_of(*chords):
    """Settings of so many chords each, the first and the last with the defaults."""
    names = [alike.DEFAULTS, *(f"setting {k}" for k in range(1, len(chords) - 1)), alike.DEFAULTS]
    firsts = np.cumsum((0, *chords)) * alike.AGAIN
    return [alike.Hold(n, int(f), c * alike.AGAIN) for n, f, c in zip(names, firsts, chords, strict=False)]


# TRLC-LINKS: REQ-SND-933
def notes(holds):
    """The chords of the performance for these settings."""
    return on_dsp.chords((holds[-1].first + holds[-1].stretches) * alike.STEP).astype(float)


class Bars(unittest.TestCase):

    # TRLC-LINKS: REQ-SND-933
    def test_the_same_sound_has_no_fault(self):
        x = tone(-10)
        self.assertEqual(alike.faults(x, x, "drive"), [])
        self.assertEqual(alike.faults(x * (1 + 1e-5), x, "drive"), [])

    # TRLC-LINKS: REQ-SND-933
    def test_a_difference_in_a_single_block_is_found_with_its_block(self):
        x = tone(-10)
        y = x.copy()
        y[1, 321 * alike.BLOCK + 5] += 0.001
        told, = alike.faults(y, x, "drive")
        self.assertIn("from block 321", told)

    # TRLC-LINKS: REQ-SND-933
    def test_a_long_line_has_a_wider_bar_than_a_filter(self):
        x = tone(-10)
        self.assertEqual(alike.faults(x * 1.0005, x, "delay"), [])
        self.assertEqual(len(alike.faults(x * 1.0005, x, "eq")), 1)

    # TRLC-LINKS: REQ-SND-933
    def test_an_error_that_is_added_at_every_block_is_a_fault_below_the_bar(self):
        """Also if every setting by itself is too short to show it."""
        holds = settings_of(2, 2, 2, 2)
        x = notes(holds)
        blocks = np.arange(x.shape[1] // alike.BLOCK).repeat(alike.BLOCK)
        y = x * (1 + 2e-9 * blocks)
        self.assertLess(max(alike.apart(y, x)), alike.USUAL)
        (told,), unseen = alike.grown(y, x, holds)
        self.assertEqual(unseen, [])
        self.assertIn("to those at the end", told)

    # TRLC-LINKS: REQ-SND-933
    def test_a_difference_that_grows_within_a_setting_is_a_fault(self):
        holds = settings_of(2, 4, 2)
        x = notes(holds)
        rising = np.zeros(x.shape[1])
        part = slice(holds[1].first * STRETCH, holds[2].first * STRETCH)
        rising[part] = 10 ** (np.linspace(-110, -85, part.stop - part.start) / 20)
        y = x * (1 + rising)
        self.assertEqual(alike.faults(y, x, "eq"), [])
        (told,), _ = alike.grown(y, x, holds)
        self.assertIn("within setting 1", told)

    # TRLC-LINKS: REQ-SND-933
    def test_a_setting_that_differs_more_than_the_defaults_does_not_grow(self):
        holds = settings_of(2, 2, 2)
        x = notes(holds)
        y = x.copy()
        y[:, holds[1].first * STRETCH:holds[2].first * STRETCH] *= 1 + 10 ** (-100 / 20)
        self.assertEqual(alike.grown(y, x, holds), ([], []))

    # TRLC-LINKS: REQ-SND-933
    def test_a_performance_is_in_the_order_of_its_blocks(self):
        """A slider moves over some blocks, and a menu switches in the first of them."""
        controls = [SimpleNamespace(label=n, init=0, lo=0, hi=1, switch=n == "Menu", choices=None, meta={})
                    for n in ("Knob", "Menu")]
        for long in False, True:
            played = on_dsp.performance(SimpleNamespace(controls=controls, presets=[{"Knob": 1}]), long)
            self.assertIn(" reset", played.text())
        with self.assertRaises(ArithmeticError):
            on_dsp.Performance(played.x, played.script[::-1]).text()

    # TRLC-LINKS: REQ-SND-933
    def test_controls_that_move_all_the_time_are_no_setting(self):
        """In the long performance: a late control may differ more than an early one, and nothing has grown."""
        controls = [SimpleNamespace(label=f"Knob {k}", init=0, lo=0, hi=1, switch=False, choices=None, meta={})
                    for k in range(2 * alike.AGAIN * alike.STEP // (2 * on_dsp.TOUCH))]
        holds = on_dsp.performance(SimpleNamespace(controls=controls, presets=[]), True).holds
        moving, = (h for h in holds if h.name == "every control at both ends")
        self.assertGreaterEqual(moving.stretches, 2 * alike.AGAIN)
        x = notes(holds)
        y = x.copy()
        y[:, (moving.first + moving.stretches - alike.AGAIN) * STRETCH:holds[-1].first * STRETCH] *= 1 + 10 ** (-100 / 20)
        self.assertEqual(alike.grown(y, x, holds), ([], ["within every control at both ends"]))

    # TRLC-LINKS: REQ-SND-933
    def test_a_setting_without_the_same_notes_twice_is_named(self):
        holds = settings_of(2, 1, 2, 2)
        x = notes(holds)
        x[:, holds[2].first * STRETCH:holds[3].first * STRETCH] = 0
        self.assertEqual(alike.grown(x, x, holds), ([], ["within setting 1", "within setting 2"]))

    # TRLC-LINKS: REQ-SND-933
    def test_what_is_no_sound_is_a_fault(self):
        x = tone(-10)
        bad = x.copy()
        bad[0, 1000] = np.nan
        self.assertTrue(alike.faults(bad, x, "delay"))
        self.assertTrue(alike.faults(0 * x, x, "delay"))
        self.assertTrue(alike.faults(0 * x, 0 * x, "delay"), "nothing was compared")
        for unit, pc in ((x[:1], x), (x[:, :-alike.BLOCK], x), (x, bad)):
            with self.assertRaises(ArithmeticError):
                alike.faults(unit, pc, "delay")

    # TRLC-LINKS: REQ-SND-933
    def test_silence_on_both_sides_is_equal_and_on_one_side_is_not(self):
        x = tone(-10)
        late = np.concatenate([0 * x, x], axis=1)
        self.assertEqual(alike.faults(late, late, "drive"), [])
        self.assertEqual(max(alike.apart(late, late)), alike.SILENT)
        for unit, pc in ((np.concatenate([x, x], axis=1), late), (late, np.concatenate([x, x], axis=1))):
            with self.subTest(silent="PC" if pc is late else "unit"):
                self.assertIn("from block 0", alike.faults(unit, pc, "delay")[0])

    # TRLC-LINKS: REQ-SND-933
    def test_a_quiet_sound_is_compared_as_well(self):
        quiet = np.concatenate([tone(-100), tone(-10)], axis=1)
        wrong = quiet.copy()
        wrong[:, :SECOND] *= 1.1
        self.assertEqual(alike.faults(quiet, quiet, "delay"), [])
        self.assertIn("from block 0", alike.faults(wrong, quiet, "delay")[0])


@needs.tools("LIBRARY_SHARC")
class Faults(unittest.TestCase):
    """What a wrong compiler does to the state of a real sound is noticed; unit_host.c does it to the one word."""

    # TRLC-LINKS: REQ-SND-933
    @classmethod
    def setUpClass(cls):
        work = tempfile.TemporaryDirectory(prefix="snd-")
        cls.addClassCleanup(work.cleanup)
        cls.built = on_dsp.build(sounds.LIB / "dynamics/bass2band.dsp", Path(work.name))
        cls.played = on_dsp.performance(cls.built, False)
        cls.right, _ = on_dsp.by_pc(cls.built, cls.played)

    # TRLC-LINKS: REQ-SND-933
    def noticed(self, fault):
        """(how many words of the state that this fault changes the sound of, how many of them the test finds)"""
        _, told = on_dsp.by_pc(self.built, self.played, "none", "-1")
        moving = sorted(set(told.split()), key=int)
        self.assertGreater(len(moving), 10)
        broken = [on_dsp.by_pc(self.built, self.played, fault, word)[0] for word in moving]
        heard = [y for y in broken if not np.array_equal(y, self.right)]
        return len(heard), sum(bool(alike.faults(y, self.right, self.built.kind)) for y in heard)

    # TRLC-LINKS: REQ-SND-933
    def test_a_lost_word_a_late_one_and_a_changed_one(self):
        for fault in ("lose", "late", "change"):
            with self.subTest(fault):
                heard, found = self.noticed(fault)
                self.assertGreater(heard, 5)
                self.assertEqual(found, heard)

    # TRLC-LINKS: REQ-SND-933
    def test_a_module_with_one_wrong_instruction(self):
        """A sum that is a difference, in one instruction after the other: the module does not run, or it plays the same
        because the sum has no part in this performance, or it is noticed."""
        played = self.played.cut(0, on_dsp.SECOND)
        file = self.built.module.read_bytes()
        right = on_dsp.by_unit(self.built, played)
        noticed = 0
        for k in wrong_code.sums(file)[-TRIED:]:
            wrong = self.built.module.with_name("wrong.ohx")
            wrong.write_bytes(wrong_code.with_a_difference(file, k))
            try:
                unit = on_dsp.by_unit(dataclasses.replace(self.built, module=wrong), played)
            except sounds.BuildError:
                continue
            if not np.array_equal(unit, right):
                noticed += 1
                self.assertTrue(alike.faults(unit, on_dsp.by_pc(self.built, played)[0], self.built.kind), f"instruction {k}")
        self.assertGreaterEqual(noticed, TRIED // 2)


@needs.tools("LIBRARY_SHARC")
class Library(unittest.TestCase):

    # TRLC-LINKS: REQ-SND-933
    def test_the_unit_plays_what_the_pc_plays(self):
        """The two sounds of dsp_faults are first: with the compiler of 2026-12-24 each of them differs, by
        -2 and 0 dB, because it takes a stale value for a word of memory or writes one back that the source keeps."""
        effects = [p for p in check.sources(PATHS) if p.parent.name not in (*sounds.INSTRUMENTS, "midi")]
        known = sorted((sounds.HERE / "dsp_faults").glob("*.c"))
        found = [wrong for path in (*known, *effects) for _, wrong, _ in [on_dsp.examine(path)] if wrong]
        self.assertEqual(found, [], "\n".join(found))


if __name__ == "__main__":
    unittest.main()
