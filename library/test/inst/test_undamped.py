# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
# SPDX-License-Identifier: GPL-3.0-or-later
"""Instruments without dampers ring on after the key, and end; the vibraphone has a damper bar.

A run of notes is played as soundc's allocator (crates/soundc/c/voices.h) gives out the voices: when all
of them sound, the oldest one is taken."""
import re
import unittest

import numpy as np
from bench import Bench
from measures import peak_db, rms_db
from sound import FS, LIBRARY

# Seconds after which the lowest and longest note at full velocity is under -60 dBFS, in every preset
ENDS = {
    'keys/marimba': 8,       # rosewood bars of the lowest octave ring for some seconds over their tubes
    'keys/thumb': 8,         # a long steel tongue on a box; the short ones stop within one second
    'keys/bells': 12,        # the tower bell of the largest preset; a real one rings longer still
    'synth/fmbell': 6,       # as long as a hand bell or a small gong
}
UNDER = -60                  # dBFS
DAMPED = 1.5                 # seconds after which the bar of the vibraphone has done that
STOLEN = 12                  # dB: a voice that a new note takes lies so far under what still sounds
SILENT = -100                # dBFS: a voice under it for 100 ms is free
KEYS = range(36, 97, 12)
RUN = (60, 62, 64, 65, 67, 69, 71, 72, 74, 76, 77, 79, 81, 83, 84, 86)
STEP, HELD = 0.1, 0.09       # sixteenths at 150 beats a minute


class Undamped(Bench):

    # TRLC-LINKS: REQ-SND-899
    def rest(self, voice, key, seconds):
        """What sounds after a short stroke; the shortest one leaves the longest rest."""
        voice.note(key, HELD, 1.0)
        return voice.release(seconds)

    # TRLC-LINKS: REQ-SND-899
    def test_each_note_ends_and_frees_its_voice(self):
        for name, seconds in ENDS.items():
            self.every_preset([LIBRARY / (name + '.dsp')], lambda path, values, t=seconds: self.check_end(path, values, t))

    # TRLC-LINKS: REQ-SND-899
    def check_end(self, path, values, seconds):
        for key in KEYS:
            x = self.rest(self.voice(path, values), key, 2 * seconds)
            self.assertLess(peak_db(x[:, seconds * FS:]), UNDER, key)
            self.assertLess(peak_db(x[:, -FS // 10:]), SILENT, key)

    # TRLC-LINKS: REQ-SND-899
    def test_they_ring_on_after_the_key(self):
        """That is what sets them apart: the longest note is still there after one second."""
        for name in ENDS:
            path = LIBRARY / (name + '.dsp')
            left = [peak_db(self.rest(self.voice(path, values), 36, 1.1)[:, FS:]) for values in self.settings(path).values()]
            self.assertGreater(max(left), -40, path.stem)

    # TRLC-LINKS: REQ-SND-871, REQ-SND-899
    def test_a_fast_run_loses_no_note_that_is_heard(self):
        self.every_preset([LIBRARY / (name + '.dsp') for name in ENDS], self.check_run)

    # TRLC-LINKS: REQ-SND-871, REQ-SND-899
    def check_run(self, path, values):
        """The voice that the next note takes is STOLEN dB or more under what still sounds."""
        voices = int(re.search(r'nvoices "(\d+)"', path.read_text())[1])
        notes = [self.rest(self.voice(path, values), key, voices * STEP + 0.05) for key in RUN]
        for now in range(voices, len(RUN)):
            parts = [notes[k][:, round(((now - k) * STEP - HELD) * FS):][:, :FS // 20] for k in range(now - voices, now)]
            self.assertLess(rms_db(parts[0]), rms_db(np.sum(parts, axis=0)) - STOLEN, RUN[now])

    # TRLC-LINKS: REQ-SND-899, REQ-SND-881
    def test_the_bar_of_the_vibraphone_damps_and_the_pedal_lifts_it(self):
        """The allocator keeps the gate of a voice open while the pedal is down."""
        self.every_preset([LIBRARY / 'keys/vibes.dsp'], self.check_bar)

    # TRLC-LINKS: REQ-SND-899, REQ-SND-881
    def check_bar(self, path, values):
        after = round(DAMPED * FS)
        damped = peak_db(self.rest(self.voice(path, values), 48, 2)[:, after:])
        s = self.voice(path, values)
        s.note(48, 0.5, 1.0)
        ringing = peak_db(s.run(2)[:, after:])
        self.assertLess(damped, UNDER)
        self.assertGreater(ringing, -35)


if __name__ == '__main__':
    unittest.main()
