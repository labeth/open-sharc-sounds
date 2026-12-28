# SPDX-License-Identifier: GPL-3.0-or-later
# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
"""The rigs, and that a rig with a fault is found out."""
import concurrent.futures as cf
import copy
import tempfile
import unittest
from unittest import mock

import loudness
import needs
import numpy as np
import rig_played
import rig_player
import rig_promises
import rig_unit
import rigs

SMALL = {
    "name": "Small", "about": "Two sounds.", "tempo": 100, "plays": "chords",
    "chain": [{"sound": "eq/cuts", "set": {"Low Cut": 100, "Slope": "12 dB"}},
              {"sound": "delay/digital_delay", "set": {"Sync": "1/4"}}],
    "snapshots": [{"name": "Dry", "about": "No echo.", "off": ["delay/digital_delay"]},
                  {"name": "Wet", "about": "More echo.", "set": {"delay/digital_delay": {"Mix": 50}}}],
    "switches": [{"do": "block", "sound": "eq/cuts", "about": "The filter."}, {"do": "tuner", "about": "Tune."}],
    "pedal": {"sound": "eq/cuts", "control": "High Cut", "heel": 500, "toe": 18000, "about": "Opens the filter."}}


# TRLC-LINKS: REQ-SND-093
def spoiled(*path, value):
    """SMALL with another value at the path."""
    rig = copy.deepcopy(SMALL)
    at = rig
    for key in path[:-1]:
        at = at[key]
    at[path[-1]] = value
    return rig


# TRLC-LINKS: REQ-SND-095
def promised(name, rig):
    with tempfile.TemporaryDirectory() as work:
        return [f"{name}: {e}" for e in rig_promises.broken(name, rig, rigs.Rigs(work))]


# TRLC-LINKS: REQ-SND-095
def idle(name, rig):
    with tempfile.TemporaryDirectory() as work:
        return [f"{name}: {k!r}" for k in rig_promises.kept_without(name, rig, rigs.Rigs(work))]


# TRLC-LINKS: REQ-SND-095
def each(chosen, check):
    """What a check finds in each rig, three at a time."""
    with cf.ProcessPoolExecutor(3) as pool:
        return list(pool.map(check, chosen, chosen.values()))


class Rigs(unittest.TestCase):
    # TRLC-LINKS: REQ-SND-093, REQ-SND-094
    def test_every_rig_is_right(self):
        """What it names is there, everything is explained, and every snapshot is as loud as it is meant to be."""
        results = rigs.examined(rigs.load())
        self.assertNotEqual(results, [])
        self.assertEqual([e for _, _, wrong in results for e in wrong], [])

    # TRLC-LINKS: REQ-SND-095
    def test_every_rig_does_what_it_promises(self):
        """Every switch and the pedal are heard, and each rig has a property of its own that is measured."""
        self.assertEqual(set(rig_promises.PROMISES), set(rigs.load()))
        self.assertNotIn([], rig_promises.PROMISES.values())
        self.assertEqual([e for wrong in each(rigs.load(), promised) for e in wrong], [])

    # TRLC-LINKS: REQ-SND-095
    def test_every_sentence_of_a_rig_is_tested(self):
        """What a rig says is quoted by a promise, or it is known who judges it; and nothing else is quoted."""
        self.assertEqual([f"{name}: {e}" for name, rig in rigs.load().items() for e in rig_promises.unsaid(name, rig)], [])

    # TRLC-LINKS: REQ-SND-095
    def test_a_promise_is_not_kept_without_its_sound(self):
        """Each promise fails once what it rests on is taken away."""
        self.assertEqual([e for idle_ones in each(rigs.load(), idle) for e in idle_ones], [])

    # TRLC-LINKS: REQ-SND-093
    def test_no_two_rigs_share_a_name(self):
        names = [r["name"] for r in rigs.load().values()]
        self.assertEqual(len(set(names)), len(names))


