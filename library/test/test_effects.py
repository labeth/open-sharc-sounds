# SPDX-License-Identifier: GPL-3.0-or-later
# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
"""The requirements of the time, modulation, pitch, filter and utility effects, REQ-SND-830..859.

  python3 -m unittest discover library/test

LIBRARY_PATHS names files or directories instead of the whole library; without an effect of these
families among them there is nothing to check here. Each fx_*_test.py also runs by hand."""
import math
import os
import tempfile
import unittest

import check
import fx_ends_test
import fx_frame_test
import fx_knob_test
import fx_loud_test
import fx_mod_test
import fx_model_mod_test
import fx_model_room_test
import fx_model_time_test
import fx_model_tone_test
import fx_move_test
import fx_pitch_test
import fx_preset_test
import fx_promise_test
import fx_record_test
import fx_reverb_test
import fx_rig
import fx_time_test
import fx_tone_test
import fx_turn_test
import fx_unit_test
import fx_voice_test
import fx_wave_test
import fx_whole_test
import needs

PATHS = os.environ.get("LIBRARY_PATHS", "").split()
OWN = (fx_mod_test, fx_time_test, fx_reverb_test, fx_pitch_test, fx_tone_test)  # what makes each effect
SHARED = (fx_move_test, fx_preset_test, fx_frame_test, fx_loud_test)  # what every effect must do
MORE = (fx_promise_test, fx_knob_test, fx_turn_test, fx_whole_test, fx_ends_test)  # controls that the tables above leave open; fx_control_sweep.py finds those
# what each design gives: a response, a wave, or the levels of its voices
DESIGNS = (fx_model_mod_test, fx_model_time_test, fx_model_room_test, fx_model_tone_test, fx_wave_test, fx_voice_test)
EVERY = (*OWN, *SHARED, *MORE, *DESIGNS, fx_record_test)  # in the order in which a breakage meets them: rules before records


# TRLC-LINKS: REQ-SND-830
def chosen(paths):
    """The effects of these families under the paths, as "category/sound"."""
    found = {f"{p.parent.name}/{p.stem}" for p in check.sources(paths)}
    return [name for name in fx_move_test.names() if name in found]


# TRLC-LINKS: REQ-SND-830
def untested(names):
    """The sounds that no table of their own kind names, or that a table for every effect leaves out."""
    return [name for name in names
            if not any(name in test.TABLE for test in OWN) or not all(name in test.TABLE for test in SHARED)]


# TRLC-LINKS: REQ-SND-830
def missing(names):
    """What the tables name and the library does not have."""
    return sorted({name for test in EVERY for name in test.TABLE} - set(names))


class Effects(unittest.TestCase):
    maxDiff = None

    # TRLC-LINKS: REQ-SND-830
    def test_every_effect_has_checks_of_its_own(self):
        self.assertEqual(untested(chosen(PATHS)), [])
        self.assertEqual(untested(["modulation/nobody_tests_this"]), ["modulation/nobody_tests_this"])

    # TRLC-LINKS: REQ-SND-830
    def test_the_tables_name_only_what_there_is(self):
        self.assertEqual(missing(fx_move_test.names()), [])
        self.assertEqual(missing(fx_move_test.names()[1:]), fx_move_test.names()[:1])

    # TRLC-LINKS: REQ-SND-830
    def test_a_check_that_compares_nothing_fails(self):
        self.assertEqual(fx_rig.outcome(lambda _: [], None), [(False, "Effects: compared nothing")])

    # TRLC-LINKS: REQ-SND-830
    def test_a_wave_that_is_not_finite_fails(self):
        with tempfile.TemporaryDirectory() as work:
            rig = fx_rig.Rig(fx_rig.source("utility/gain_pan"), work)
            self.assertEqual(fx_rig.outcome(lambda r: [(True, str(len(r.play([0.0] * 32))))], rig), [(True, "2")])
            got = fx_rig.outcome(lambda r: [(True, str(len(r.play([math.nan] * 32))))], rig)
            self.assertEqual(got, [(False, "Effects: ValueError: a sample is not finite")])

    # TRLC-LINKS: REQ-SND-830
    def test_paths_without_an_effect_choose_none(self):
        self.assertEqual(chosen([check.sounds.LIB / "eq"]), [])

    # TRLC-LINKS: REQ-SND-830, REQ-SND-831, REQ-SND-832, REQ-SND-833, REQ-SND-834, REQ-SND-835, REQ-SND-836
    # TRLC-LINKS: REQ-SND-837, REQ-SND-838, REQ-SND-839, REQ-SND-840, REQ-SND-841, REQ-SND-843, REQ-SND-847, REQ-SND-848, REQ-SND-844, REQ-SND-845, REQ-SND-083
    # TRLC-LINKS: REQ-SND-846, REQ-SND-849, REQ-SND-851, REQ-SND-853, REQ-SND-854, REQ-SND-856, REQ-SND-942, REQ-SND-943, REQ-SND-944, REQ-SND-945, REQ-SND-946
    def test_qualities(self):
        names = chosen(PATHS)
        for test in EVERY:
            with self.subTest(test=test.__name__):
                rows = fx_rig.results({n: test.TABLE[n] for n in names if n in test.TABLE})
                self.assertEqual([text for ok, text in rows if not ok], [])

    # TRLC-LINKS: REQ-SND-832, REQ-SND-833
    def test_a_time_that_is_meant_to_be_whole_is_that_number(self):
        compared, wrong = fx_whole_test.faults()
        self.assertEqual(wrong, [])
        self.assertGreater(compared, 600)

    # TRLC-LINKS: REQ-SND-832
    def test_a_turned_time_is_reached_to_the_sample(self):
        compared, wrong = fx_whole_test.astray()
        self.assertEqual(wrong, [])
        self.assertEqual(compared, 12)

    # TRLC-LINKS: REQ-SND-851
    def test_the_unit_and_the_pc_count_a_synced_step_alike(self):
        self.assertEqual(fx_whole_test.rounded(fx_whole_test.clock), [])

    # TRLC-LINKS: REQ-SND-850
    def test_an_interval_is_the_same_ratio_in_the_unit_and_on_the_pc(self):
        self.assertEqual(fx_whole_test.rounded(fx_whole_test.intervals), [])

    # TRLC-LINKS: REQ-SND-835
    def test_every_period_has_its_exact_frequency(self):
        self.assertEqual(fx_whole_test.wrong_pitches(), [])

    # TRLC-LINKS: REQ-SND-850
    def test_the_ratio_of_an_interval_is_exact_enough(self):
        beside = fx_whole_test.cents_beside()
        self.assertEqual(len(beside), 73)
        self.assertLess(max(beside[n] for n in range(-24, 25)), 0.03)
        self.assertLess(max(beside.values()), 0.5)

    # TRLC-LINKS: REQ-SND-851
    def test_synced_steps_stay_on_the_beat(self):
        compared, wrong = fx_whole_test.off_the_beat()
        self.assertEqual(wrong, [])
        self.assertGreater(compared, 90)

    # TRLC-LINKS: REQ-SND-833
    @needs.tools("DSP_RENDER", "ENGINE_LDR")
    def test_the_unit_plays_every_tap_of_a_response(self):
        self.assertLess(fx_unit_test.error(), -60)  # below the hiss of a quiet room under a loud note
