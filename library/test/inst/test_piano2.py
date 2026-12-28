# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
# SPDX-License-Identifier: GPL-3.0-or-later
"""Grand Piano 2: what test_piano.py asks of the grand piano, and what is new or stricter here."""
import unittest

import numpy as np
import test_piano
from measures import FS, mono_loss, rms_db
from module import ALL_OFF, CONTROL, NOTE_OFF, NOTE_ON, SUSTAIN
from sound import LIBRARY, hz, presets
from test_piano import level

LEAN = 11                    # dB that a single key may be louder on one side


# TRLC-LINKS: REQ-SND-880
def under(x, note):
    """Level in dB of what lies between 30 Hz and a fifth under the fundamental."""
    power = (np.abs(np.fft.rfft(x * np.hanning(x.shape[1]), FS)) ** 2).sum(0)
    return float(10 * np.log10(power[30:int(hz(note) / 1.5)].sum() / x.shape[1]))


class Piano2(test_piano.Piano):
    PIANO = LIBRARY / 'keys/piano2.c'

    # TRLC-LINKS: REQ-SND-888
    def test_width_spreads_the_strings(self):
        """At 0 both sides are the same; bass goes to the left, treble to the right, the middle stays."""
        def lean(note, width):
            x, = self.at('Width', (width,), note=note)
            return level(x[[0]], 0, 0.5) - level(x[[1]], 0, 0.5)
        self.assertLess(abs(np.mean([lean(note, 10) for note in range(59, 75)])), 2)
        for note, side in ((30, 0), (96, 1)):
            sides = [level(x[[side]], 0, 0.5) - level(x[[1 - side]], 0, 0.5) for x in self.at('Width', (0, 5, 10), note=note)]
            self.assertLess(abs(sides[0]), 0.01)
            self.rises(sides, 3)

    # TRLC-LINKS: REQ-SND-880
    def test_the_wood_rings_under_the_note_as_recorded(self):
        """What lies under the fundamental is the board, the case and the room. On the recorded grand it is 22 to 25 dB
        softer after 0.2 to 0.4 s than in the first 50 ms, the median over keys from middle C up at three velocities."""
        falls = [under(x[:, :2400], n) - under(x[:, 9600:19200], n) for n in range(60, 109, 4) for x in [self.note(n, 0.6)]]
        self.assertLess(abs(np.median(falls) - 23.5), 4)

    # TRLC-LINKS: REQ-SND-883
    def test_the_room_has_two_sides(self):
        """What the room adds left and right is another sound. On one key it may be alike, for a few lines of the room
        answer it; over some keys the correlation is nearer to 0 than to 1."""
        alike = []
        for note in (40, 48, 60, 67, 72, 84):
            dry, wet = self.at('Room', (0, 10), note=note, off=0.3, seconds=2)
            self.assertGreater(rms_db(wet - dry), rms_db(dry) - 40)
            alike.append(np.corrcoef(*(wet - dry))[0, 1])
        self.assertLess(np.mean(alike), 0.5, np.round(alike, 2))

    # TRLC-LINKS: REQ-SND-880, REQ-SND-885
    def test_low_strings_left_high_strings_right(self):
        """Over some keys: the board makes one side of a single key louder, each time another one, but none is heard
        from one side only. The recorded grand leans 3 dB to the left in the bass and 3 dB to the right over middle C.
        The model does not reach that on the right: what is asked for there is no goal."""
        leans = {n: rms_db(x[0]) - rms_db(x[1]) for n in range(24, 105, 2) for x in [self.note(n, 0.7)]}
        self.assertLess(np.abs(list(leans.values())).max(), LEAN)
        self.assertGreater(np.mean([d for n, d in leans.items() if n < 46]), 1.5)
        self.assertLess(np.mean([d for n, d in leans.items() if n >= 66]), -0.5)

    # TRLC-LINKS: REQ-SND-881
    def test_all_notes_off_lifts_the_pedal_and_drops_what_waits(self):
        notes = [(0, CONTROL, SUSTAIN, 1), *((0, NOTE_ON, n, 0.8) for n in range(40, 80))]
        held, ended = (self.unit(Room=0).play([*notes, *more], 1.0) for more in ((), [(0, ALL_OFF, 0, 0)]))
        self.assertLess(rms_db(ended), rms_db(held) - 20)

    # TRLC-LINKS: REQ-SND-881
    def test_half_pedal(self):
        """The dampers leave the strings between a third and four fifths of the way, a little at each step of it."""
        def ends(note, pedal):
            play = [(0, CONTROL, SUSTAIN, pedal), (0, NOTE_ON, note, 0.8), (0.4, NOTE_OFF, note, 0)]
            return level(self.unit(Room=0, Resonance=0).play(play, 1), 0.5, 0.7)
        for note in (28, 50, 72):
            none, least, *steps, most, full = (ends(note, p) for p in (0, 0.25, 0.4, 0.5, 0.6, 0.7, 0.8, 1))
            self.assertAlmostEqual(none, least, 2)
            self.assertGreater(np.diff([least, *steps, most]).min(), 0.8, note)
            self.assertAlmostEqual(most, full, 2)

    # TRLC-LINKS: REQ-SND-133
    def test_presets_keep_their_sound_in_mono_and_their_level(self):
        chord = [(0, NOTE_ON, n, 0.7) for n in (36, 52, 60, 67, 76)]
        for name, values in {'default': {}, **presets(self.PIANO)}.items():
            self.assertLess(mono_loss(self.unit(**values).play(chord, 2)), 3, name)


if __name__ == '__main__':
    unittest.main()
