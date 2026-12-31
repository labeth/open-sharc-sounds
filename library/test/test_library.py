# SPDX-License-Identifier: GPL-3.0-or-later
# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
"""The requirements of the sound library, REQ-SND-800..897, on every sound (about ten minutes).

  python3 -m unittest discover library/test

LIBRARY_PATHS names files or directories instead of the whole library; LIBRARY_SHARC=1 also
measures the built module of every sound on the simulated DSP (about an hour)."""
import array
import concurrent.futures as cf
import functools
import math
import os
import tempfile
import unittest
from pathlib import Path
from unittest import mock

import blocks
import chain
import check
import complete
import cost
import families
import judge
import lint
import loudness
import needs
import on_unit
import rig as rig_of
import sounds
import twins

PATHS = os.environ.get("LIBRARY_PATHS", "").split()
SINGLE = (0, 31, 32, 63, 64, 95, 96, 500, 1000, 1500, 1800, 1919)  # the taps of response 3 in cmodule.h
SHARC = ["--sharc"] if os.environ.get("LIBRARY_SHARC") else []


@functools.cache
def reports():
    """The report of check.py for every sound."""
    run = functools.partial(check.check, args=check.arguments(SHARC))
    with cf.ThreadPoolExecutor(2) as pool:
        found = list(pool.map(run, check.sources(PATHS)))
    complete.keep({r["file"]: r["cycles"] for r in found if "cycles" in r})
    return found


@functools.cache
def cycles():
    """{sound: cycles of a block}: those of a divided run, or measured here."""
    return complete.kept(check.sources([])) or {Path(r["file"]): r["cycles"] for r in reports() if "cycles" in r}


@functools.cache
def qualities():
    """The rows of families.py for every sound of a guitar family."""
    chosen = [p for p in check.sources(PATHS) if p.parent.name in families.FAMILIES]
    with cf.ThreadPoolExecutor(2) as pool:
        return [row for part in pool.map(families.examine, chosen) for row in part]


def judged(quality, instruments=False):
    """The errors one judge finds in all measured settings of the effects or the instruments."""
    return [f"{r['file']}: {q['name']}: {e}" for r in reports() for q in r.get("results", [])
            if (r["cls"] in sounds.INSTRUMENTS) == instruments for e in quality(r, q)]


# TRLC-LINKS: REQ-SND-082
def in_place(path, place):
    """Whether `path` is one of the sounds that a slot of a chain considers."""
    cls, names, _ = place
    return path.parent.name == cls and (names is None or path.stem in names)


# TRLC-LINKS: REQ-SND-082
def chain_sources(places):
    """Every sound of the library in the classes that `places` picks from."""
    all_sounds = check.sources([])
    return {p for place in places for p in all_sounds if in_place(p, place)}


# TRLC-LINKS: REQ-SND-082
def chain_cycles(needed):
    """Measured cycles when every sound in `needed` can be among them, else empty."""
    if PATHS and not os.environ.get("LIBRARY_COSTS") and not needed <= set(check.sources(PATHS)):
        return {}
    return cycles()


