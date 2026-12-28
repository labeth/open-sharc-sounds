# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
# SPDX-License-Identifier: GPL-3.0-or-later
"""The instruments of the library on the PC: tuning, clicks, touch, aliasing, kits and silence.

  python3 -m unittest discover library/test/inst        needs faust, cc, numpy and scipy
"""
import unittest
from pathlib import Path

import numpy as np
from bench import Bench
from instrument import Kit
from measures import aliases, brightness, cents, click, partial, peak_db, treble
from module import NOTE_ON, drum_keys
from sound import BLOCK, FS, LIBRARY, Sound, hz, kits, meets, presets, sources

GUITAR_SYNTH = LIBRARY / 'synth/guitarsynth.dsp'
TUNE = 2                     # cents off the note: REQ-SND-870
CLICK = 6                    # dB of treble over that of a stroke or of the held note: REQ-SND-871
ALIAS = -40                  # dB between the harmonics of a high note: REQ-SND-873
SILENT, RELEASED = -80, 10   # dBFS after so many seconds: REQ-SND-876
INSTRUMENTS = [p for p in sources('synth', 'keys') if p != GUITAR_SYNTH]
# Controls that detune a note, move it, or ring at a pitch of their own on purpose
MOVING = ('Beat', 'Detune', 'Env Depth', 'Filter Env', 'Motion', 'Resonance', 'Rotor', 'Shimmer', 'Snap',
          'Spread', 'Sync Env', 'Vibrato')


