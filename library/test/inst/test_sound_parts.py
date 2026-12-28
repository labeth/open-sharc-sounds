# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
# SPDX-License-Identifier: GPL-3.0-or-later
"""Every part of every instrument is heard where sound_parts/*.json says, and is missed there when it is taken out.

So a part that is lost, weak or in another's place is found, and a part that adds nothing cannot stay."""
import re
import unittest

import sound_parts
from altered import Change, altered
from bench import Bench
from instrument import instrument
from sound import all_of, kits, sources

MISSED = 1           # dB that the level lies outside of its range without the part
# What makes or shapes the sound in a voice: each one belongs to a part
MAKERS = re.compile(r'\bin\.(saw|vco|tri|trip|syncp|opfb?|osc|cosc|formant|noise|ringc?|string|comb|mallet|struck|lp1c?'
                    r'|lp2|hp1c?|hp2|bp2|ladder|lfo|fall|decay|vtone|ensemble|strings3|tremolo1?|rotary)\b|: in\.sat\b')


# TRLC-LINKS: REQ-SND-885
def played():
    """The Faust sounds that take notes."""
    return (p for p in sources('synth', 'keys') if p.suffix == '.dsp' and 'declare nvoices' in p.read_text())


class Parts(Bench):

    # TRLC-LINKS: REQ-SND-885
    def heard_and_missed(self, path, line, other):
        """`other` is the sound without the part."""
        low, high = line['dB']
        here = sound_parts.level(sound_parts.note(instrument(path, self.tmp), line), line)
        self.within((low, high), here, line['part'])
        gone = sound_parts.level(sound_parts.note(instrument(other, self.tmp), line, sound_parts.NO_CONTROL), line)
        self.assertFalse(low - MISSED < gone < high + MISSED, '%s: %.2f without it' % (line['part'], gone))

    # TRLC-LINKS: REQ-SND-885
    def test_each_part_of_an_instrument_is_heard(self):
        for path in self.some(played()):
            for line in sound_parts.lines(path.parent.name)[path.stem]:
                with self.subTest(path.stem, part=line['part']):
                    self.heard_and_missed(path, line, sound_parts.without(path, self.tmp, line))

    # TRLC-LINKS: REQ-SND-885
    def test_no_part_of_an_instrument_is_without_a_line(self):
        for path in self.some(played()):
            source = re.sub('//.*', '', path.read_text())
            lines = sound_parts.lines(path.parent.name)[path.stem]
            own = [range(at, at + len(line['text'])) for line in lines for at in [source.index(line['text'])]]
            with self.subTest(path.stem):
                bare = [m[0] for m in MAKERS.finditer(source) if not any(m.end() - 1 in part for part in own)]
                self.assertEqual(bare, [])

    # TRLC-LINKS: REQ-SND-875, REQ-SND-885
    def test_every_row_of_a_drum_has_a_line_with_a_kit(self):
        lines = sound_parts.lines('drums')
        self.assertEqual({(line['table'], line['row']) for line in lines}, set(sound_parts.rows()))
        self.assertEqual({line['kit'] for line in lines}, {path.stem for path in all_of('drums', '*.c')})

    # TRLC-LINKS: REQ-SND-875, REQ-SND-885
    def test_each_row_of_a_drum_is_heard(self):
        rows, asked = sound_parts.rows(), {path.stem: path for path in self.some(kits())}
        for line in (line for line in sound_parts.lines('drums') if line['kit'] in asked):
            path, (file, table, silent) = asked[line['kit']], rows[line['table'], line['row']]
            with self.subTest(line['part']):
                self.heard_and_missed(path, line, altered(path, self.tmp, Change(table, silent, file)))


if __name__ == '__main__':
    unittest.main()
