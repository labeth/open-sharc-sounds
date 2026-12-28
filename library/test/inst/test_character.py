# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
# SPDX-License-Identifier: GPL-3.0-or-later
"""Every instrument is the one that its name promises, over its keys, velocities and presets."""
import unittest

import numpy as np
from bench import Bench
from measures import (
    cents,
    db,
    envelope,
    louder_at,
    lowest_period,
    mono_loss,
    peak_db,
    rate,
    rms_db,
    tone_change,
)
from promises import level_at
from sound import FS, LIBRARY, all_sources, hz
from test_instruments import GUITAR_SYNTH, INSTRUMENTS, MOVING
from traits import PARTIALS, TRAITS

ORGAN = LIBRARY / 'keys/drawbar.dsp'
FEET = {'Bar 16': 16, 'Bar 5 1/3': 16 / 3, 'Bar 8': 8, 'Bar 4': 4, 'Bar 2 2/3': 8 / 3, 'Bar 2': 2,
        'Bar 1 3/5': 8 / 5, 'Bar 1 1/3': 4 / 3, 'Bar 1': 1}
KEYS = (36, 48, 60, 72, 84)


class Character(Bench):

    # TRLC-LINKS: REQ-SND-885
    def test_every_instrument_has_its_traits_written_down(self):
        """Whatever this run has selected."""
        self.assertEqual({p.stem for p in all_sources('synth', 'keys') if p != GUITAR_SYNTH}, set(TRAITS))

    # TRLC-LINKS: REQ-SND-870, REQ-SND-885
    def test_octave(self):
        self.every(INSTRUMENTS, self.check_octave)

    # TRLC-LINKS: REQ-SND-870, REQ-SND-885
    def check_octave(self, path):
        """The lowest period; at the top a sub-octave may have faded."""
        period = TRAITS[path.stem].period
        still = {k: 0 for k in MOVING if k in self.voice(path).zones}
        for key in (60, 67, 72, 84):
            found = lowest_period(self.voice(path, still).note(key, 1)[0][9600:43000], hz(key))
            self.assertIn(found, {period, 1} if key == 84 else {period}, key)

    # TRLC-LINKS: REQ-SND-885
    def test_attack_and_decay(self):
        self.every(INSTRUMENTS, self.check_attack_and_decay)

    # TRLC-LINKS: REQ-SND-885
    def check_attack_and_decay(self, path):
        t = TRAITS[path.stem]
        levels = {key: envelope(self.voice(path).note(key, 2.1)) for key in KEYS}
        for key, level in levels.items():
            self.within(t.attack, int(np.argmax(level > level.max() / 2)), key)
        self.within(t.held, float(db(levels[60][1950:2050].max() / levels[60].max())), 'held')

    # TRLC-LINKS: REQ-SND-885
    def test_short_bodies_fade_faster(self):
        """Strings and bars that fade ring for a shorter time at the top."""
        self.every([p for p in INSTRUMENTS if TRAITS[p.stem].held[1] <= -10], self.check_fading)

    # TRLC-LINKS: REQ-SND-885
    def check_fading(self, path):
        low, high = (envelope(self.voice(path).note(key, 1.2)) for key in (43, 79))
        self.assertLess(db(high[1100] / high.max()), db(low[1100] / low.max()) - 3)

    # TRLC-LINKS: REQ-SND-872, REQ-SND-885
    def test_touch(self):
        self.every(INSTRUMENTS, self.check_touch)

    # TRLC-LINKS: REQ-SND-872, REQ-SND-885
    def check_touch(self, path):
        for key in KEYS:
            soft, middle, hard = (peak_db(self.voice(path).note(key, 0.5, v)) for v in (0.3, 0.6, 1.0))
            self.within(TRAITS[path.stem].touch, hard - soft, key)
            self.assertGreaterEqual(middle, soft - 1, key)
            self.assertGreaterEqual(hard, middle - 1, key)

    # TRLC-LINKS: REQ-SND-885
    def test_the_tone_darkens(self):
        self.every([p for p in INSTRUMENTS if TRAITS[p.stem].closes is not None], self.check_darkening)

    # TRLC-LINKS: REQ-SND-885
    def check_darkening(self, path):
        for key in (36, 48):
            change = tone_change(self.voice(path).note(key, 0.8, 0.9)[0])
            self.assertLess(change, -TRAITS[path.stem].closes, key)

    # TRLC-LINKS: REQ-SND-885
    def test_partials_of_struck_bodies(self):
        self.every([p for p in INSTRUMENTS if p.stem in PARTIALS], self.check_partial)

    # TRLC-LINKS: REQ-SND-885
    def check_partial(self, path):
        ratio, under = PARTIALS[path.stem]
        x = self.voice(path).note(60, 0.3, 0.9)[0][:8192]
        self.assertGreater(louder_at(x, ratio * hz(60), hz(60)), -under)

    # TRLC-LINKS: REQ-SND-885, REQ-SND-888
    def test_bend(self):
        self.every(INSTRUMENTS, self.check_bend)

    # TRLC-LINKS: REQ-SND-885, REQ-SND-888
    def check_bend(self, path):
        """Two semitones of bend are two semitones."""
        still = {k: 0 for k in MOVING if k in self.voice(path).zones}
        bent = self.voice(path, {**still, 'bend': 2}).note(60, 1)[0][9600:]
        self.assertLess(abs(cents(bent, hz(62))), 5)

    # TRLC-LINKS: REQ-SND-886, REQ-SND-133
    def test_every_preset_over_the_keyboard(self):
        self.every_preset(INSTRUMENTS, self.check_preset)

    # TRLC-LINKS: REQ-SND-886, REQ-SND-133
    def check_preset(self, path, values):
        for key in (40, 60, 80):
            s = self.voice(path, values)
            hard = self.heard(path, values, s.note(key, 1.2, 1.0))
            after = s.release(4)
            soft = self.heard(path, values, self.voice(path, values).note(key, 1.2, 0.4))
            self.assertGreater(peak_db(hard) - peak_db(soft), TRAITS[path.stem].touch[0] / 2 - 0.5, key)
            self.assertLess(mono_loss(hard), 3.5, key)
            self.assertLess(rms_db(after[:, -4800:]), rms_db(hard) - 20, key)

    # TRLC-LINKS: REQ-SND-885
    def test_low_notes_are_not_right_of_high_ones(self):
        self.every(INSTRUMENTS, self.check_sides)

    # TRLC-LINKS: REQ-SND-885
    def check_sides(self, path):
        still = {k: 0 for k in MOVING if k in self.voice(path).zones}
        low, high = (self.voice(path, still).note(key, 1) for key in (36, 84))
        self.assertGreater(leaning(high), leaning(low) - 0.2)
        self.within((-9, 9), leaning(low), 'low')
        self.within((-9, 9), leaning(high), 'high')

    # TRLC-LINKS: REQ-SND-885
    def test_an_ensemble_has_two_sides(self):
        self.every([p for p in INSTRUMENTS if 'Ensemble[' in p.read_text()], self.check_ensemble)

    # TRLC-LINKS: REQ-SND-885
    def check_ensemble(self, path):
        """Middle C stands in the middle, so what the sides do not share is the ensemble's."""
        alone, among = (alike(self.played(path, {'Ensemble': e}, note=60, seconds=2)) for e in (0, 10))
        self.assertGreater(alone, 0.99)
        self.assertLess(among, 0.95)

    # TRLC-LINKS: REQ-SND-885
    def test_each_drawbar_is_its_pitch(self):
        """An organ pipe of 8 feet sounds the key; the tempered wheels are up to 14 cents off a fifth or a third."""
        off = {**dict.fromkeys(FEET, 0), 'Percussion': 0, 'Key Click': 0}
        for bar, length in FEET.items():
            x = self.voice(ORGAN, {**off, bar: 8}).note(60, 1)[0][9600:]
            self.assertLess(abs(cents(x, hz(60) * 8 / length)), 15, bar)

    # TRLC-LINKS: REQ-SND-885
    def test_the_wheel_and_the_pressure_turn_the_rotor_from_slow_to_fast(self):
        def turning(**values):
            values = {**dict.fromkeys(FEET, 0), 'Bar 8': 8, 'Percussion': 0, 'Key Click': 0, **values}
            x = self.played(ORGAN, values, note=84, seconds=8)
            return rate(level_at(4)(x[0])[4 * FS:-FS // 5])
        for values, fast in (({}, False), ({'mod': 1}, True), ({'Pressure': 1}, True), ({'Rotor': 2}, True), ({'mod': 0.4}, False)):
            self.assertEqual(turning(**values) > 4, fast, values)


# TRLC-LINKS: REQ-SND-885
def alike(x):
    """The correlation of both sides."""
    return float(np.corrcoef(x)[0, 1])


# TRLC-LINKS: REQ-SND-885
def leaning(x):
    """How much louder the right side is, in dB."""
    return rms_db(x[1]) - rms_db(x[0])


if __name__ == '__main__':
    unittest.main()
