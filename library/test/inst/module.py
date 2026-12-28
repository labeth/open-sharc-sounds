# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
# SPDX-License-Identifier: GPL-3.0-or-later
"""A C sound module on the PC. A whole-unit module is two of them: part 0 feeds part 1."""
import ctypes
import json
import subprocess
from copy import copy
from functools import cache
from pathlib import Path

import numpy as np
from sound import BLOCK, FS, HERE, HOST_FLAGS, LIBRARY, finite

ABI = LIBRARY.parent / 'crates/soundpack/abi'
NOTE_ON, NOTE_OFF, CONTROL, ALL_OFF = 1, 2, 4, 5
SUSTAIN = 64


# TRLC-LINKS: REQ-SND-880
@cache
def controls(path):
    """The controls and the buttons of a C sound, in the order of its page: a module knows a control by its place."""
    page = json.loads(path.with_suffix('.ui.json').read_text())['ui'][0]
    every = [c for group in page['items'] for c in group['items']]
    return [c for c in every if c['type'] != 'button'], [c for c in every if c['type'] == 'button']


# TRLC-LINKS: REQ-SND-875
def drum_keys(path):
    """The label of the drum that each General MIDI note of a kit plays: {note: label}."""
    keys = ((meta.get('midi', ''), drum['label']) for drum in controls(path)[1] for meta in drum['meta'])
    return {int(key.split()[1]): label for key, label in sorted(keys) if key}


class Part:
    """One image of a module."""
    HOST = 'module_host.c'

    # TRLC-LINKS: REQ-SND-880
    def __init__(self, path, tmp, part):
        so = Path(tmp) / ('%s-%s-%d.so' % (Path(self.HOST).stem, Path(path).stem, part))
        if not so.exists():
            subprocess.run(['cc', *HOST_FLAGS, '-I', str(ABI), '-I', str(LIBRARY / 'lib'),
                            '-Dhelix_part=%d' % part, '-DMODULE_C="%s"' % Path(path).resolve(),
                            str(HERE / self.HOST), '-o', str(so), '-lm'], check=True)
        self.lib = ctypes.CDLL(str(so))
        self.lib.module_new.restype = ctypes.c_void_p
        self.state = ctypes.c_void_p(self.lib.module_new())
        self.words = self.lib.module_words()

    # TRLC-LINKS: REQ-SND-880
    def close(self):
        self.lib.module_free(self.state)

    # TRLC-LINKS: REQ-SND-882
    def twin(self):
        other = copy(self)
        self.lib.module_twin.restype = ctypes.c_void_p
        other.state = ctypes.c_void_p(self.lib.module_twin(self.state))
        return other

    # TRLC-LINKS: REQ-SND-880
    def param(self, index, value):
        self.lib.module_param(self.state, index, ctypes.c_float(value))

    # TRLC-LINKS: REQ-SND-881
    def event(self, kind, a, value):
        self.lib.module_event(self.state, kind, a, ctypes.c_float(value))

    # TRLC-LINKS: REQ-SND-880
    def run(self, x):
        out = np.zeros_like(x)
        ptr = ctypes.POINTER(ctypes.c_float)
        self.lib.module_run(self.state, x.ctypes.data_as(ptr), out.ctypes.data_as(ptr), x.shape[1])
        return finite(out)


class Unit:
    """Both parts of a whole-unit module, with the same events."""

    # TRLC-LINKS: REQ-SND-882
    def __init__(self, path, tmp):
        self.parts = [Part(path, tmp, 0), Part(path, tmp, 1)]
        self.heard = None  # the last output of part 0 alone

    # TRLC-LINKS: REQ-SND-882
    def close(self):
        for p in self.parts:
            p.close()

    # TRLC-LINKS: REQ-SND-882
    def param(self, index, value):
        for p in self.parts:
            p.param(index, value)

    # TRLC-LINKS: REQ-SND-882
    def event(self, kind, a, value=0.0):
        for p in self.parts:
            p.event(kind, a, value)

    # TRLC-LINKS: REQ-SND-882
    def run(self, seconds):
        x = np.zeros((2, round(seconds * FS / BLOCK) * BLOCK), np.float32)
        self.heard = self.parts[0].run(x)
        return self.parts[1].run(self.heard)

    # TRLC-LINKS: REQ-SND-882
    def play(self, events, seconds):
        """events: (time, kind, a, value) in seconds."""
        out, now = [], 0.0
        for t, kind, a, value in sorted(events):
            if t > now:
                out.append(self.run(t - now))
                now = t
            self.event(kind, a, value)
        out.append(self.run(seconds - now))
        return np.concatenate(out, axis=1)