class Small(unittest.TestCase):
    """The sounds of SMALL are built once."""

    @classmethod
    # TRLC-LINKS: REQ-SND-093
    def setUpClass(cls):
        work = tempfile.TemporaryDirectory()
        cls.addClassCleanup(work.cleanup)
        cls.library = rigs.Rigs(work.name)

    # TRLC-LINKS: REQ-SND-093
    def found(self, rig):
        return rigs.faults(rig, self.library)

    # TRLC-LINKS: REQ-SND-093
    def test_a_rig_without_a_fault_has_none(self):
        self.assertEqual(self.found(SMALL), [])

    # TRLC-LINKS: REQ-SND-093
    def test_each_fault_is_found(self):
        many = [{"do": "tap", "about": "Tap."}] * 6
        for path, value, said in (
                (("name",), "x" * 25, "longer than 24"), (("about",), "", "the rig is not explained"),
                (("pedal", "about"), "Opens", "the pedal is not explained"),
                (("switches", 1, "about"), "", "switch 8 is not explained"),
                (("snapshots", 1, "about"), "", "Wet is not explained"),
                (("snapshots", 0, "set"), {"eq/cuts": {"Level": 1}}, "is not the chain as it stands"),
                (("switches",), many, "6 switches"), (("snapshots",), SMALL["snapshots"][:1], "1 snapshots"),
                (("chain",), SMALL["chain"] + SMALL["chain"][:1], "1 sounds of one kind"),
                (("snapshots", 0, "off"), ["reverb/room"], "reverb/room is not in the chain"),
                (("switches", 0, "sound"), "reverb/room", "reverb/room is not in the chain"),
                (("chain", 0, "set"), {"Lowcut": 1}, "has no control Lowcut"),
                (("chain", 0, "set"), {"Slope": "18 dB"}, "Slope cannot be 18 dB"),
                (("snapshots", 1, "set"), {"eq/cuts": {"Level": 99}}, "Level cannot be 99"),
                (("switches", 1, "do"), "tunr", "cannot do tunr"),
                (("snapshots", 1, "louder"), 5, "5 dB louder, at most 4"),
                (("snapshots", 1, "louder"), -1, "-1 dB louder, at most 4"),
                (("pedal", "toe"), 30000, "High Cut cannot be 30000")):
            with self.subTest(said):
                self.assertIn(said, "; ".join(self.found(spoiled(*path, value=value))))

    # TRLC-LINKS: REQ-SND-095
    def test_a_switch_and_a_pedal_that_do_nothing_are_found(self):
        flat = spoiled("chain", 0, "set", value={"Low Cut": 20, "High Cut": 18000, "Slope": "12 dB"})
        flat["pedal"]["heel"] = flat["pedal"]["toe"]
        with mock.patch.dict(rig_promises.PROMISES, small=[]):
            found = "; ".join(rig_promises.broken("small", flat, self.library))
        self.assertIn("the switch of eq/cuts changes", found)
        self.assertIn("the pedal changes 0.0 dB", found)

    # TRLC-LINKS: REQ-SND-095
    def test_an_octave_that_nobody_hears_does_not_count(self):
        loud, faint = [-20.0] * 7, -61.0
        self.assertEqual(rig_player.octave_apart(np.array([*loud, faint]), np.array([*loud, faint - 9])), 0)
        self.assertEqual(rig_player.octave_apart(np.array([*loud, -59.0]), np.array([*loud, -68.0])), 9)

    # TRLC-LINKS: REQ-SND-095
    def test_a_sentence_that_nothing_tests_is_found(self):
        with mock.patch.dict(rig_promises.PROMISES, small=[("two sounds", None, {}), ("Loud", None, {})]):
            found = "; ".join(rig_promises.unsaid("small", SMALL))
        self.assertIn("nothing tests 'no echo.'", found)
        self.assertIn("does not say 'loud'", found)
        self.assertNotIn("two sounds", found)

    # TRLC-LINKS: REQ-SND-093
    def test_a_tap_that_nothing_follows_is_found(self):
        tapped = spoiled("switches", value=[{"do": "tap", "about": "Tap the tempo."}])
        self.assertEqual(list(rigs.untied(tapped)), [])
        del tapped["chain"][1]["set"]["Sync"]
        self.assertEqual(list(rigs.untied(tapped)), ["no sound follows the tempo that is tapped"])

    # TRLC-LINKS: REQ-SND-094
    def test_a_snapshot_that_is_not_as_loud_as_it_should_be_is_found(self):
        lead, target = {"name": "Lead", "louder": 3}, loudness.TARGET
        self.assertEqual(list(rigs.uneven([(lead, target + 3, -6)])), [])
        for lufs, peak in ((target, -6), (target + 6, -6), (target + 3, 0), (float("nan"), -6)):
            with self.subTest(lufs=lufs, peak=peak):
                self.assertEqual(len(list(rigs.uneven([(lead, lufs, peak)]))), 1)

    # TRLC-LINKS: REQ-SND-093
    def test_names_become_the_numbers_of_the_unit(self):
        """preset-format.md §5: values by the number of the control, nothing at the tempo, the pedal by position."""
        preset = rigs.Writer(SMALL, self.library).preset()
        cuts, delay = preset["parts"]["guitar"]["blocks"]
        dry, wet = preset["snapshots"]
        mix = list(self.library.sound("delay/digital_delay").controls).index("Mix")
        self.assertEqual((cuts["module"], cuts["on"], cuts["values"]), ("org.openhelix.eq.cuts", True, [100, 10000, 0, 0, 0]))
        self.assertEqual((delay["on"], delay["values"][-1]), (False, None))
        self.assertEqual((dry["on"], wet["values"]), ([["guitar", 0]], [["guitar", 1, mix, 50]]))

    # TRLC-LINKS: REQ-SND-093
    def test_feet_find_the_snapshots_first(self):
        preset = rigs.Writer(SMALL, self.library).preset()
        self.assertEqual([s["do"] for s in preset["footswitches"]],
                         ["snapshot", "snapshot", *["none"] * 4, "block", "tuner", *["none"] * 4])
        self.assertEqual(preset["pedals"], [{"do": "param", "at": ["guitar", 0], "param": 1, "heel": 0, "toe": 1}])