class Instruments(Bench):

    # TRLC-LINKS: REQ-SND-870
    def sound(self, path, still=False, program='process'):
        s = Sound(path, self.tmp, program)
        self.addCleanup(s.close)
        if still:
            s.put({k: 0 for k in MOVING if k in s.zones})
        return s

    # TRLC-LINKS: REQ-SND-870
    def claiming(self, requirement):
        return self.some(p for p in INSTRUMENTS if meets(p, requirement))

    # TRLC-LINKS: REQ-SND-870
    def test_in_tune_over_five_octaves(self):
        for path in self.claiming('REQ-SND-870'):
            with self.subTest(path.stem):
                for note in range(36, 97, 12):
                    x = self.sound(path, still=True).note(note, 1.2)[0][9600:]
                    self.assertLess(abs(cents(x, hz(note))), TUNE, note)

    # TRLC-LINKS: REQ-SND-871
    def test_no_click_when_a_voice_is_released_or_stolen(self):
        for path in self.claiming('REQ-SND-871'):
            with self.subTest(path.stem):
                start = np.pad(self.sound(path).note(55, 0.1)[0], (480, 0))
                fresh = np.max(treble(start)[:880])
                s = self.sound(path)
                held, stolen, off = s.note(48, 1)[0], s.steal(55, 0.5)[0], s.release(0.5)[0]
                x = np.concatenate([held, stolen, off])
                self.assertLess(click(x, len(held), fresh), CLICK, 'stolen')
                self.assertLess(click(x, len(held) + len(stolen)), CLICK, 'released')

    # TRLC-LINKS: REQ-SND-871
    def test_a_low_note_takes_the_voice_of_a_high_one(self):
        for path in self.claiming('REQ-SND-871'):
            with self.subTest(path.stem):
                s = self.sound(path)
                high = peak_db(s.note(103, 0.02, 1.0))
                low = peak_db(self.sound(path).note(31, 0.5, 1.0))
                self.assertLess(peak_db(s.steal(31, 0.5, 1.0)), max(high, low) + 6)

    # TRLC-LINKS: REQ-SND-872
    def test_a_hard_touch_is_brighter_and_louder(self):
        for path in self.claiming('REQ-SND-872'):
            with self.subTest(path.stem):
                soft, hard = (self.sound(path).note(55, 0.4, v)[0] for v in (0.3, 1.0))
                self.assertGreater(peak_db(hard) - peak_db(soft), 6)
                self.assertGreater(brightness(hard[:6000]) - brightness(soft[:6000]), 0.1)

    # TRLC-LINKS: REQ-SND-873
    def test_aliasing_of_a_high_note(self):
        for path in self.claiming('REQ-SND-873'):
            with self.subTest(path.stem):
                s = self.sound(path, still=True)
                if 'Cutoff' in s.zones:  # an open filter hides nothing
                    s.put({'Cutoff': s.ranges['Cutoff'][1]})
                self.assertLess(aliases(s.note(96, 0.8)[0][14400:34400], hz(96)), ALIAS)

    # TRLC-LINKS: REQ-SND-876
    def test_silence_after_the_release(self):
        for path in self.some(INSTRUMENTS):
            with self.subTest(path.stem):
                s = self.sound(path)
                s.note(48, 1)
                self.assertLess(peak_db(s.release(RELEASED)[:, -BLOCK:]), SILENT)

    # TRLC-LINKS: REQ-SND-870
    def test_every_preset_sounds_and_stays_in_range(self):
        for path in self.some(INSTRUMENTS):
            for name, params in presets(path).items():
                with self.subTest('%s: %s' % (path.stem, name)):
                    s = self.sound(path)
                    s.put(params)
                    x = self.heard(path, params, np.concatenate([s.note(52, 1), s.release(0.3)], axis=1))
                    self.assertTrue(np.all(np.isfinite(x)))
                    self.assertGreater(peak_db(x), -30)
                    self.assertLess(peak_db(x), 3)

    # TRLC-LINKS: REQ-SND-870
    def test_effects_keep_the_pitch(self):
        x = 0.1 * np.sin(2 * np.pi * 300 * np.arange(FS) / FS) * np.ones((2, 1))
        for path in self.some(p for p in INSTRUMENTS if '\neffect ' in p.read_text()):
            with self.subTest(path.stem):
                y = self.sound(path, program='effect').run(1, x)[:, FS // 2:]
                self.assertLess(abs(partial(y[0], 300) - 300), 3)


class Kits(Bench):

    # TRLC-LINKS: REQ-SND-875
    def kit(self, path):
        k = Kit(path, self.tmp)
        self.addCleanup(k.close)
        return k

    # TRLC-LINKS: REQ-SND-875
    def test_every_general_midi_note_sounds_and_ends(self):
        for path, note in ((p, n) for p in self.some(kits()) for n in range(35, 82)):
            with self.subTest('%s %d' % (path.stem, note)):
                x = self.kit(path).play([(0, NOTE_ON, note, 0.9)], 12)
                self.within((-24, 3), peak_db(x), 'peak')
                self.assertLess(peak_db(x[:, -BLOCK:]), -60)

    # TRLC-LINKS: REQ-SND-875
    def test_the_page_shows_the_notes_that_the_kit_plays(self):
        """Its buttons are written beside the tables of the kit: a note with a button sounds, no other one does."""
        for path, note in ((p, n) for p in self.some(kits()) for n in range(20, 100)):
            with self.subTest('%s %d' % (path.stem, note)):
                x = self.kit(path).play([(0, NOTE_ON, note, 0.9)], 0.05)
                self.assertEqual(bool(x.any()), note in drum_keys(path))

    # TRLC-LINKS: REQ-SND-875
    def test_the_closed_hihat_and_the_pedal_end_the_open_one(self):
        for path, ends in ((p, n) for p in self.some(kits()) for n in (42, 44)):
            with self.subTest('%s %d' % (path.stem, ends)):
                k = self.kit(path)
                rings = k.play([(0, NOTE_ON, 46, 0.9)], 0.25)[:, -4800:]
                k.play([(0, NOTE_ON, ends, 0.3)], 0.12)
                self.assertLess(peak_db(k.run(0.05)), peak_db(rings) - 20)

    # TRLC-LINKS: REQ-SND-872
    def test_velocity_changes_the_level(self):
        for path, note in ((p, n) for p in self.some(kits()) for n in range(35, 82)):
            with self.subTest('%s %d' % (path.stem, note)):
                soft, hard = (peak_db(self.kit(path).play([(0, NOTE_ON, note, v)], 0.3)) for v in (0.3, 1.0))
                self.assertGreater(hard - soft, 3)


if __name__ == '__main__':
    unittest.main(argv=[Path(__file__).name])
