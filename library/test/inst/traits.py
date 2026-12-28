# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
# SPDX-License-Identifier: GPL-3.0-or-later
"""What makes each instrument the one that its name promises, at the default setting.

The bounds follow from the kind of instrument (a struck bar fades, an organ holds, a pad swells) and
not from a measurement of the sound: a sound outside of them is another instrument."""
from typing import NamedTuple


class Traits(NamedTuple):
    """period: of the wave, in periods of the key (2: an octave below it sounds as well).
    attack: milliseconds to half of the full level.
    held: dB after two seconds under the loudest moment, with the key down.
    touch: dB from velocity 0.3 to 1.
    closes: octaves by which the tone darkens in 0.6 s on low notes; None where nothing is promised."""
    period: int
    attack: tuple
    held: tuple
    touch: tuple
    closes: float | None = None


FAST, SWELL = (0, 20), (25, 600)
HOLDS, SETTLES, FADES, DIES = (-4, 0), (-14, -2), (-40, -10), (-140, -35)
# From velocity 0.3 to 1 a grand piano gains about 20 dB. Struck bodies come near that. Sounds that hold
# need less, or a soft part would vanish in a band; an organ's keys only switch.
NONE, SOME, WIDE = (-1, 3), (3.5, 14), (6, 18)

TRAITS = {
    'acid': Traits(1, FAST, SETTLES, SOME, 0.4),
    'brass': Traits(1, (5, 40), SETTLES, SOME),
    'breathpipe': Traits(1, (5, 50), HOLDS, SOME),
    'chiplead': Traits(1, FAST, SETTLES, SOME),
    'choir': Traits(1, SWELL, HOLDS, SOME),
    'filterpluck': Traits(2, FAST, DIES, WIDE, 0.1),
    'fmbass': Traits(2, FAST, (-25, -6), SOME, 0.05),
    'fmbell': Traits(2, FAST, FADES, WIDE, 0.8),
    'fourop': Traits(1, FAST, SETTLES, WIDE, 0.4),
    'glasspad': Traits(1, SWELL, SETTLES, SOME),
    'ladder': Traits(2, FAST, SETTLES, SOME, 0.4),
    'morph': Traits(1, FAST, SETTLES, SOME, 0.5),
    'phasebend': Traits(1, FAST, (-25, -5), SOME, 0.3),
    'pluckstring': Traits(1, FAST, (-60, -20), WIDE, 0.7),
    'rollingbass': Traits(1, (0, 300), (-12, 0), SOME),
    'sevensaws': Traits(1, FAST, (-18, -2), SOME),
    'stringmachine': Traits(1, SWELL, HOLDS, SOME),
    'subbass': Traits(1, FAST, HOLDS, SOME),
    'synclead': Traits(2, FAST, HOLDS, SOME, 0.1),
    'twin': Traits(2, FAST, SETTLES, WIDE, 0.3),
    'warmpad': Traits(2, (60, 800), (-14, 0), SOME),
    'bells': Traits(1, FAST, FADES, WIDE, 0.2),
    'combo': Traits(2, FAST, HOLDS, NONE),
    'drawbar': Traits(2, FAST, HOLDS, NONE),
    'funkstrings': Traits(1, FAST, (-60, -30), WIDE, 0.2),
    'harpsichord': Traits(1, FAST, FADES, NONE, 0.5),
    'marimba': Traits(1, FAST, DIES, WIDE, 0.2),
    'reed': Traits(1, FAST, FADES, WIDE, 0.1),
    'thumb': Traits(1, FAST, DIES, WIDE, 0.05),
    'tine': Traits(1, FAST, FADES, WIDE, 0.3),
    'vibes': Traits(1, FAST, FADES, WIDE, 0.2),
}

# Partials beside the harmonics of the key that tell a struck body or a pair of operators: ratio to the key and dB under it
PARTIALS = {'marimba': (3.93, 25), 'vibes': (3.98, 25), 'thumb': (6.27, 35), 'tine': (6.27, 45),
            'bells': (4.0, 25), 'fmbell': (4.5, 25)}
