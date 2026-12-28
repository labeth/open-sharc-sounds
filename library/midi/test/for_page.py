# ENGMODEL-OWNER-UNIT: FU-SND-GUITAR-MIDI
# SPDX-License-Identifier: GPL-3.0-or-later
"""What the page of the studio is compared with: python3 for_page.py DIRECTORY [GUITARSET]

Writes the sound of played cases as 32-bit floats at 48 kHz (0.f32, 1.f32, ...) and cases.json with the events
that guitar-to-midi.c finds in each on the PC: samples, kind, note or semitones, velocity. With a directory of
the GuitarSet data set (recordings.py) two of its recordings follow."""
import json
import sys
from itertools import product
from pathlib import Path

import cases
from pluck import GUITAR
from recordings import files, load
from scoring import FS, Converter

SETS, STRINGS, RECORDED = ('phrase', 'solo', 'bend', 'repeat', 'soft'), (0, 3, 5), 2


# TRLC-LINKS: REQ-SND-788
def played():
    """The cases: of each set one on a low, a middle and a high string."""
    for name, string in product(SETS, STRINGS):
        found = cases.make(name, 1, GUITAR)
        yield found[string * len(found) // len(GUITAR)]


# TRLC-LINKS: REQ-SND-788
def recorded(directory):
    return [load(path) for path in files(Path(directory), proof=False)['solos'][:RECORDED]] if directory else []


# TRLC-LINKS: REQ-SND-788
def main(directory, recordings=None):
    out, converter, found = Path(directory), Converter(directory), []
    for i, case in enumerate([*played(), *recorded(recordings)]):
        (out / f'{i}.f32').write_bytes(case.x.astype('<f4').tobytes())
        events = [(round(e.t * FS), e.kind, e.value, e.velocity) for e in converter.events(case.x)]
        found.append({'name': case.name, 'events': events})
    (out / 'cases.json').write_text(json.dumps(found))


if __name__ == '__main__':
    main(*sys.argv[1:])
