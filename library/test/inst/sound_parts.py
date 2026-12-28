# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
# SPDX-License-Identifier: GPL-3.0-or-later
"""What each part of a sound adds, for test_sound_parts.py: a line of sound_parts/*.json names a part and one place in
the time and the spectrum of one note where it is heard, with the level there in dB under the whole note.

The part of a Faust sound is a piece of its source, and `without` is what stands there when it is taken out. The part of
a drum is a row of a table in lib/drums.h or lib/hand-drums.h, which then has no level."""
import contextlib
import json
import re

import numpy as np
from altered import Change, altered
from instrument import FOLLOWED
from module import NOTE_OFF, NOTE_ON
from sound import FS, HERE, LIBRARY

HELD, WHOLE = 0.6, 1.0       # seconds
FLOOR = -90
TABLES = ('drums.h', 'hand-drums.h')
TABLE = re.compile(r'static const (mode|burst|tone)_def (\w+)\[\w+\] = \{(.*?)\n?\};', re.S)
ROW = re.compile(r'\{[^{}]*\}')
LEVELS = {'mode': (2, 3), 'burst': (2, 3), 'tone': (4,)}

NO_CONTROL = (ValueError,)   # what turning a missing one raises


# TRLC-LINKS: REQ-SND-885
def lines(family):
    """{sound or table: its parts}"""
    return json.loads((HERE / 'sound_parts' / (family + '.json')).read_text())


# TRLC-LINKS: REQ-SND-885
def note(made, line, lost=()):
    """One note of an instrument, as a line of the table asks for it, and its end. With `lost` a control may be missing:
    a sound without the only part that uses it does not have it."""
    for label, value in line.get('settings', {}).items():
        with contextlib.suppress(*lost):
            made.turn(label, value)
    made.run(FOLLOWED)
    x = made.play([(0, NOTE_ON, line['key'], line['velocity']), (HELD, NOTE_OFF, line['key'], 0)], WHOLE)
    made.close()
    return x


# TRLC-LINKS: REQ-SND-885
def level(x, line):
    """dB of the line's stretch and band, under the whole note; `side` is what the channels do not share."""
    a, b = (round(ms * FS / 1000) for ms in line['ms'])
    channels = x[:1] - x[1:] if line.get('side') else x
    # a stroke is loudest where it begins, so a stretch from there on has its whole beginning
    taper = np.hanning(b - a) if a else np.hanning(2 * b)[b:]
    energy = (np.abs(np.fft.rfft(channels[:, a:b] * taper)) ** 2).sum(0) * 2 / (taper @ taper)
    f = np.fft.rfftfreq(b - a, 1 / FS)
    low, high = line['hz']
    return max(FLOOR, 10 * np.log10(energy[(f >= low) & (f < high)].sum() / (x.astype(np.float64) ** 2).sum() + 1e-12))


# TRLC-LINKS: REQ-SND-875
def silent(table, row):
    """The text of a table without the level of one row."""
    cells = row[0].strip('{} ').split(', ')
    for i in LEVELS[table[1]]:
        cells[i] = '0.0f'
    at = table.start(3) - table.start()
    return table[0][:at + row.start()] + '{ ' + ', '.join(cells) + ' }' + table[0][at + row.end():]


# TRLC-LINKS: REQ-SND-875
def rows():
    """{(table, number of the row): (file, text of the table, the same without this row)}"""
    tables = [(file, table) for file in TABLES for table in TABLE.finditer((LIBRARY / 'lib' / file).read_text())]
    return {(table[2], k): (file, table[0], silent(table, row))
            for file, table in tables for k, row in enumerate(ROW.finditer(table[3]))}


# TRLC-LINKS: REQ-SND-885
def without(path, tmp, line):
    """The sound without the part of a line."""
    return altered(path, tmp, Change(line['text'], line['without']))
