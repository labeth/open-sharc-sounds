# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
# SPDX-License-Identifier: GPL-3.0-or-later
"""library/keys/piano_partials.py on strings whose partials are known, and what the piano makes of its table. The
recordings are not in the repository."""
import re
import sys
import tempfile
import unittest
from itertools import pairwise

import numpy as np
from altered import Change, altered
from instrument import Piano
from measures import line
from module import NOTE_ON
from sound import FS, LIBRARY, hz

sys.path.append(str(LIBRARY / 'keys'))
import piano_partials as fit

HEADER = fit.HEADER.read_text()
DRY = {'Room': 0, 'Resonance': 0, 'Knock': 0, 'Unison': 0}


# TRLC-LINKS: REQ-SND-880
def string(note, stiff, partials):
    """5 s; partials: {number: (dB, first and second decay in dB/s, second level in dB)}"""
    t = np.arange(5 * fit.FS) / fit.FS
    f0 = 440 * 2 ** ((note - 69) / 12)
    x = 1e-5 * np.random.default_rng(1).standard_normal(len(t))
    for k, (level, fast, slow, late) in partials.items():
        part = 10 ** (late / 20)
        fall = (1 - part) * 10 ** (-fast * t / 20) + part * 10 ** (-slow * t / 20)
        x += 10 ** (level / 20) * fall * np.sin(2 * np.pi * f0 * k * np.sqrt(1 + stiff * k * k) * t)
    return x


# TRLC-LINKS: REQ-SND-880
def table():
    """The places where the notes begin, and the words of their partials."""
    return [[int(x, 0) for x in re.findall(r'0x[0-9a-f]+|\d+', re.search(name + r'\[\d+\] = \{(.*?)\}', HEADER, re.S)[1])]
            for name in ('measured_at', 'measured')]


class PianoPartials(unittest.TestCase):

    # TRLC-LINKS: REQ-SND-880
    def test_stretched_partials_are_found(self):
        _, seen = fit.frequencies(string(57, 4e-4, dict.fromkeys(range(1, 13), (-20, 20, 5, -15))), 57)
        self.assertEqual(list(seen), list(range(1, 13)))
        self.assertAlmostEqual(seen[12] / (220 * 12 * np.sqrt(1 + 4e-4 * 144)), 1, 3)

    # TRLC-LINKS: REQ-SND-880
    def test_both_decays_come_back(self):
        """Also with an expectation that is wrong, as the curves are for a single key: it pulls less than the recording."""
        truth = np.log([30, 4])
        for guess in (truth, np.log([25, 6])):
            pitch, (track,) = fit.tracks(string(57, 0, {1: (-10, 30, 4, -14)}), 57)
            curve = fit.median_of([fit.over_noise(track.levels)] * 2)
            level, *decays, late = fit.Decays(curve, fit.window_seconds(pitch), single=False).fitted(np.array([0, *guess, -14]))
            self.assertAlmostEqual(level, -10, delta=1)
            self.assertAlmostEqual(late, -14, delta=1.5)
            self.assertTrue((np.abs(decays - truth) < np.abs(guess - truth) / 2 + 0.05).all(), decays)

    # TRLC-LINKS: REQ-SND-880
    def test_the_table_has_the_shape_that_the_piano_reads(self):
        self.assertIn('wound[%d] = {' % fit.WOUND, fit.WOUND_HEADER.read_text())
        at, words = table()
        self.assertEqual((len(at), at[0], at[-1]), (31, 0, len(words)))
        self.assertTrue(all(a < b for a, b in pairwise(at)))
        self.assertGreater(sum(w & 255 != 0x80 for w in words), 1000)

    # TRLC-LINKS: REQ-SND-880
    def slow_levels(self, path, note):
        """Of the first four partials, when their fast decay is over."""
        with tempfile.TemporaryDirectory() as tmp:
            piano = Piano(path, tmp)
            for label, value in DRY.items():
                piano.turn(label, value)
            x = piano.play([(0, NOTE_ON, note, 0.7)], 4)[:, 3 * FS:].sum(0)
            piano.close()
        return np.array([line(x, k * hz(note)) for k in range(1, 5)])

    # TRLC-LINKS: REQ-SND-880
    def test_the_slow_decay_has_the_level_of_the_table(self):
        """Its highest byte, in quarters of a dB, against a piano whose partials all keep to the curves there."""
        at, words = table()
        with tempfile.TemporaryDirectory() as tmp:
            piano = LIBRARY / 'keys/piano2.c'
            smooth = altered(piano, tmp, Change('p.late = 0.25f * byte_of(measured[i], 3u);', 'p.late = 0.0f;'))
            notes = [36, 42, 48, 54, 60]
            found = np.concatenate([self.slow_levels(piano, n) - self.slow_levels(smooth, n) for n in notes])
        first = [at[(n - 21) // 3] for n in notes]
        asked = np.concatenate([np.array(words[i:i + 4], np.uint32).view(np.int8)[3::4] / 4 for i in first])
        self.assertGreater(np.std(asked), 2)
        self.assertLess(np.median(np.abs(found - asked)), 0.5, np.round(found - asked, 1))

    # TRLC-LINKS: REQ-SND-880
    def test_another_archive_is_refused(self):
        with self.assertRaises(SystemExit):
            fit.unpack(fit.HEADER, '/nowhere')

    # TRLC-LINKS: REQ-SND-880
    def test_the_header_keeps_its_text_and_takes_the_table(self):
        found = [fit.Fit(fit.Partial(note, 2, 100.0), 0, 0, 0, 0) for note in fit.NOTES]
        at, words = fit.packed(found, np.tile([1.0, -0.1, 0.1, -2.0], (len(found), 1)))
        self.assertEqual(at, list(range(0, 61, 2)))
        self.assertEqual(words[:2], [0x80, 0xf804fc04])
        new = fit.written(HEADER, {'measured_at': [str(i) for i in at], 'measured': ['0x%08xu' % w for w in words]})
        self.assertIn('measured_at[31] = {\n    0, 2, 4,', new)
        self.assertIn('measured[60] = {\n    0x00000080u, 0xf804fc04u,', new)
        self.assertEqual(new[:new.index('measured_at')], HEADER[:HEADER.index('measured_at')])
        new = fit.written(fit.WOUND_HEADER.read_text(), {'wound': ['1.00e-04f', '2.00e-04f']})
        self.assertIn('wound[2] = {\n    1.00e-04f, 2.00e-04f\n};', new)

    # TRLC-LINKS: REQ-SND-880
    def test_the_script_writes_the_header_as_it_stands(self):
        at, words = table()
        tables = {'measured_at': [str(i) for i in at], 'measured': ['0x%08xu' % w for w in words]}
        self.assertEqual(fit.written(HEADER, tables), HEADER)


if __name__ == '__main__':
    unittest.main()