class Tone(unittest.TestCase):
    """A rig with a cabinet, and the same with a fault that its loudness does not show."""

    # TRLC-LINKS: REQ-SND-143
    def test_a_cabinet_that_is_left_out_or_swapped_is_found(self):
        amp, right, other = "amp/chime", "cab/g112open", "cab/b118"
        with tempfile.TemporaryDirectory() as work:
            library = rigs.Rigs(work)
            x = library.phrases["chords"][: rig_player.FS]
            whole, bare, swapped = (np.array(library.play({"tempo": 120, "chain": [{"sound": s} for s in chain]}, {}, x))
                                    for chain in ((amp, right), (amp,), (amp, other)))
        self.assertEqual(self.found(whole, whole), [])
        for wrong in (bare, swapped):
            found = self.found(wrong * 10 ** ((rig_played.lufs(whole) - rig_played.lufs(wrong)) / 20), whole)
            self.assertEqual(len(found), 1, found)
            self.assertIn("snapshot 1 has", found[0])

    # TRLC-LINKS: REQ-SND-143
    def found(self, there, own):
        played = rig_played.Played([rig_played.lufs(there)], [rig_played.lufs(own)], [rig_played.tone(there)],
                                   [rig_played.tone(own)], [0, 0], [0, 0], [])
        return rig_played.faults(played, 0)


