# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
# SPDX-License-Identifier: GPL-3.0-or-later
"""No sound changes unnoticed: each one still looks like its portrait, in the default and in every preset.

The other tests ask whether a sound is what it says; this one asks whether it is the one that they were asked about."""
import unittest

import numpy as np
from altered import Change, altered
from bench import Bench
from portraits import kept, moved, played, portraits, sitters
from sound import LIBRARY, selected

FAMILIES = 'synth', 'keys', 'drums'
# An overtone at another pitch, and a control that does nothing and is up in some presets only
FAULTS = (('keys/tine.dsp', Change('ring = in.op(f, 6.27, 0)', 'ring = in.op(f, 7.9, 0)')),
          ('keys/harpsichord.dsp', Change('0.93 - 0.5 * lute', '0.93')))


class Portraits(Bench):

    # TRLC-LINKS: REQ-SND-885, REQ-SND-886
    def test_each_sound_looks_like_its_portrait(self):
        self.every([path for family in FAMILIES for path in sitters(family) if selected(path)], self.check_portrait)

    # TRLC-LINKS: REQ-SND-885, REQ-SND-886
    def check_portrait(self, path):
        old, new = kept(path.parent.name)[path.stem], portraits(path, self.tmp)
        self.assertEqual(old.keys(), new.keys())
        self.assertEqual(moved(old, new), {}, 'on purpose? See portraits.py')

    # TRLC-LINKS: REQ-SND-885
    def test_a_changed_sound_is_found(self):
        for name, fault in FAULTS:
            path = self.wanted(LIBRARY / name)
            with self.subTest(name):
                changed = portraits(path, self.tmp, altered(path, self.tmp, fault))
                self.assertTrue(moved(kept(path.parent.name)[path.stem], changed))

    # TRLC-LINKS: REQ-SND-885
    def test_every_portrait_has_a_sound_and_shows_something(self):
        for family in FAMILIES:
            found, sounds = kept(family), sitters(family)
            self.assertEqual(set(found), {path.stem for path in sounds})
            for path in sounds:
                self.check_kept(found[path.stem], path)

    # TRLC-LINKS: REQ-SND-885
    def check_kept(self, notes, path):
        self.assertEqual(len(notes), len(played(path)))
        for note, seen in notes.items():
            self.assertGreater(np.ptp(np.array(seen)), 20, (path.stem, note))


if __name__ == '__main__':
    unittest.main()
