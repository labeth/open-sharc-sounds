# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
# SPDX-License-Identifier: GPL-3.0-or-later
"""The library has a sound for every class that a module can have."""
import re
import unittest

from sound import LIBRARY

CLASSES = LIBRARY.parent / 'crates/soundpack/src/module.rs'


# TRLC-LINKS: REQ-SND-063
def module_classes():
    """The class names of the module format, from its reader."""
    names = re.search(r'CLASS\w*: \[&str; \w+\] = \[(.*?)\];', CLASSES.read_text(), re.S)
    return re.findall(r'"([\w-]+)"', names[1])


# TRLC-LINKS: REQ-SND-063
def used_classes():
    files = [p for end in ('*.dsp', '*.c') for p in LIBRARY.glob('*/' + end)]
    declared = (re.search(r'declare helix_class "([\w-]+)"', p.read_text()) for p in files)
    return {d[1] for d in declared if d}


class Classes(unittest.TestCase):

    # TRLC-LINKS: REQ-SND-063
    def test_every_class_has_a_sound(self):
        classes = module_classes()
        self.assertGreater(len(classes), 10)
        self.assertEqual(sorted(set(classes) - used_classes()), [])


if __name__ == '__main__':
    unittest.main()
