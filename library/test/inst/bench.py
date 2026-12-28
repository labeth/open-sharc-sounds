# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
# SPDX-License-Identifier: GPL-3.0-or-later
"""A test case that plays sounds of the library and closes them."""
import tempfile
import unittest

from sound import FOLLOWED, FS, Sound, asked, has_effect, presets, selected, written


class Bench(unittest.TestCase):

    # TRLC-LINKS: REQ-SND-885
    @classmethod
    def setUpClass(cls):
        folder = tempfile.TemporaryDirectory()
        cls.addClassCleanup(folder.cleanup)
        cls.tmp = folder.name

    # TRLC-LINKS: REQ-SND-885
    def every(self, paths, check):
        """Runs check(path) for each sound and goes on after a failure."""
        for path in self.some(paths):
            with self.subTest(path.stem):
                check(path)

    # TRLC-LINKS: REQ-SND-424
    def some(self, paths):
        """The sounds. Without any the test has compared nothing: it is skipped if this run is about others, else it fails."""
        found = list(paths)
        if not found:
            self.assertTrue(asked(), 'the library has no sound for this test')
            self.skipTest('no sound of this test has changed')
        return found

    # TRLC-LINKS: REQ-SND-424
    def wanted(self, path):
        """The sound, or the test is skipped because this run is about others."""
        if not selected(path):
            self.skipTest('%s has not changed' % path.stem)
        return path

    # TRLC-LINKS: REQ-SND-886
    def every_preset(self, paths, check):
        """Runs check(path, values) for the default and each preset of each sound."""
        for path, (name, values) in ((p, v) for p in self.some(paths) for v in self.settings(p).items()):
            with self.subTest('%s: %s' % (path.stem, name)):
                check(path, values)

    # TRLC-LINKS: REQ-SND-886
    def settings(self, path):
        return {'default': {}, **presets(path)}

    # TRLC-LINKS: REQ-SND-885
    def voice(self, path, values=()):
        s = Sound(path, self.tmp)
        self.addCleanup(s.close)
        s.put(dict(values))
        return s

    # TRLC-LINKS: REQ-SND-886
    def heard(self, path, values, voice):
        """The voice through the instrument's effect, where it has one."""
        if not has_effect(path):
            return voice
        s = Sound(path, self.tmp, 'effect')
        self.addCleanup(s.close)
        s.put({k: v for k, v in values.items() if k in s.zones})
        return s.run(voice.shape[1] / FS, voice)

    # TRLC-LINKS: REQ-SND-885, REQ-SND-886
    def played(self, path, values, **how):
        """A note of one voice through the instrument's effect; a control may belong to either of the two."""
        voice = self.voice(path)
        voice.put({k: v for k, v in values.items() if k in voice.zones or not has_effect(path)})
        voice.run(FOLLOWED)
        return self.heard(path, values, voice.note(**how))

    # TRLC-LINKS: REQ-SND-888
    def controls(self, path):
        """The range of each control; one that the compiler left out has no effect."""
        ranges = self.voice(path).ranges
        self.assertEqual(written(path) - set(ranges), set(), path.stem)
        return ranges

    # TRLC-LINKS: REQ-SND-885
    def within(self, bounds, value, what):
        self.assertTrue(bounds[0] <= value <= bounds[1], '%s: %.2f is not in %s' % (what, value, bounds))