class Library(unittest.TestCase):
    maxDiff = None

    # TRLC-LINKS: REQ-SND-800
    def test_a_directory_holds_one_sound(self):
        """The harness of the first would play the second."""
        with tempfile.TemporaryDirectory() as work:
            sounds.load(sounds.LIB / "cab/ircab.c", work)
            with self.assertRaisesRegex(sounds.BuildError, "holds another sound"):
                sounds.load(sounds.LIB / "amp/capture.c", work)

    # TRLC-LINKS: REQ-SND-800
    def test_every_sound_builds_and_follows_the_conventions(self):
        unbuilt = [f"{r['file']}: {r['err']}" for r in reports() if "results" not in r]
        self.assertEqual(unbuilt + [f"{r['file']}: {e}" for r in reports()
                                    for e in r.get("conventions", [])], [])

    # TRLC-LINKS: REQ-SND-800
    def test_no_two_sounds_share_a_name(self):
        self.assertEqual(lint.namesakes(check.sources([])), [])

    # TRLC-LINKS: REQ-SND-801
    def test_output_is_finite_and_bounded(self):
        def bounded(r, q):
            for k in judge.SIGNALS:
                yield from judge.safe(k, q[k], judge.highest(q, r["limits"]))
            yield from judge.tail(q, r["limits"])
        self.assertEqual(judged(bounded), [])

    # TRLC-LINKS: REQ-SND-802
    def test_silence_stays_silent(self):
        self.assertEqual(judged(lambda r, q: judge.quiet(q, r["limits"])), [])

    # TRLC-LINKS: REQ-SND-803
    def test_no_offset(self):
        self.assertEqual(judged(lambda r, q: judge.offset(q, r["limits"])), [])

    # TRLC-LINKS: REQ-SND-804
    def test_loudness_at_the_default(self):
        def level(r, q):
            if q["name"] == "default":
                yield from judge.loudness(q["guitar"]["rms"], r["cls"], r["limits"])
        self.assertEqual(judged(level), [])

    # TRLC-LINKS: REQ-SND-805
    def test_aliasing(self):
        self.assertEqual(judged(lambda r, q: judge.aliasing(q, r["cls"], r["limits"])), [])

    # TRLC-LINKS: REQ-SND-806, REQ-SND-810, REQ-SND-811, REQ-SND-818, REQ-SND-819, REQ-SND-820
    # TRLC-LINKS: REQ-SND-891, REQ-SND-892, REQ-SND-893, REQ-SND-896, REQ-SND-897
    def test_qualities_of_the_families(self):
        self.assertEqual([text for ok, text in qualities() if not ok], [])

    @needs.tools("LIBRARY_SHARC")
    # TRLC-LINKS: REQ-SND-060
    def test_every_sound_becomes_a_module(self):
        faults = [f"{r['file']}: {e}" for r in reports() for e in r["err"] if "soundc:" in e]
        self.assertEqual(faults + [r["file"] for r in reports() if "code" not in r], [])

    @needs.tools("LIBRARY_SHARC")
    # TRLC-LINKS: REQ-SND-807
    def test_cost_on_the_dsp(self):
        over = [f"{r['file']}: {e}" for r in reports() for e in r["err"] if "(limit" in e]
        self.assertEqual(over, [])

    @needs.tools("LIBRARY_SHARC")
    # TRLC-LINKS: REQ-SND-082
    def test_a_complete_chain_fits_the_unit(self):
        for places, stereo in (complete.CHAIN, None), (complete.SHIFTED, None), (complete.WIDE, "amp"):
            complete.place(self.chain(places), stereo)

    @needs.tools("LIBRARY_SHARC")
    # TRLC-LINKS: REQ-SND-082
    def test_a_second_run_of_the_amplifier_after_the_chord_shifter_is_refused(self):
        with self.assertRaisesRegex(sounds.BuildError, "processor time"):
            complete.place(self.chain(complete.SHIFTED), "amp")

    # TRLC-LINKS: REQ-SND-082, REQ-SND-804
    def incomplete(self, reason):
        """A part of the library may lack what a test needs; the whole of it may not."""
        if not PATHS:
            self.fail(reason)
        self.skipTest(reason)

    # TRLC-LINKS: REQ-SND-082
    def chain(self, places):
        needed = chain_sources(places)
        measured = chain_cycles(needed)
        chain = complete.dearest(complete.loaded(measured), places)
        if not needed <= measured.keys() or len(chain) < sum(count for _, _, count in places):
            self.incomplete("not every sound of the chain's classes is among the sounds")
        return chain

    # TRLC-LINKS: REQ-SND-082
    def test_a_sound_that_plays_a_response_counts_with_one(self):
        with_one, without = sounds.LIB / "cab/ircab.c", sounds.LIB / "cab/g112open.dsp"
        self.assertEqual(complete.loaded({with_one: 1000, without: 1000}),
                         {with_one: 1000 + complete.RESPONSE_CYCLES, without: 1000})

    # TRLC-LINKS: REQ-SND-082
    def test_the_dearest_sounds_make_the_chain(self):
        names = ["dynamics/gate", "dynamics/opto", "dynamics/fet", "dynamics/swell", "drive/a", "drive/b", "drive/c",
                 "amp/a", "cab/a", "eq/a", "modulation/a", "delay/a", "reverb/a", "reverb/b"]
        got = complete.dearest({Path(f"{n}.dsp"): cycles for cycles, n in enumerate(names)})
        self.assertEqual([str(p.with_suffix("")) for p in got],
                         ["dynamics/gate", "dynamics/fet", "drive/c", "drive/b", "amp/a", "cab/a", "eq/a",
                          "modulation/a", "delay/a", "reverb/b"])

    # TRLC-LINKS: REQ-SND-082
    def test_the_chord_shifter_has_a_chain_of_its_own(self):
        names = ["pitch/chord_shifter", "pitch/dual", "amp/a", "cab/a", "eq/a", "delay/a", "delay/b", "reverb/a"]
        got = complete.dearest({Path(f"{n}.dsp"): cycles for cycles, n in enumerate(names)}, complete.SHIFTED)
        self.assertEqual([str(p.with_suffix("")) for p in got],
                         ["pitch/chord_shifter", "amp/a", "cab/a", "delay/b", "reverb/a"])

    # TRLC-LINKS: REQ-SND-808
    def test_presets(self):
        self.assertEqual([f"{r['file']}: {e}" for r in reports()
                          for e in r.get("preset_faults", [])], [])

    # TRLC-LINKS: REQ-SND-809
    def test_building_blocks_match_their_references(self):
        self.assertEqual(blocks.main(), 0)

    # TRLC-LINKS: REQ-SND-824
    def test_no_two_sounds_are_the_same(self):
        present = {p.parent.name for p in check.sources(PATHS)}
        for cls in twins.CLASSES.keys() & present if PATHS else twins.CLASSES:
            with self.subTest(cls):
                self.assertEqual(twins.errors(cls), [])

    # TRLC-LINKS: REQ-SND-804, REQ-SND-894
    def test_an_amplifier_and_a_cabinet_are_as_loud_as_all_other_sounds(self):
        if not {"amp", "cab"} & {p.parent.name for p in check.sources(PATHS)}:
            self.incomplete("no amplifier or cabinet among the sounds")
        self.assertEqual(list(chain.uneven(chain.usual_chains(PATHS))), [])

    # TRLC-LINKS: REQ-SND-894
    def test_a_chain_stays_under_full_scale(self):
        if not chain.CLASSES & {p.parent.name for p in check.sources(PATHS)}:
            self.incomplete("no drive, amplifier or cabinet among the sounds")
        self.assertEqual(chain.errors(), [])

    # TRLC-LINKS: REQ-SND-812
    def test_state_is_placed(self):
        inside = {r["file"]: r["state"][0] for r in reports() if "state" in r}
        self.assertEqual({f: n for f, n in inside.items() if n > cost.INTERNAL}, {})

    # TRLC-LINKS: REQ-SND-816
    def test_instruments_play_notes(self):
        def played(r, q):
            yield from judge.instrument(q, r["cls"], r["limits"])
        self.assertEqual(judged(played, instruments=True), [])

    # TRLC-LINKS: REQ-SND-821
    def test_renders(self):
        with tempfile.TemporaryDirectory() as out:
            path = check.sources(PATHS)[0]
            report = check.check(path, check.arguments(["--render", out]))
            self.assertEqual(len(list(Path(out).glob("*.wav"))), report["presets"] + 1)


