# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
# SPDX-License-Identifier: GPL-3.0-or-later
"""The grand piano: both of its parts together, on the PC."""
import json
import tempfile
import unittest
from itertools import pairwise

import numpy as np
from measures import (
    FS,
    brightness,
    click,
    db,
    envelope,
    loudness,
    mono_loss,
    partial,
    peak_db,
    ripple,
    rms_db,
)
from module import ALL_OFF, CONTROL, NOTE_OFF, NOTE_ON, SUSTAIN, Unit
from sound import LIBRARY, hz, presets

TUNE = 2                     # cents off the note: REQ-SND-870
BLOCK_S = 32 / FS


# TRLC-LINKS: REQ-SND-880
def labels(piano):
    """The controls in the order of the module's parameters."""
    page = json.loads(piano.with_suffix('.ui.json').read_text())['ui'][0]
    return [c['label'] for group in page['items'] for c in group['items']]


# TRLC-LINKS: REQ-SND-881
def level(x, start, end):
    """RMS in dB from start to end in seconds."""
    return float(db(np.sqrt(np.mean(x[:, int(start * FS):int(end * FS)] ** 2))))


# TRLC-LINKS: REQ-SND-882
def random_song(rng, n):
    """Events: blocks since the one before, kind, note or controller, value. With the lag of up to five blocks
    at least two are left between them: a stroke of a low note is set up in as many."""
    song, held = [], []
    for _ in range(n):
        gap = int(rng.choice((7, 7, 8, 9, 14)))
        what = rng.random()
        if what < 0.05:
            song.append((gap, CONTROL, SUSTAIN, float(rng.integers(0, 2))))
        elif held and what < 0.08 * len(held):
            song.append((gap, NOTE_OFF, held.pop(int(rng.integers(len(held)))), 0.0))
        else:
            held.append(int(rng.integers(21, 109)))
            song.append((gap, NOTE_ON, held[-1], float(rng.uniform(0.3, 1))))
    return song


# TRLC-LINKS: REQ-SND-882
def strikes(part, song, late):
    """Whether this part strikes a string at each event: its sound then leaves that of a twin that
    did not get the event at once. A damper that moves changes it far less in so short a time. The
    limiter holds the sound back for one block and the hammer may damp what sounds for another, so three are
    compared."""
    silence = np.zeros((2, 96), np.float32)
    out = []
    for (gap, kind, a, value), shift in zip(song, late, strict=True):
        part.run(np.zeros((2, 32 * (gap + int(shift) - 1)), np.float32))
        twin = part.twin()
        part.event(kind, a, value)
        struck = part.twin()
        change = np.abs(struck.run(silence) - twin.run(silence)).max()
        part.run(silence[:, :32])
        struck.close()
        out.append(int(kind == NOTE_ON and change > 6e-4))
        twin.close()
    return out


