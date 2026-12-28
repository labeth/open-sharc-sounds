# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
# SPDX-License-Identifier: GPL-3.0-or-later
"""With the pedal down more strings ring than the grand piano has voices and time for. What it leaves out is hardly
heard: each passage is compared with a piano that has a voice for every key and no limit of time."""
import re
import tempfile
import unittest
from itertools import pairwise

import numpy as np
from altered import Change, altered
from instrument import Piano
from module import CONTROL, NOTE_OFF, NOTE_ON, SUSTAIN
from sound import FS, LIBRARY

PIANO = LIBRARY / 'keys/piano2.c'
LOWEST, KEYS = 21, 88
BASS = LOWEST
STRETCH = 4800       # samples of a look at the spectrum
HEARD = -25          # dB: a semitone counts that is so much under the whole at most
LOST = 6             # dB that it may be too soft,
SHARE = 1            # and in % of the places that count it may be more
CHORD = [n for n in range(LOWEST, LOWEST + KEYS) if n % 12 in (0, 4, 7)]
CHANGES = [n for root in (0, 5, 7, 9, 2, 4) for n in range(24, 104) if (n - root) % 12 in (0, 4, 7, 11)]
# The notes and how many come in a second
PASSAGES = {'every key': (range(LOWEST, LOWEST + KEYS), 16), 'a chord up, down and up': (CHORD + CHORD[::-1] + CHORD, 14),
            'chords that change': (CHANGES, 16), 'a bass under an arpeggio': ([24, 36] + 5 * CHORD[13:22], 12)}


# TRLC-LINKS: REQ-SND-884
def semitones(x):
    """Energy of each key's semitone in each stretch."""
    f = np.fft.rfftfreq(STRETCH, 1 / FS)
    edges = 27.5 * 2 ** ((np.arange(KEYS + 1) - 0.5) / 12)
    looks = [x[:, i:i + STRETCH] * np.hanning(STRETCH) for i in range(0, x.shape[1] - STRETCH, STRETCH // 2)]
    power = [(np.abs(np.fft.rfft(look)) ** 2).sum(0) for look in looks]
    # wide enough for the two bins that a low key has
    return np.array([[p[(f >= a / 1.03) & (f < b * 1.03)].sum() for a, b in pairwise(edges)] for p in power]) + 1e-9


class Voices(unittest.TestCase):

    # TRLC-LINKS: REQ-SND-884
    @classmethod
    def setUpClass(cls):
        folder = tempfile.TemporaryDirectory()
        cls.addClassCleanup(folder.cleanup)
        cls.tmp = folder.name

    # TRLC-LINKS: REQ-SND-884
    def played(self, path, passage):
        notes, rate = PASSAGES[passage]
        made = Piano(path, self.tmp)
        self.addCleanup(made.close)
        made.turn('Room', 0)
        events = [(0, CONTROL, SUSTAIN, 1.0)]
        for k, n in enumerate(notes):
            events += [(k / rate, NOTE_ON, n, 0.7), ((k + 0.5) / rate, NOTE_OFF, n, 0)]
        return semitones(made.play(events, len(notes) / rate + 1.5))

    # TRLC-LINKS: REQ-SND-884
    def with_voices(self, count):
        """The piano with so many voices in each part."""
        path = PIANO
        for define in re.findall(r'#define VOICES \d+u.*\n', PIANO.read_text()):
            path = altered(path, self.tmp, Change(define, '#define VOICES %du\n' % count))
        return path

    # TRLC-LINKS: REQ-SND-884
    def boundless(self):
        budget = re.search(r'#define BUDGET .*', PIANO.read_text())[0]
        return altered(self.with_voices(90), self.tmp, Change(budget, '#define BUDGET 100000u'))

    # TRLC-LINKS: REQ-SND-884
    def test_no_note_is_lost_under_the_pedal(self):
        boundless = self.boundless()
        for passage in PASSAGES:
            with self.subTest(passage):
                every, left = self.played(boundless, passage), self.played(PIANO, passage)
                counts = every > every.sum(1, keepdims=True) * 10 ** (HEARD / 10)
                lost = 10 * np.log10(every[counts] / left[counts]) > LOST
                self.assertLess(100 * lost.mean(), SHARE)

    # TRLC-LINKS: REQ-SND-884
    def test_the_lowest_held_note_keeps_its_voice(self):
        """A soft bass is the first that would go when more keys than there are voices are struck hard over it. A finger
        or the pedal holds it. With few voices, so that they are all loud when the last key is struck."""
        few = self.with_voices(8)
        without = altered(few, self.tmp, Change('if (i != bass && ', 'if ('))
        over = [(1 + k / 40, NOTE_ON, n, 0.9) for k, n in enumerate(range(36, 72))]
        for how, holds in (('finger', []), ('pedal', [(0, CONTROL, SUSTAIN, 1.0), (0.5, NOTE_OFF, BASS, 0)])):
            with self.subTest(how):
                kept, lost = (self.bass(path, [*holds, (0, NOTE_ON, BASS, 0.2), *over]) for path in (few, without))
                alone = self.bass(few, [*holds, (0, NOTE_ON, BASS, 0.2)])
                self.assertLess(abs(kept - alone), 3)
                self.assertLess(lost, alone - 10)

    # TRLC-LINKS: REQ-SND-884
    def bass(self, path, events):
        """Level of the second partial of the bass, under all other notes, when these have been struck."""
        made = Piano(path, self.tmp)
        self.addCleanup(made.close)
        for name in ('Room', 'Resonance', 'Knock'):
            made.turn(name, 0)
        x = made.play(events, 4)[:, -FS:] * np.hanning(FS)
        f = np.fft.rfftfreq(FS, 1 / FS)
        return 10 * np.log10((np.abs(np.fft.rfft(x)) ** 2)[:, (f > 52) & (f < 58)].sum() + 1e-20)


if __name__ == '__main__':
    unittest.main()
