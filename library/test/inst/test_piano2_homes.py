# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
# SPDX-License-Identifier: GPL-3.0-or-later
"""Which part of the grand piano plays a key: the one that it had while its string was free, else the next in turn. When
the pedal falls, every key that no finger holds is free for the other part. The piano does that in one plain loop, since
the block in which the pedal falls is the dearest one; here it has to give the same samples as the rule, key by key."""
import tempfile
import unittest

import numpy as np
from altered import Change, altered
from instrument import Piano
from module import CONTROL, NOTE_OFF, NOTE_ON, SUSTAIN
from sound import LIBRARY

PIANO = LIBRARY / 'keys/piano2.c'
SHORT = '''    uint32_t i;
    if (g->pedal >= PEDAL_DOWN) return;
    for (i = 0u; i < UNDAMPED - LOWEST; i++) {
        if (g->keys[i].held == 0u) g->keys[i].home = 0u;
    }
'''
RULE = Change(SHORT, '    int32_t i;\n    for (i = 0; i < (int32_t)KEYS; i++) home_clear(g, i + LOWEST);\n')
FAULTS = {'some keys left out': Change('i < UNDAMPED - LOWEST', 'i < 20u'),
          'no key is freed': Change('if (falls) homes_clear(g);', '(void)falls;')}
SECONDS = 6
EVENTS = 400


# TRLC-LINKS: REQ-SND-882
def passage(seed):
    """Half of the events strike a key, three of ten let one go, the others move the pedal."""
    rng = np.random.default_rng(seed)
    for t in np.sort(rng.uniform(0, SECONDS, EVENTS)):
        kind, note = rng.integers(10), int(rng.integers(21, 109))
        if kind < 5:
            yield t, NOTE_ON, note, float(rng.uniform(0.1, 1))
        elif kind < 8:
            yield t, NOTE_OFF, note, 0
        else:
            yield t, CONTROL, SUSTAIN, float(rng.choice([0, 0.5, 0.79, 0.8, 1]))


class Homes(unittest.TestCase):

    # TRLC-LINKS: REQ-SND-882
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.tmp = folder.name

    # TRLC-LINKS: REQ-SND-882
    def played(self, path, seed):
        made = Piano(path, self.tmp)
        self.addCleanup(made.close)
        return made.play(list(passage(seed)), SECONDS + 0.5)

    # TRLC-LINKS: REQ-SND-882
    def test_a_falling_pedal_frees_the_keys_that_no_finger_holds(self):
        rule = altered(PIANO, self.tmp, RULE)
        for seed in range(3):
            with self.subTest(seed=seed):
                heard = self.played(PIANO, seed)
                self.assertGreater(np.abs(heard).max(), 0.01)
                np.testing.assert_array_equal(heard, self.played(rule, seed))

    # TRLC-LINKS: REQ-SND-882
    def test_the_passages_show_a_key_that_is_not_freed(self):
        for fault, change in FAULTS.items():
            with self.subTest(fault):
                self.assertFalse(np.array_equal(self.played(PIANO, 0), self.played(altered(PIANO, self.tmp, change), 0)))


if __name__ == '__main__':
    unittest.main()