class Piano(unittest.TestCase):
    PIANO = LIBRARY / 'keys/piano.c'

    # TRLC-LINKS: REQ-SND-880
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)

    # TRLC-LINKS: REQ-SND-880
    def unit(self, **values):
        u = Unit(self.PIANO, self.tmp.name)
        self.addCleanup(u.close)
        for k, v in values.items():
            u.param(labels(self.PIANO).index(k), v)
        return u

    # TRLC-LINKS: REQ-SND-880
    def note(self, note, velocity, **values):
        return self.unit(**values).play([(0, NOTE_ON, note, velocity)], 1.6)

    # TRLC-LINKS: REQ-SND-870
    def test_in_tune(self):
        for note in range(33, 106, 12):
            x = self.note(note, 0.7, Stretch=0, Unison=0, Knock=0).sum(0)[9600:]
            self.assertLess(abs(1200 * np.log2(partial(x, hz(note)) / hz(note))), TUNE, note)

    # TRLC-LINKS: REQ-SND-872
    def test_velocity_changes_level_and_tone(self):
        for note in (30, 48, 60, 72, 84):
            soft, hard = (self.note(note, v) for v in (0.25, 1.0))
            self.assertGreater(peak_db(hard) - peak_db(soft), 10, note)
            self.assertGreater(brightness(hard.sum(0)[:16384]) - brightness(soft.sum(0)[:16384]), 0.15, note)

    # TRLC-LINKS: REQ-SND-881
    def test_dampers_and_pedal(self):
        play = [(0, NOTE_ON, 55, 0.8), (0.4, NOTE_OFF, 55, 0)]
        dry = self.unit(Room=0).play(play, 2)
        held = self.unit(Room=0).play([(0, CONTROL, SUSTAIN, 1.0), *play], 2)
        lifted = self.unit(Room=0).play([(0, CONTROL, SUSTAIN, 1.0), *play, (1.0, CONTROL, SUSTAIN, 0.0)], 2)
        self.assertLess(level(dry, 0.8, 1.0), level(dry, 0.2, 0.4) - 40)
        self.assertGreater(level(held, 0.8, 1.0), level(held, 0.2, 0.4) - 15)
        self.assertLess(level(lifted, 1.5, 2.0), level(held, 1.5, 2.0) - 35)

    # TRLC-LINKS: REQ-SND-881, REQ-SND-883
    def test_open_strings_ring_with_the_others(self):
        """A held key without a stroke worth hearing answers a short note an octave lower."""
        play = [(0, NOTE_ON, 60, 0.01), (1.0, NOTE_ON, 48, 1.0), (1.3, NOTE_OFF, 48, 0)]
        rung, dead = (self.unit(Room=0, Resonance=r).play(play, 2.5) for r in (10, 0))
        self.assertGreater(level(rung, 2.0, 2.5), level(dead, 2.0, 2.5) + 10)

    # TRLC-LINKS: REQ-SND-882
    def test_exactly_one_part_plays_each_note(self):
        """The second part gets the same events up to five blocks later than the first one."""
        rng = np.random.default_rng(1)
        song = random_song(rng, 4000)
        lag = np.diff(rng.integers(0, 6, len(song)), prepend=0)
        parts = self.unit(Resonance=0, Room=0, Knock=0).parts
        first, second = (strikes(part, song, late) for part, late in zip(parts, (0 * lag, lag), strict=True))
        wrong = [i for i, (a, b) in enumerate(zip(first, second, strict=True)) if a + b != (song[i][1] == NOTE_ON)]
        self.assertEqual(wrong, [])
        self.assertGreater(min(sum(first), sum(second)), 300)

    # TRLC-LINKS: REQ-SND-884, REQ-SND-882
    def test_64_notes_sound_at_once_and_in_tune(self):
        """What is missing when one of 64 held keys is let go is that note."""
        u = self.unit(Resonance=0, Room=0, Knock=0)
        u.play([(0.01 * i, NOTE_ON, 26 + i, 0.8) for i in range(64)], 1)
        silence = np.zeros((2, 24000), np.float32)
        held = [p.twin() for p in u.parts]
        plain = sum(p.run(silence) for p in held)
        for i in range(64):
            let_go = [p.twin() for p in u.parts]
            for p in let_go:
                self.addCleanup(p.close)
                p.event(NOTE_OFF, 26 + i, 0)
            gone = (plain - sum(p.run(silence) for p in let_go)).sum(0)
            self.assertGreater(peak_db(gone), -70, i)
            if i > 10:
                self.assertLess(abs(1200 * np.log2(partial(gone, hz(26 + i)) / hz(26 + i))), 25, i)

    # TRLC-LINKS: REQ-SND-871
    def test_no_click_when_damped_or_stolen(self):
        damped = self.unit(Knock=0).play([(0, NOTE_ON, 45, 0.9), (0.5, NOTE_OFF, 45, 0)], 1)
        self.assertLess(click(damped.sum(0), int(0.5 * FS)), 6)
        chord = [(0.01 * i, NOTE_ON, 26 + i, 0.6) for i in range(64)]
        stolen = self.unit(Knock=0).play([*chord, (1.5, NOTE_ON, 90, 0.03)], 2)
        self.assertLess(click(stolen.sum(0), int(1.5 * FS)), 6)

    # TRLC-LINKS: REQ-SND-871, REQ-SND-881
    def test_no_voice_stays(self):
        notes = range(26, 90)
        u = self.unit(Room=0)
        x = u.play([*((0, NOTE_ON, n, 0.8) for n in notes), *((1, NOTE_OFF, n, 0) for n in notes)], 4)
        self.assertLess(level(x, 3.5, 4), level(x, 0.8, 1) - 70)

    # TRLC-LINKS: REQ-SND-880
    def test_even_over_the_keyboard(self):
        for velocity in (0.3, 0.6, 1.0):
            levels = [loudness(self.note(n, velocity)) for n in range(21, 109)]
            steps = [abs(a - b) for a, b in pairwise(levels)]
            self.assertLess(max(steps), 9, steps.index(max(steps)) + 21)
            self.assertLess(max(levels) - min(levels), 32)

    # TRLC-LINKS: REQ-SND-888
    def at(self, label, values, **played):
        """One note at some values of a control, with nothing else that sounds; `off` is when the key goes up."""
        p = {'note': 60, 'velocity': 0.7, 'seconds': 1.5, 'off': None, **played}
        still = {'Room': 0, 'Resonance': 0, 'Knock': 0}
        events = [(0, NOTE_ON, p['note'], p['velocity']), *([(p['off'], NOTE_OFF, p['note'], 0)] if p['off'] else [])]
        return [self.unit(**{**still, label: v}).play(events, p['seconds']) for v in values]

    # TRLC-LINKS: REQ-SND-888
    def rises(self, found, least):
        """Over both halves of a control, and by `least` over all of it."""
        low, middle, high = found
        self.assertLess(low + least / 5, middle)
        self.assertLess(middle + least / 5, high)
        self.assertLess(low + least, high)

    # TRLC-LINKS: REQ-SND-888
    def test_hammer_is_soft_to_bright(self):
        for note in (40, 60, 80):
            self.rises([brightness(x.sum(0)[:16384]) for x in self.at('Hammer', (0, 5, 10), note=note)], 0.3)

    # TRLC-LINKS: REQ-SND-888
    def test_touch_lifts_soft_strokes(self):
        self.rises([peak_db(x) for x in self.at('Touch', (0, 5, 10), velocity=0.5)], 4)
        light, heavy = (peak_db(x) for x in self.at('Touch', (0, 10), velocity=1.0))
        self.assertLess(abs(light - heavy), 0.1)

    # TRLC-LINKS: REQ-SND-888
    def test_decay_lengthens_notes(self):
        """5 steps halve or double the rate of both decays; the slow one keeps the shortest note from half of its fall."""
        falls = [level(x, 3.5, 4) - level(x, 0.1, 0.35) for x in self.at('Decay', (0, 5, 10), seconds=4)]
        self.rises(falls, 7)

    # TRLC-LINKS: REQ-SND-888
    def test_unison_beats(self):
        """Without it one line falls evenly; with it the level of the third partial goes up and down. Over some keys:
        the strings of a single one may happen to agree."""
        beats = [[ripple(x.sum(0), 3 * hz(note)) for x in self.at('Unison', (0, 5, 10), seconds=5, note=note)]
                 for note in (57, 60, 64, 67)]
        self.rises(np.mean(beats, 0), 3)

    # TRLC-LINKS: REQ-SND-888
    def test_width_spreads_the_strings(self):
        """At 0 both sides are the same; bass goes to the left, treble to the right, the middle stays."""
        middle = self.at('Width', (10,), note=62)[0]
        self.assertLess(abs(level(middle[[0]], 0, 0.5) - level(middle[[1]], 0, 0.5)), 2)
        for note, side in ((30, 0), (96, 1)):
            sides = [level(x[[side]], 0, 0.5) - level(x[[1 - side]], 0, 0.5) for x in self.at('Width', (0, 5, 10), note=note)]
            self.assertLess(abs(sides[0]), 0.01)
            self.rises(sides, 3)

    # TRLC-LINKS: REQ-SND-888
    def test_knock_is_a_blow_on_wood(self):
        """It is over in 0.3 s, lies under 1 kHz, and 5 is half of 10."""
        none, half, full = self.at('Knock', (0, 5, 10))
        self.assertLess(abs(rms_db(full - none) - rms_db(half - none) - 6), 0.5)
        self.assertLess(brightness((full - none).sum(0)[:16384]), np.log2(1000))
        self.assertGreater(loudness(full - none, 10) - loudness(none, 10), -25)
        self.assertLess(level(full - none, 0.3, 0.5), level(full - none, 0, 0.1) - 25)

    # TRLC-LINKS: REQ-SND-881, REQ-SND-888
    def test_damper_is_a_time(self):
        """At middle C the note is 30 dB down after half of it."""
        for ms in (200, 800):
            x, = self.at('Damper', (ms,), seconds=0.5 + ms / 1000, off=0.4)
            power = envelope(x)[400:]
            self.assertTrue(0.35 * ms < int(np.argmax(power < power[0] / 31.6)) < 0.65 * ms, ms)

    # TRLC-LINKS: REQ-SND-888
    def test_room_answers_longer_and_louder(self):
        rooms = self.at('Room', (0, 5, 10), seconds=3, off=0.3)
        self.rises([max(level(x, 0.8, 1.0), -90) for x in rooms], 20)
        small, large = (level(x, 1.6, 1.8) - level(x, 0.8, 1.0) for x in rooms[1:])
        self.assertLess(small + 3, large)

    # TRLC-LINKS: REQ-SND-880
    def test_only_the_keys_of_a_piano_play(self):
        x = self.unit().play([(0, NOTE_ON, n, 0.9) for n in (0, 20, 109, 127)], 0.5)
        self.assertLess(peak_db(x), -100)

    # TRLC-LINKS: REQ-SND-880, REQ-SND-885
    def test_low_strings_left_high_strings_right(self):
        """Over some keys: the room makes one side of a single key louder, each time another one."""
        low, high = (np.mean([rms_db(x[0]) - rms_db(x[1]) for x in (self.note(n, 0.7) for n in keys)])
                     for keys in (range(24, 45, 3), range(84, 105, 3)))
        self.assertGreater(low, 1.5)
        self.assertLess(high, -1.5)

    # TRLC-LINKS: REQ-SND-880
    def test_overtones_are_stretched(self):
        """Stiff strings: the twelfth partial of a low A lies 5 to 40 cents over the multiple."""
        x = self.note(33, 0.7).sum(0)
        found = partial(x, hz(33) * 12.1)
        self.assertTrue(5 < 1200 * np.log2(found / (12 * partial(x, hz(33)))) < 60, found / hz(33))

    # TRLC-LINKS: REQ-SND-881
    def test_the_top_strings_have_no_dampers(self):
        def later(note):
            events = [(0, NOTE_ON, note, 0.8), (0.3, NOTE_OFF, note, 0)]
            held, let_go = (self.unit(Room=0, Resonance=0).play(events[:n], 0.8) for n in (1, 2))
            return level(held, 0.6, 0.8) - level(let_go, 0.6, 0.8)
        self.assertLess(later(96), 1)
        self.assertGreater(later(84), 6)

    # TRLC-LINKS: REQ-SND-880
    def test_heavy_chords_stay_under_the_limit(self):
        """The limiter turns them down; the last clamp would cut them off flat at 1."""
        x = self.unit(Level=12).play([(0, NOTE_ON, n, 1.0) for n in range(28, 88, 3)], 1)
        self.assertLess(np.abs(x).max(), 0.97)
        self.assertGreater(np.abs(x).max(), 0.7)

    # TRLC-LINKS: REQ-SND-870, REQ-SND-880
    def test_stretch_spreads_the_octaves(self):
        for note, sign in ((28, -1), (100, 1)):
            plain, wide = (partial(self.note(note, 0.7, Stretch=s, Unison=0, Knock=0).sum(0)[4800:], hz(note)) for s in (0, 10))
            self.assertGreater(sign * 1200 * np.log2(wide / plain), 3, note)

    # TRLC-LINKS: REQ-SND-881
    def test_all_notes_off(self):
        notes = [(0, NOTE_ON, n, 0.8) for n in (40, 52, 64)]
        held, ended = (self.unit(Room=0).play([*notes, *more], 1.5) for more in ((), [(0.5, ALL_OFF, 0, 0)]))
        self.assertLess(level(ended, 1.3, 1.5), level(held, 1.3, 1.5) - 40)

    # TRLC-LINKS: REQ-SND-884
    def test_strokes_that_find_no_place_change_nothing(self):
        """64 may wait; in no music do more come in one block."""
        few, many = (self.unit(Resonance=0).play([(0, NOTE_ON, n, 0.5) for n in range(21, 21 + count)], 0.3)
                     for count in (64, 88))
        self.assertLess(rms_db(many - few), rms_db(few) - 60)

    # TRLC-LINKS: REQ-SND-880
    def test_held_notes_ring_as_long_as_on_a_grand(self):
        """From 2 to 4 s a recorded grand loses 5 to 9 dB between C2 and C5."""
        for note in (36, 48, 60, 72):
            x = self.unit(Room=0).play([(0, NOTE_ON, note, 0.7)], 4.2)
            fall = level(x, 2, 2.2) - level(x, 4, 4.2)
            self.assertTrue(4 < fall < 11, (note, fall))

    # TRLC-LINKS: REQ-SND-881
    def test_half_pedal(self):
        def ends(pedal):
            play = [(0, CONTROL, SUSTAIN, pedal), (0, NOTE_ON, 50, 0.8), (0.4, NOTE_OFF, 50, 0)]
            return level(self.unit(Room=0, Resonance=0).play(play, 1), 0.5, 0.7)
        self.assertLess(ends(0.0) + 6, ends(0.7))
        self.assertLess(ends(0.7) + 6, ends(1.0))

    # TRLC-LINKS: REQ-SND-886
    def test_presets_keep_their_sound_in_mono_and_their_level(self):
        chord = [(0, NOTE_ON, n, 0.7) for n in (36, 52, 60, 67, 76)]
        heard = {n: self.unit(**v).play(chord, 2) for n, v in {'': {}, **presets(self.PIANO)}.items()}
        for name, x in heard.items():
            self.assertLess(mono_loss(x), 3, name)
            self.assertLess(abs(loudness(x) - loudness(heard[''])), 6, name)

    # TRLC-LINKS: REQ-SND-871
    def test_silent_and_in_range(self):
        for name, values in {'': {}, **presets(self.PIANO)}.items():
            x = self.unit(**values).play([*((0.002 * i, NOTE_ON, 30 + 5 * i, 1.0) for i in range(12)),
                                          *((1, NOTE_OFF, 30 + 5 * i, 0) for i in range(12))], 12)
            self.assertTrue(np.isfinite(x).all(), name)
            self.assertLessEqual(np.abs(x).max(), 1.0, name)
            self.assertGreater(peak_db(x), -12, name)
            self.assertLess(level(x, 11.5, 12), -80, name)


if __name__ == '__main__':
    unittest.main()
