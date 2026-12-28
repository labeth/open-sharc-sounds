# SPDX-License-Identifier: GPL-3.0-or-later
# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
"""How loud a sound is to the ear: the one measure for guitar sounds, effects and instruments.

ITU-R BS.1770-5 at 48 kHz: K weighting, the power of both channels added, blocks of 400 ms every 100 ms, a gate
at -70 LUFS and one 10 LU under the mean of what is left. Every sound of the library, played as it is meant to
be played, is within SPREAD of TARGET at its default."""
import math

import numpy as np
from scipy.signal import lfilter

TARGET, SPREAD = -23.0, 2.0
FS, BLOCK, HOP = 48000, 19200, 4800
SILENCE, UNDER_MEAN = -70.0, 10.0
# The head as a high shelf, then the ear's weaker bass (BS.1770-5, tables 1 and 2).
HEAD = ((1.53512485958697, -2.69169618940638, 1.19839281085285), (1, -1.69065929318241, 0.73248077421585))
EAR = ((1, -2, 1), (1, -1.99004745483398, 0.99007225036621))


# TRLC-LINKS: REQ-SND-804
def units(power):
    """LUFS of a power."""
    return -0.691 + 10 * math.log10(power)


# TRLC-LINKS: REQ-SND-804
def loudness(x):
    """LUFS of an array (2, n), or of (n,), which plays on both channels. ValueError if nothing is to be heard."""
    x = np.broadcast_to(np.asarray(x, dtype=float), (2, np.shape(x)[-1]))
    if x.shape[1] < BLOCK or not np.isfinite(x).all():
        raise ValueError("less than 400 ms, or a sample is not finite")
    weighted = lfilter(*EAR, lfilter(*HEAD, x))
    steps = np.concatenate(([0.0], np.cumsum((weighted**2).sum(axis=0))))
    starts = np.arange(0, x.shape[1] - BLOCK + 1, HOP)
    blocks = (steps[starts + BLOCK] - steps[starts]) / BLOCK
    blocks = blocks[blocks > 10 ** ((SILENCE + 0.691) / 10)]
    if not blocks.size:
        raise ValueError("nothing is over -70 LUFS")
    return units(blocks[blocks > blocks.mean() * 10 ** (-UNDER_MEAN / 10)].mean())
