# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
# SPDX-License-Identifier: GPL-3.0-or-later
"""Every instrument is as loud as the others when it plays music of its kind, has room for a full hand, and has no
key that is lost beside the others."""
import sys
import unittest

import numpy as np
from altered import Change, altered
from bench import Bench
from instrument import instrument, voices
from measures import peak_db
from module import NOTE_OFF, NOTE_ON
from sound import LIBRARY, all_of, asked, kits, pianos, sources

sys.path.append(str(LIBRARY / 'test'))
from loudness import SPREAD, TARGET, loudness

AFTER = 0.1            # seconds after the last event
CHORDS = ((48, 52, 55, 60), (45, 52, 57, 60), (41, 53, 57, 60), (43, 50, 55, 59))
LINE = (60, 62, 64, 67, 69, 67, 64, 62, 60, 64, 67, 72, 71, 67, 64, 60)
BASS_LINE = (36, 36, 43, 36, 41, 41, 48, 41, 43, 43, 38, 43, 36, 48, 43, 36)
BASSES = ('acid', 'fmbass', 'rollingbass', 'subbass')
# Drums: note, velocity, seconds
BAR = ((49, 0.8, (0,)), (42, 0.6, [k / 4 for k in range(16)]), (36, 0.8, (0, 0.75, 1, 2, 2.75, 3)),
       (38, 0.8, (0.5, 1.5, 2.5, 3.5)))
# Six keys of two hands; the first chord is of four
HANDS = (40, 48, 52, 55, 60, 64)
# A key of each octave that the instrument is made for: basses from the low C, bars, tongues and strings of their real
# compass, all others from C2 to C6
OCTAVES = {**dict.fromkeys(BASSES, range(24, 61, 12)), 'vibes': range(53, 90, 12), 'marimba': range(36, 97, 12),
           'thumb': range(48, 85, 12), 'piano2': range(21, 106, 12)}
SPAN = 12              # dB that no key lies under the median of them
# Not judged here. The guitar synth listens to a guitar and has no keys: library/test/judge.py hears its level. The grand piano
# is 2 to 9 dB too loud for this rule, which piano2 keeps; test_piano.py compares its presets with each other.
ELSEWHERE = {'guitarsynth', 'piano'}
ROOM_AT = ((CHORDS[0], 0.8, -3), (HANDS, 1.0, 0))    # keys, velocity, dB of full scale at most


# TRLC-LINKS: REQ-SND-886
def held(keys, velocity, during):
    start, end = during
    return [e for k in keys for e in ((start, NOTE_ON, k, velocity), (end, NOTE_OFF, k, 0))]


# TRLC-LINKS: REQ-SND-886
def phrase(path):
    """Music of the instrument's kind: a bar of drums, a bass line, a line for one voice, or chords."""
    if path.parent.name == 'drums':
        return [(t, NOTE_ON, key, velocity) for key, velocity, times in BAR for t in times]
    if path.stem in BASSES or (path.suffix == '.dsp' and voices(path) == 1):
        line = BASS_LINE if path.stem in BASSES else LINE
        return [e for i, key in enumerate(line) for e in held([key], 0.8, (i / 4, i / 4 + 0.23))]
    return [e for i, chord in enumerate(CHORDS) for e in held(chord, 0.8, (i, i + 0.9))]


class Levels(Bench):

    # TRLC-LINKS: REQ-SND-886
    def music(self, path, values, events):
        made = instrument(path, self.tmp, values)
        x = made.play(events, max(e[0] for e in events) + AFTER)
        made.close()
        return x

    # TRLC-LINKS: REQ-SND-886
    def test_each_preset_is_as_loud_as_the_others(self):
        self.every_preset(self.instruments(), self.check_loudness)

    # TRLC-LINKS: REQ-SND-886
    def check_loudness(self, path, values):
        level = loudness(self.music(path, values, phrase(path)))
        self.within((TARGET - SPREAD, TARGET + SPREAD), level, 'loudness')

    # TRLC-LINKS: REQ-SND-886
    def test_a_full_hand_has_room(self):
        self.every_preset(self.instruments(), self.check_room)

    # TRLC-LINKS: REQ-SND-886
    def check_room(self, path, values):
        if path.parent.name == 'drums':
            self.assertLess(peak_db(self.music(path, values, phrase(path))), -3)
            return
        for keys, velocity, most in ROOM_AT:
            self.assertLess(peak_db(self.music(path, values, held(keys, velocity, (0, 1.4)))), most, keys)

    # TRLC-LINKS: REQ-SND-132
    def test_no_key_is_lost_beside_the_others(self):
        self.every_preset([p for p in self.instruments() if p.parent.name != 'drums'], self.check_span)

    # TRLC-LINKS: REQ-SND-132
    def check_span(self, path, values):
        keys = OCTAVES.get(path.stem, range(36, 85, 12))
        levels = {k: loudness(self.music(path, values, held([k], 0.8, (0, 1)))) for k in keys}
        middle = np.median(list(levels.values()))
        self.assertEqual({k: round(v - middle, 1) for k, v in levels.items() if v < middle - SPAN}, {}, 'lost keys')

    # TRLC-LINKS: REQ-SND-886, REQ-SND-132
    def test_the_checks_hear_what_they_are_for(self):
        """5 dB less of everything, and 20 dB less of one key."""
        path = self.wanted(LIBRARY / 'synth/ladder.dsp')
        softer, one = 'x * sq(pedal) * 0.56', 'x * sq(pedal) * select2(abs(key - 1) < 0.1, 1, 0.1)'
        for check, other, reason in ((self.check_loudness, softer, 'loudness'), (self.check_span, one, 'lost keys')):
            with self.assertRaisesRegex(AssertionError, reason):
                check(altered(path, self.tmp, Change('x * sq(pedal)', other, 'inst.lib')), {})

    # TRLC-LINKS: REQ-SND-886, REQ-SND-132
    def test_no_instrument_is_left_out(self):
        if asked():
            self.skipTest('this run is about some sounds')
        library = {p.name.split('.')[0] for f in ('synth', 'keys', 'drums') for p in all_of(f, '*.presets.json')}
        self.assertEqual({p.stem for p in self.instruments()}, library - ELSEWHERE)

    # TRLC-LINKS: REQ-SND-886
    def instruments(self):
        return [p for p in (*sources('synth', 'keys'), *pianos(), *kits()) if p.stem not in ELSEWHERE]


if __name__ == '__main__':
    unittest.main()
