# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
# SPDX-License-Identifier: GPL-3.0-or-later
"""The portrait of a sound, for test_portraits.py: how loud it is in each band and moment of a few notes, on both sides.

portraits/*.json keep them. After a sound was changed on purpose

  python3 portraits.py ../../synth/twin.dsp

tells what became different, and writes the new portrait. The numbers belong into the message of the commit."""
import json
import sys
import tempfile
from itertools import pairwise
from pathlib import Path

import numpy as np
from instrument import instrument
from module import NOTE_OFF, NOTE_ON, drum_keys
from sound import FS, HERE, all_of, presets

EDGES = 30, 90, 180, 360, 720, 1440, 2900, 5800, 11600, 20000      # Hz
MOMENTS = (0, 0.05), (0.05, 0.25), (0.25, 0.6), (0.65, 1.1)        # s
HELD, WHOLE = 0.6, 1.1                                             # s
QUIET = -60                # dB under the loudest band of a note: nothing softer is looked at
NOTES = ((36, 0.9), (60, 0.4), (60, 0.9), (84, 0.7))               # of the default: key, velocity
MIDDLE = ((60, 0.7),)                                              # of a preset
STROKES = 0.4, 0.9
ALIKE = 1                  # dB that whole numbers of the same sound may be apart


# TRLC-LINKS: REQ-SND-885
def levels(x):
    """dB of each band in each moment, then the right side against the left and what the sides do not share."""
    found = []
    for a, b in MOMENTS:
        part = x[:, round(a * FS):round(b * FS)].astype(np.float64)
        sides = part[0], part[1], part[0] - part[1]
        # a stroke is loudest where it begins, so the window has no rise
        power = np.array([np.abs(np.fft.rfft(s * np.hanning(2 * len(s))[len(s):], FS)) ** 2 for s in sides]) / len(part[0])
        found.append([power[:2, low:high].sum() for low, high in pairwise(EDGES)] + [power[i].sum() for i in (0, 1, 2)])
    return 10 * np.log10(np.array(found) + 1e-9)


# TRLC-LINKS: REQ-SND-885
def portrait(x):
    """Whole numbers of dB. What is too soft beside the loudest band is all alike."""
    seen = levels(x)
    return np.round(np.maximum(seen, seen[:, :-3].max() + QUIET)).astype(int).tolist()


# TRLC-LINKS: REQ-SND-885, REQ-SND-886
def played(path):
    """(preset, key, velocity) of each note in the portraits of a sound; '' is the default."""
    if path.parent.name == 'drums':
        drums = {label: key for key, label in reversed(drum_keys(path).items())}
        notes = [(key, velocity) for key in sorted(drums.values()) for velocity in STROKES]
        middle = [(36, 0.7), (38, 0.7), (42, 0.7), (45, 0.7), (49, 0.7)]
    else:
        notes, middle = NOTES, MIDDLE
    return [('', *note) for note in notes] + [(name, *note) for name in presets(path) for note in middle]


# TRLC-LINKS: REQ-SND-885, REQ-SND-886
def portraits(path, tmp, changed=None):
    """{'preset, key, velocity': the portrait}, of the sound or of a changed copy of it, with the presets of the sound."""
    settings, found = {'': {}, **presets(path)}, {}
    for name, key, velocity in played(path):
        made = instrument(changed or path, tmp, settings[name])
        found['%s, %d, %.1f' % (name, key, velocity)] = portrait(
            made.play([(0, NOTE_ON, key, velocity), (HELD, NOTE_OFF, key, 0)], WHOLE))
        made.close()
    return found


# TRLC-LINKS: REQ-SND-885
def sitters(family):
    """The sounds of a family that have portraits: all but the synthesiser that listens to a guitar, which
    test_guitarsynth.py hears, and the two grand pianos, whose partials test_piano_partials.py compares with a recorded one."""
    return [path for path in all_of(family, '*.c' if family == 'drums' else '*.dsp') if path.stem != 'guitarsynth']


# TRLC-LINKS: REQ-SND-885
def kept(family):
    """{sound: its portraits}, from the file of the family."""
    return json.loads(file_of(family).read_text())


# TRLC-LINKS: REQ-SND-885
def file_of(family):
    return HERE / 'portraits' / (family + '.json')


# TRLC-LINKS: REQ-SND-885
def moved(old, new):
    """{note: (the most that a level changed, in dB; in how many places)} of the notes that differ by more than rounding."""
    changes = {note: np.abs(np.array(old[note]) - np.array(new[note])) for note in old.keys() & new.keys()}
    return {note: (int(d.max()), int((d > ALIKE).sum())) for note, d in changes.items() if d.max() > ALIKE}


# TRLC-LINKS: REQ-SND-885
def renew(path):
    """Writes the portraits of one sound; returns what became different."""
    family, file = path.parent.name, file_of(path.parent.name)
    all_kept = kept(family)
    with tempfile.TemporaryDirectory() as tmp:
        new = portraits(path, tmp)
    changes = moved(all_kept.get(path.stem, {}), new)
    all_kept[path.stem] = new
    file.write_text(block({stem: block({note: json.dumps(p, separators=(',', ':')) for note, p in notes.items()})
                           for stem, notes in sorted(all_kept.items())}) + '\n')
    return changes


# TRLC-LINKS: REQ-SND-885
def block(entries):
    """A JSON object with one entry on each line, so that a change of one note is a change of one line."""
    return '{\n' + ',\n'.join('%s: %s' % (json.dumps(name), text) for name, text in entries.items()) + '\n}'


if __name__ == '__main__':
    for name in sys.argv[1:]:
        print(name, renew(Path(name).resolve()))
