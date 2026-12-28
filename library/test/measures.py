# SPDX-License-Identifier: GPL-3.0-or-later
# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
"""What heard.h measures of a played phrase, and how far apart two of them are."""

import math

QUIET = {"balance": -45, "course": -50}  # dB under the loudest: what is weaker counts as this


class Played:
    """A phrase through one setting: the balance of its third octaves and its level every 10 ms."""

    # TRLC-LINKS: REQ-SND-896
    def __init__(self, row):
        self.name = row["name"]
        self.balance = row["balance"]  # dB of each third octave from 60 Hz against all of them
        loudest = max(row["course"])
        self.course = [v - loudest for v in row["course"]]
        self.level = 10 * math.log10(sum(10 ** (v / 10) for v in row["course"]) / len(row["course"]))

    # TRLC-LINKS: REQ-SND-896
    def share(self, low, high):
        """dB of the third octaves from low to high Hz against the rest of the sound."""
        first, last = (round(3 * math.log2(f / 60)) for f in (low, high))
        part = sum(10 ** (v / 10) for v in self.balance[first : last + 1])
        return 10 * math.log10(part / (1 - part))

    # TRLC-LINKS: REQ-SND-808
    def distance(self, other):
        """dB between two settings after levelling: the larger of the differences in balance and in course."""
        return max(apart(getattr(self, k), getattr(other, k), floor) for k, floor in QUIET.items())


# TRLC-LINKS: REQ-SND-808
def apart(a, b, floor):
    """The effective difference of two rows of dB, whose values under the floor count as the floor."""
    squares = [(max(v, floor) - max(w, floor)) ** 2 for v, w in zip(a, b, strict=True)]
    return math.sqrt(sum(squares) / len(squares))
