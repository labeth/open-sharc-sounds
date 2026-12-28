# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
# SPDX-License-Identifier: GPL-3.0-or-later
"""Notes at the ends of the keyboard, the constant part of pulses, tied notes, and what a damper does."""
import unittest
from pathlib import Path

import numpy as np
from bench import Bench
from instrument import Voices
from measures import aliases, cents, db, partial
from module import NOTE_OFF, NOTE_ON
from sound import FS, LIBRARY, Sound, hz, meets, sources

LOWEST, HIGHEST = 21, 108    # the keys of a grand piano: A0 to C8
TUNE = 5                     # cents: at 27.5 Hz a hundredth of a hertz is most of one
CONSTANT = -50               # dB of the mean of a pulse against its peak
AT_ONCE = 10                 # cents off the new pitch 10 to 60 ms after an untied note
LONGER = 1                   # dB that a released note may lie over a held one
# dB between the harmonics while the overtone sounds, 50 ms. Before it was left out: -25 to -32 and -64 to -74
ALIAS = {'tine': -45, 'reed': -80}
PULSE = 'process = library("inst.lib").vco(1, %s, 110) <: _, _;\n'
ACID = LIBRARY / 'synth/acid.dsp'


# TRLC-LINKS: REQ-SND-929
def tenths(x):
    """dB of each tenth of a second but the first and the last one."""
    n = FS // 10
    return np.array([float(db(np.sqrt(np.mean(x[:, i:i + n] ** 2)))) for i in range(n, x.shape[1] - n, n)])


class Notes(Bench):

    # TRLC-LINKS: REQ-SND-926
    def claiming(self, requirement):
        return [p for p in sources('synth', 'keys') if meets(p, requirement)]

    # TRLC-LINKS: REQ-SND-926
    def test_strings_are_in_tune_down_to_the_lowest_key(self):
        # TRLC-LINKS: REQ-SND-926
        def check(path):
            for note in (LOWEST, 24, 28, 30):
                x = self.voice(path).note(note, 2.2)[0][9600:]
                self.assertLess(abs(cents(x, hz(note))), TUNE, note)
        self.every(self.claiming('REQ-SND-926'), check)

    # TRLC-LINKS: REQ-SND-927
    def test_a_pulse_has_no_constant_part(self):
        for width in (0.05, 0.125, 0.25, 0.35, 0.5):
            with self.subTest(width):
                path = Path(self.tmp) / ('pulse%d.dsp' % (1000 * width))
                path.write_text(PULSE % width)
                s = Sound(path, self.tmp)
                self.addCleanup(s.close)
                x = s.run(1.1)[0][4800:4800 + 110 * (FS // 110)]
                self.assertLess(db(np.mean(x)) - db(np.max(np.abs(x))), CONSTANT)
                self.assertAlmostEqual(float(np.ptp(np.clip(x, *np.percentile(x, (2, 98))))), 2, delta=0.1)

    # TRLC-LINKS: REQ-SND-928
    def test_only_tied_notes_slide(self):
        apart = [(0, NOTE_ON, 48, 0.7), (0.4, NOTE_OFF, 48, 0), (0.5, NOTE_ON, 60, 0.7)]
        tied = [(0, NOTE_ON, 48, 0.7), (0.5, NOTE_ON, 60, 0.7), (0.55, NOTE_OFF, 48, 0)]
        off = []
        for events in (apart, tied):
            s = Voices(self.wanted(ACID), self.tmp)
            self.addCleanup(s.close)
            for label, value in {'Slide': 1000, 'Resonance': 0, 'Env Depth': 0, 'Cutoff': 5000}.items():
                s.turn(label, value)
            x = s.play(events, 1.8)[0]
            part = x[round(0.51 * FS):round(0.61 * FS)]
            power = np.abs(np.fft.rfft(part * np.hanning(len(part)), 16 * len(part)))
            low = round(120 / FS * 16 * len(part))
            high = round(290 / FS * 16 * len(part))
            at = (low + np.argmax(power[low:high])) * FS / (16 * len(part))
            off.append(1200 * np.log2(at / hz(60)))
            self.assertLess(abs(1200 * np.log2(partial(x[round(1.55 * FS):], hz(60)) / hz(60))), 20)
        self.assertLess(abs(off[0]), AT_ONCE)
        self.assertLess(off[1], -300)

    # TRLC-LINKS: REQ-SND-929
    def test_no_note_is_longer_when_the_key_is_let_go(self):
        # TRLC-LINKS: REQ-SND-929
        def check(path):
            for note in (60, 84, HIGHEST):
                held, free = self.voice(path), self.voice(path)
                for s in (held, free):
                    s.put({k: s.ranges[k][1] for k in ('Damp', 'Damper', 'Release') if k in s.ranges})
                    s.note(note, 0.1)
                a, b = tenths(held.run(1.5)), tenths(free.release(1.5))
                heard = a > -90
                self.assertLess(np.max(b[heard] - a[heard], initial=-90), LONGER, note)
        self.every(self.claiming('REQ-SND-929'), check)

    # TRLC-LINKS: REQ-SND-930
    def test_the_highest_notes_bring_no_wrong_ones(self):
        # TRLC-LINKS: REQ-SND-930
        def check(path):
            for note in (110, 112, 116):
                s = self.voice(path)
                x = s.note(note, 0.3, 1.0)[0][:2400]
                self.assertLess(aliases(x, hz(note)), ALIAS[path.stem], note)
        self.every(self.claiming('REQ-SND-930'), check)


if __name__ == '__main__':
    unittest.main()
