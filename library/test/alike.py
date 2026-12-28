# SPDX-License-Identifier: GPL-3.0-or-later
# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
"""How much a module in the simulated DSP may differ from the same C built by gcc: for every stretch of the sound, the
level of its worst block of difference against the level of the stretch. A block, since a fault may last no longer and
would be lost in the mean of a stretch; rounding is about the same in all blocks.

The bars were set before the first comparison was run. They follow from how the two sides compute, not from what was
measured. Both compute in single precision, where one operation rounds by up to 2^-24 of its result, which is -144 dB.
They differ in that the compiler of the unit may sum in another order and divides by its own approximation, and in the
last bits of functions such as sin, exp and pow. No sound has a wider bar than its kind. One that cannot meet it is not
given another number: it is a finding, and somebody else than the author of this test judges it."""
from dataclasses import dataclass

import numpy as np

FS = 48000
BLOCK = 32
STEP = 150      # blocks of a stretch: 0.1 s

# Filters, saturation, gain control, short delays. A recursive filter keeps its rounding for as long as it rings:
# some thousand operations that round at random add up to 2^-24 * sqrt(thousands), -110 dB. A filter tuned far below
# the sample rate multiplies the rounding of its coefficients by up to some thirty. The studio's comparison of the
# same two kinds of arithmetic allows as much.
USUAL = -80
# Sounds that read a long line between two samples, at a place that moves. The place is itself a number in single
# precision: 48000 samples back it has steps of 2^-8 of a sample, and rounds by half of one. A sine of 1 kHz changes
# by 0.13 of its size from a sample to the next, so the reading is off by 0.13 * 2^-9, which is -72 dB, and what goes
# round in a feedback path is read again each time.
LONG = -60
LONG_KINDS = ("delay", "reverb", "pitch")
# A stretch counts as at least so much louder than nothing: this far below the loudest one up to then. What a filter
# still holds of a loud note rounds by the size of that note, not by the size of what is left of it.
QUIET = -30
# The unit gives nothing below the last of its 24 bits.
SILENT = -144
# What `level` says of a difference that is itself at SILENT, 3 dB above it for the floor that it adds: this block is
# equal. Else silence on both sides is held against silence, and differs by 0 dB.
EQUAL = SILENT + 10 * np.log10(2)
# A difference that adds up while nothing changes, though far below the bar, will pass it one day. So the same notes are
# compared under the same setting, early and late. Rounding that adds up at random grows by 10 dB in ten times the time.
GROWS = 12
SMALL = -110    # below this, growth is the rounding of a few operations
AGAIN = 8       # stretches after which the same notes come again
DEFAULTS = "the defaults"


@dataclass
class Hold:
    """A part of the performance that begins with a chord: its name, its first stretch and how many it has, and whether
    one setting stays in it. Where controls move all the time, a late chord has another setting than an early one."""
    name: str
    first: int
    stretches: int
    stays: bool = True


# TRLC-LINKS: REQ-SND-933
def bar(kind):
    """The largest difference in dB that a sound of this folder of the library may have."""
    return LONG if kind in LONG_KINDS else USUAL


# TRLC-LINKS: REQ-SND-933
def level(x, blocks=STEP):
    """The levels of the pieces of so many blocks of x (channels, samples) in dB, all channels together; what is left
    after the last whole stretch is not among them."""
    whole = x[:, :x.shape[1] // (STEP * BLOCK) * STEP * BLOCK]
    power = np.mean(whole.reshape(len(x), -1, blocks * BLOCK).astype(float) ** 2, axis=(0, 2))
    return 10 * np.log10(power + 10 ** (SILENT / 10))


# TRLC-LINKS: REQ-SND-933
def by_block(unit, pc):
    """How much each block differs, in dB against the stretch of the PC that it is in: (stretches, blocks); SILENT
    for a block that is equal."""
    if unit.shape != pc.shape:
        raise ArithmeticError(f"the unit gave {unit.shape}, the PC {pc.shape}")
    if not np.isfinite(pc).all():
        raise ArithmeticError("the PC's sound is not finite, so there is nothing to compare")
    loud = level(pc)
    against = np.maximum(loud, np.maximum.accumulate(loud) + QUIET)
    off = level(np.nan_to_num(unit - pc, nan=1e6, posinf=1e6, neginf=1e6), 1)
    off = off.reshape(-1, STEP)
    return np.where(off <= EQUAL, SILENT, off - against[:, None])


# TRLC-LINKS: REQ-SND-933
def apart(unit, pc):
    """How much the worst block of each stretch differs."""
    return by_block(unit, pc).max(axis=1)


# TRLC-LINKS: REQ-SND-933
def first_block(unit, pc, most):
    """The first block that differs by more than `most` dB, or None."""
    places = np.flatnonzero(by_block(unit, pc) > most)
    return int(places[0]) if len(places) else None


# TRLC-LINKS: REQ-SND-933
def pairs(holds):
    """(what it is, first stretch of the early notes, first stretch of the late ones): in every setting its first notes
    and its last, and the first of the defaults against the last of them, which has all other settings between. Late is
    early where a part has not the same notes twice under the same setting."""
    for h in holds:
        yield f"within {h.name}", h.first, h.first + (h.stretches // AGAIN * AGAIN - AGAIN if h.stays else 0)
    ends = [h for h in holds if h.name == DEFAULTS]
    if len(ends) > 1:
        yield f"from {DEFAULTS} at the beginning to those at the end", ends[0].first, ends[-1].first + ends[-1].stretches - AGAIN


# TRLC-LINKS: REQ-SND-933
def growth(unit, pc, holds):
    """(what it is, by how many dB the late notes differ more than the early ones); 0 for a tiny difference, None where
    the same notes do not sound twice under the same setting, so that nobody can say. Only stretches that sound count: in silence a difference
    that just leaves the floor is much against nothing."""
    found, loud = apart(unit, pc), level(pc)
    sounding = loud > max(loud) + QUIET
    for name, early, late in pairs(holds):
        before, after = (found[k:k + AGAIN][sounding[k:k + AGAIN]] for k in (early, late))
        if late <= early or not len(before) or not len(after):
            yield name, None
        else:
            yield name, max(*after, SMALL) - max(*before, SMALL)


# TRLC-LINKS: REQ-SND-933
def grown(unit, pc, holds):
    """(what is wrong because the difference grows, as texts; where nobody has looked for that)."""
    found = list(growth(unit, pc, holds))
    return ([f"the difference grows by {more:.1f} dB {name}" for name, more in found if more is not None and more > GROWS],
            [name for name, more in found if more is None])


# TRLC-LINKS: REQ-SND-933
def faults(unit, pc, kind):
    """What is wrong with the unit's sound, as texts; none if it is the PC's."""
    if max(level(pc)) <= SILENT / 2:
        return ["the PC gives silence, so nothing was compared"]
    found = apart(unit, pc)
    worst = int(np.argmax(found))
    texts = []
    if found[worst] > bar(kind):
        texts.append(f"stretch {worst} differs by {found[worst]:.1f} dB, allowed {bar(kind)}, "
                     f"from block {first_block(unit, pc, bar(kind))}")
    return texts