# TRLC-LINKS: REQ-SND-813
def weighed(taps, length):
    """The energy of {tap: height} between the corners of two filters of first order, 100 and 300 Hz."""
    low, bass, energy = 0.0, 0.0, 0.0
    to_300, to_100 = (1 - math.exp(-2 * math.pi * f / rig_of.FS) for f in (300, 100))
    for i in range(length):
        low += to_300 * (taps.get(i, 0) - low)
        bass += to_100 * (low - bass)
        energy += (low - bass) ** 2
    return energy


# TRLC-LINKS: REQ-SND-813
def passing(low, high):
    """The impulse response, 40 ms long, of a high-pass and a low-pass of first order."""
    to_high, to_low = (1 - math.exp(-2 * math.pi * f / rig_of.FS) for f in (high, low))
    top, bass, y = 0.0, 0.0, []
    for i in range(1920):
        top += to_high * ((i == 0) - top)
        bass += to_low * (top - bass)
        y.append(top - bass)
    return y


class Items(unittest.TestCase):
    """The modules that play an item of the user's library, with stand-ins for the engine."""

    # TRLC-LINKS: REQ-SND-813, REQ-SND-814
    def test_cabinet_plays_a_response_or_its_own_voice(self):
        with tempfile.TemporaryDirectory() as work:
            rig = rig_of.Rig(sounds.LIB / "cab/ircab.c", Path(work))
            impulse = [0.0] * 9600 + [0.1] + [0.0] * 4799
            played = rig.play(impulse, Response=1)[9600:]
            voice = rig.play(impulse)[9600:]
        # The stand-in's response exp(-0.02 i) cos(0.05 i): no latency, and the shape kept.
        self.assertGreater(abs(played[0]), 0.001)
        self.assertAlmostEqual(played[100] / played[0], 0.0384, delta=0.02)
        self.assertGreater(max(map(abs, voice)), 0.01)

    # TRLC-LINKS: REQ-SND-813, REQ-SND-897
    def test_cabinet_plays_every_tap_in_its_place(self):
        """The core runs the first taps and the accelerator the rest: no seam, no shift, and one fade."""
        impulse = [0.0] * 4800 + [0.1] + [0.0] * 7199
        for path in ("accelerator", "core alone"):
            with self.subTest(path), tempfile.TemporaryDirectory() as work:
                rig = rig_of.Rig(sounds.LIB / "cab/ircab.c", Path(work))
                absent = {} if path == "accelerator" else {"NO_ACCELERATOR": "1"}
                with mock.patch.dict(os.environ, absent):
                    one, whole, short = (rig.play(impulse, Response=k, Length=ms)[4800:]
                                         for k, ms in ((4, 40), (3, 40), (3, 20)))
                for length, played in ((1920, whole), (960, short)):
                    # Full up to seven eighths of the length, then a straight fall to 0 at its end; as
                    # strong as a single tap with the same energy from 100 to 300 Hz.
                    share = {i: min(1, (length - i) * 8 / length) for i in SINGLE if i < length}
                    size = math.sqrt(weighed(share, length) / weighed({0: 1}, 1500))
                    want = [sum(v * one[n - i] for i, v in share.items() if i <= n) / size
                            for n in range(len(played))]
                    self.assertLess(max(abs(a - b) for a, b in zip(played, want, strict=True)), 1e-5)

    @needs.tools("DSP_RENDER", "ENGINE_LDR")
    # TRLC-LINKS: REQ-SND-813
    def test_the_unit_plays_the_same_as_this_computer(self):
        """The built module on the engine image, with the accelerator of the DSP and an item that is too long."""
        source, taps = sounds.LIB / "cab/ircab.c", {*SINGLE, 1920, 3000, 5999}
        x = [0.0] * 24000 + [0.25] + [0.0] * 7199
        with tempfile.TemporaryDirectory() as work:
            want = rig_of.Rig(source, Path(work)).play(x, Response=3)
            got = on_unit.play(source, [0.5 * (i in taps) for i in range(6000)], x)
        error, delay = on_unit.apart(got, want)
        self.assertLess(error, 1e-3, f"at a delay of {delay} samples")

    # TRLC-LINKS: REQ-SND-813
    def test_nothing_of_the_old_response_sounds_after_a_new_one(self):
        """The player stops as the response changes, and the accelerator still works on the last block.

        Shown here and not on the engine image: there the reading of a response takes some 13 blocks, which
        hides a module that does not wait. An engine with more time to spare may read it within one block, as
        this harness does with IDLE_EVERY=0."""
        turn = rig_of.FS // 2 // 32 * 32
        x = [*rig_of.noise(-6)[:turn], *[0.0] * turn]
        with tempfile.TemporaryDirectory() as work:
            rig = rig_of.Rig(sounds.LIB / "cab/ircab.c", Path(work))
            with mock.patch.dict(os.environ, {"IDLE_EVERY": "0"}):
                y = rig.moved(x, [(turn, {"Response": 4})], Response=2)
        fade = 32
        self.assertTrue(all(abs(v) < 1e-6 for v in y[turn + fade :]))  # not a number is a failure too

    @needs.tools("DSP_RENDER", "ENGINE_LDR")
    # TRLC-LINKS: REQ-SND-813
    def test_the_unit_plays_a_response_that_is_chosen_while_it_plays(self):
        """After a new graph with another response, the unit sounds as if it had started with that one; a change
        in the graph that plays is refused, and the old response plays on."""
        source, start, n = sounds.LIB / "cab/ircab.c", rig_of.FS * 6 // 10, rig_of.FS // 10
        both = [[math.exp(-i / decay) * (0.5 if i % every < half else -0.5) for i in range(1920)]
                for decay, every, half in ((400, 7, 3), (700, 5, 2))]
        x = rig_of.noise(-20)[: rig_of.FS * 8 // 10]
        for play, plays in ((on_unit.play_two, both[1]), (on_unit.play_refused, both[0])):
            with self.subTest(play.__name__), tempfile.TemporaryDirectory() as work:
                path = Path(work, "response")
                path.write_bytes(array.array("f", plays).tobytes())
                with mock.patch.dict(os.environ, {"RESPONSE": str(path)}):
                    want = rig_of.Rig(source, Path(work)).play(x, Response=5)[start:][:n]
                self.assertLess(max(map(abs, want)), on_unit.CEILING / 2)  # louder, the unit would cut the peaks
                got = play(source, both, x)[start:][: 2 * n]
                error, delay = on_unit.apart(got, want)
                self.assertLess(error, 1e-3, f"at a delay of {delay} samples")

    # TRLC-LINKS: REQ-SND-813
    def test_cabinet_is_as_loud_as_those_of_the_library(self):
        """With the response of a cabinet of the library it is as loud as that cabinet, for a guitar or a bass."""
        with tempfile.TemporaryDirectory() as work:
            mine = rig_of.Rig(sounds.LIB / "cab/ircab.c", Path(work))
            for name in ("g412woody", "g412lead", "g112open", "g212stiff", "b115", "b410", "fullrange"):
                Path(work, name).mkdir()
                box = rig_of.Rig(sounds.LIB / f"cab/{name}.dsp", Path(work, name))
                response = [v * 1000 for v in box.play([0.0] * 4800 + [0.001] + [0.0] * 1919)[4800:]]
                path = Path(work, "response")
                path.write_bytes(array.array("f", response).tobytes())
                with self.subTest(name), mock.patch.dict(os.environ, {"RESPONSE": str(path)}):
                    x = chain.phrase("bass" if name in chain.BASSES else "guitar")
                    got, want = (loudness.loudness(y) for y in (mine.play(x, Response=5), box.play(x)))
                    self.assertAlmostEqual(got, want, delta=2)

    # TRLC-LINKS: REQ-SND-813
    def test_cabinet_is_as_loud_with_other_kinds_of_response(self):
        """Nothing like a guitar cabinet: a chord is as loud as with one tap alone, to 4 dB."""
        chord = rig_of.strum()
        with tempfile.TemporaryDirectory() as work:
            rig, path = rig_of.Rig(sounds.LIB / "cab/ircab.c", Path(work)), Path(work, "response")
            level = {}
            for kind, (low, high) in {"flat": (1, 24000), "bass": (50, 800), "bright": (250, 9000)}.items():
                path.write_bytes(array.array("f", passing(low, high)).tobytes())
                with mock.patch.dict(os.environ, {"RESPONSE": str(path)}):
                    level[kind] = rig_of.power(rig.play(chord, Response=5))
        for kind in ("bass", "bright"):
            self.assertAlmostEqual(level[kind], level["flat"], delta=4, msg=kind)

    # TRLC-LINKS: REQ-SND-813
    def test_cabinet_is_as_loud_with_any_response(self):
        with tempfile.TemporaryDirectory() as work:
            rig = rig_of.Rig(sounds.LIB / "cab/ircab.c", Path(work))
            level = [rig_of.rms(rig.play(rig_of.noise(-12), Response=k)) for k in (1, 2)]
        self.assertAlmostEqual(level[0], level[1], delta=0.01)  # the same one, eight times as strong

    # TRLC-LINKS: REQ-SND-813
    def test_cabinet_plays_from_its_first_block(self):
        """The engine calls idle() until it returns 0 before a graph goes live."""
        with tempfile.TemporaryDirectory() as work:
            rig = rig_of.Rig(sounds.LIB / "cab/ircab.c", Path(work))
            first = rig.play([0.1] * 64, Response=1)[:32]
        self.assertGreater(max(map(abs, first)), 0.01)

    # TRLC-LINKS: REQ-SND-813
    def test_cabinet_follows_its_length_while_it_plays(self):
        x = [0.0] * 38400 + [0.1] + [0.0] * 4799
        with tempfile.TemporaryDirectory() as work:
            rig = rig_of.Rig(sounds.LIB / "cab/ircab.c", Path(work))
            turned = rig.moved(x, [(19200, {"Length": 20})], Response=3)[38400:]
            started = rig.play(x, Response=3, Length=20)[38400:]
        self.assertLess(max(abs(a - b) for a, b in zip(turned, started, strict=True)), 1e-6)

    # TRLC-LINKS: REQ-SND-813
    def test_the_high_cut_of_the_cabinet_is_flat_up_to_its_corner(self):
        with tempfile.TemporaryDirectory() as work:
            rig = rig_of.Rig(sounds.LIB / "cab/ircab.c", Path(work))
            plain, cut = (rig_of.response(rig, (500, 2000, 8000), Response=4, size=0.1, **{"High Cut": f})
                          for f in (18000, 2000))
        # A second order Butterworth filter by the bilinear transform: -10 log(1 + r^4), r = tan(pi f / fs) by
        # that of the corner.
        for change, want in zip([b - a for a, b in zip(plain, cut, strict=True)], (0, -3, -25.7), strict=True):
            self.assertAlmostEqual(change, want, delta=1)

    # TRLC-LINKS: REQ-SND-815
    def test_amplifier_plays_a_model_down_to_the_lowest_string(self):
        with tempfile.TemporaryDirectory() as work:
            rig = rig_of.Rig(sounds.LIB / "amp/capture.c", Path(work))
            low, middle = (rig_of.rms(rig.play(rig_of.sine(f, -40), Model=1, Bass=0, Middle=0, Treble=0))
                           for f in (41, 400))
        self.assertAlmostEqual(low, middle, delta=1)

    # TRLC-LINKS: REQ-SND-815
    def test_amplifier_plays_the_model_between_input_and_tone(self):
        with tempfile.TemporaryDirectory() as work:
            rig = rig_of.Rig(sounds.LIB / "amp/capture.c", Path(work))

            def peak(level, **values):
                return max(map(abs, rig.play(rig_of.sine(100, level), Model=1, **values)[24000:]))
            quiet, driven, lifted = peak(-40), peak(-40, Input=24), peak(0, Bass=12)
        self.assertAlmostEqual(quiet, 0.01, delta=0.001)  # below the clipping of the stand-in, 0.25
        self.assertAlmostEqual(driven, 0.158, delta=0.01)  # the input control acts on what it hears
        self.assertGreater(lifted, 0.4)  # the tone controls act on what it plays

    # TRLC-LINKS: REQ-SND-814
    def test_amplifier_without_a_model_passes_the_input(self):
        with tempfile.TemporaryDirectory() as work:
            rig = rig_of.Rig(sounds.LIB / "amp/capture.c", Path(work))
            tone = rig_of.sine(440, -12)
            change = families.rms(rig.play(tone, Input=12)) - families.rms(tone)
        self.assertAlmostEqual(change, 0, delta=0.5)


if __name__ == "__main__":
    unittest.main()