class Unit(unittest.TestCase):
    # TRLC-LINKS: REQ-SND-096
    @needs.tools("LIBRARY_SHARC")
    def test_the_unit_plays_every_rig(self):
        chosen = rigs.load()
        steps = rig_unit.played(chosen)
        self.assertEqual(set(steps), set(chosen))
        wrong = [f"{name}: {e}" for name, rig in chosen.items()
                 for e in rig_unit.wrong(rig, steps[name], rig_unit.allowed(name))]
        self.assertEqual(wrong, [])
        needless = [name for name in rig_unit.FULL if max(rig_unit.most(steps[name])) <= rig_unit.MOST]
        self.assertEqual(needless, [], "these fit like the others and need no exception")

    # TRLC-LINKS: REQ-SND-096
    def test_only_the_named_rigs_may_fill_the_unit(self):
        self.assertLessEqual(set(rig_unit.FULL), set(rigs.load()))
        self.assertEqual(rig_unit.WHOLE, 90)
        self.assertEqual({name: rig_unit.allowed(name) for name in ("organ", "acoustic")}, {"organ": 90, "acoustic": 71})
        for load, limit, says in ((850, 90, []), (901, 90, ["takes 90.1 and 10.0 % of the DSPs, at most 90"]),
                                  (850, 71, ["takes 85.0 and 10.0 % of the DSPs, at most 71"])):
            with self.subTest(load=load, limit=limit):
                steps = [(f"footswitch {n}", shot, on, (load / 10, 10.0))
                         for n, (shot, on) in rig_unit.meant(SMALL).items()]
                self.assertEqual(list(rig_unit.wrong(SMALL, steps, limit)), says)

    # TRLC-LINKS: REQ-SND-096
    def test_what_the_unit_does_otherwise_is_found(self):
        right = ("2400 footswitch 1: snapshot 1, on 10, load 250 and 100 permille\n"
                 "2800 footswitch 2: snapshot 2, on 11, load 250 and 300 permille\n"
                 "4400 footswitch 7: snapshot 2, on 01, load 250 and 300 permille\n"
                 "4800 footswitch 8: snapshot 2, on 01, load 250 and 300 permille\n"
                 "6000 footswitch 1: snapshot 1, on 10, load 250 and 300 permille\n")
        self.assertEqual(rig_unit.most(rig_unit.told(right)), (25, 30))
        self.assertEqual(list(rig_unit.wrong(SMALL, rig_unit.told(right))), [])
        for old, new, says in (("1: snapshot 1", "1: snapshot 2", "footswitch 1 gives 2"),
                               ("2, on 01", "2, on 11", "footswitch 7 gives 2 [True, True]"),
                               ("footswitch 8", "footswitch 9", "footswitch 8 gives None"),
                               ("load 250", "load 711", "takes 71.1 and 30.0 %")):
            with self.subTest(new=new):
                self.assertIn(says, "; ".join(rig_unit.wrong(SMALL, rig_unit.told(right.replace(old, new)))))

    # TRLC-LINKS: REQ-SND-143
    def test_every_snapshot_gets_time_to_be_heard(self):
        """The unit steps on a footswitch every 400 ms; the second round is left out."""
        script = "0 both load 100\n2010 1 a\n2450 1 b\n2810 1 c\n4010 1 d\n5600 1 e\n6000 1 f\n"
        self.assertEqual(rig_played.steps(2)[:6], [2000, 3200, 4400, 4420, 4440, 4460])
        self.assertEqual(rig_played.retimed(script, 2).splitlines(),
                         ["0 both load 100", "2010 1 a", "3250 1 b", "4410 1 c", "4470 1 d", "4860 1 e"])

    # TRLC-LINKS: REQ-SND-143
    def test_what_the_simulated_unit_plays_otherwise_is_found(self):
        flat, dull = [-30.0] * 8, [-30.0] * 6 + [-34.0, -75.0]
        right = {"unit": [-29, -26], "computer": [-23, -20], "unit_tone": [[v - 6 for v in flat]] * 2, "computer_tone": [flat] * 2, "load": [30, 40], "reckoned": [31, 40], "wrong": []}
        self.assertEqual(rig_played.level([rig_played.Played(**right)]), -6)
        self.assertEqual(list(rig_played.faults(rig_played.Played(**right), -6)), [])
        for key, value, says in (("unit", [-29, -23], "snapshot 2 is +3.0 dB"), ("load", [32, 40], "DSP 1 takes 32.0 %"),
                                 ("unit", [float("nan"), -26], "snapshot 1"), ("wrong", ["dsp1: overruns: 1"], "overruns"),
                                 ("computer_tone", [flat, dull], "snapshot 2 has +45.0 dB at 8000 Hz")):
            with self.subTest(says):
                found = rig_played.faults(rig_played.Played(**{**right, key: value}), -6)
                self.assertIn(says, "; ".join(found))

    # TRLC-LINKS: REQ-SND-143
    def test_a_fault_of_all_rigs_is_found(self):
        """Every rig 6 dB too soft: none differs from the others."""
        self.assertEqual(rig_played.shifted(0.9), [])
        for offset in (-6, 1.1, float("nan")):
            with self.subTest(offset):
                self.assertEqual(len(rig_played.shifted(offset)), 1)

    # TRLC-LINKS: REQ-SND-143
    def test_the_volume_of_the_unit_is_taken_out(self):
        """The last one for DSP 2 counts."""
        script = ("0 both load 100\n10 2 raw 0a000002 ffffffff 3f800000 00000000\n20 2 raw 0a000002 ffffffff 3f000000 41a00000\n"
                  "30 1 raw 0a000002 ffffffff 3e000000 00000000\n40 2 raw 0b000001 00000001 3e000000\n")
        self.assertEqual(rig_played.volume(script), 0.5)
        self.assertEqual(rig_played.volume("0 both load 100\n"), 1)

    # TRLC-LINKS: REQ-SND-143
    def test_the_reports_of_the_simulated_unit_are_read(self):
        words = "4 12 40000000 {} 0 1 1 0 0 0 0 0 0 {} 0 0 0 0 0"
        log = "\n".join((f"1500 dsp1 {words.format('42c80000', '0')}", f"2500 dsp1 {words.format('41200000', '0')}",
                         f"2600 dsp2 {words.format('41a00000', '3')}", "2700 dsp1 2 0 0"))
        self.assertEqual(rig_played.loads(log), [10, 20])
        self.assertEqual(list(rig_played.lost(log)), ["dsp2: messages late: 3"])


if __name__ == "__main__":
    unittest.main()
