# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
# SPDX-License-Identifier: GPL-3.0-or-later
"""Whole instruments: a Faust sound with all of its voices, its allocator and its effect; a drum kit; the piano.

An event is (seconds, kind, a, value) as in module.py; TURN sets the control `a` to a value."""
import ctypes
import re
import subprocess
from pathlib import Path

import numpy as np
from module import NOTE_ON, Part, Unit, controls, drum_keys
from sound import (
    BLOCK,
    FAUST,
    FOLLOWED,
    FS,
    HERE,
    HOST_FLAGS,
    LIBRARY,
    Sound,
    finite,
    has_effect,
    includes,
)

ALLOCATOR = LIBRARY.parent / 'crates/soundc/c'
TURN = 100


# TRLC-LINKS: REQ-SND-886
def voices(path):
    """How many voices a Faust sound has."""
    return int(re.search(r'declare nvoices "(\d+)"', path.read_text())[1])


class Played:
    """What plays events: a subclass has event, turn and run."""

    # TRLC-LINKS: REQ-SND-886
    def play(self, events, seconds):
        """The first `seconds`. An event comes at the start of the block that it falls into."""
        out, now = [], 0
        for t, kind, a, value in sorted(events, key=lambda e: e[0]):
            at = round(t * FS / BLOCK)
            out.append(self.run((at - now) * BLOCK / FS))
            now = at
            if kind == TURN:
                self.turn(a, value)
            else:
                self.event(kind, a, value)
        out.append(self.run(seconds - now * BLOCK / FS))
        return np.concatenate(out, axis=1)


class Voices(Played):

    # TRLC-LINKS: REQ-SND-886
    def __init__(self, path, tmp):
        self.count = voices(path)
        c, so = (Path(tmp) / ('%s-all%s' % (path.stem, end)) for end in ('.c', '.so'))
        if not so.exists():
            subprocess.run([FAUST, '-lang', 'c', '-single', '-cn', 'snd', *includes(path), str(path), '-o', str(c)],
                           check=True)
            subprocess.run(['cc', *HOST_FLAGS, '-w', '-DHX_NV=%du' % self.count, '-DSOUND_C="%s"' % c, '-I', str(ALLOCATOR),
                            str(HERE / 'instrument.c'), '-o', str(so), '-lm'], check=True)
        self.lib = ctypes.CDLL(str(so))
        self.lib.instrument_new.restype = ctypes.c_void_p
        self.lib.instrument_zone.restype = ctypes.POINTER(ctypes.c_float)
        self.state = ctypes.c_void_p(self.lib.instrument_new())
        self.effect = Sound(path, tmp, 'effect') if has_effect(path) else None

    # TRLC-LINKS: REQ-SND-886
    def close(self):
        self.lib.instrument_free(self.state)
        if self.effect:
            self.effect.close()

    # TRLC-LINKS: REQ-SND-886
    def turn(self, label, value):
        for zone in (self.lib.instrument_zone(self.state, k, label.encode()) for k in range(self.count)):
            zone[0] = value
        if self.effect and label in self.effect.zones:
            self.effect.put({label: value})

    # TRLC-LINKS: REQ-SND-886
    def event(self, kind, a, value=0.0):
        self.lib.instrument_event(self.state, kind, a, ctypes.c_float(value))

    # TRLC-LINKS: REQ-SND-886
    def run(self, seconds):
        out = np.zeros((2, round(seconds * FS / BLOCK) * BLOCK), np.float32)
        self.lib.instrument_run(self.state, out.ctypes.data_as(ctypes.POINTER(ctypes.c_float)), out.shape[1])
        return self.effect.run(seconds, out) if self.effect else finite(out)


class Kit(Part, Played):
    """A drum kit. Its controls take some blocks to reach every drum, so it runs on for a moment after a change."""

    # TRLC-LINKS: REQ-SND-875
    def __init__(self, path, tmp):
        super().__init__(path, tmp, 1)
        self.ranges = {c['label']: (c['min'], c['max']) for c in controls(path)[0]}
        self.keys = {label: key for key, label in reversed(drum_keys(path).items())}

    # TRLC-LINKS: REQ-SND-888
    def put(self, values):
        for label, value in dict(values).items():
            self.turn(label, value)
        self.run(FOLLOWED)

    # TRLC-LINKS: REQ-SND-886
    def turn(self, label, value):
        self.param(list(self.ranges).index(label), value)

    # TRLC-LINKS: REQ-SND-875
    def strike(self, strokes):
        """strokes: {label of a drum: velocity}."""
        for label, velocity in strokes.items():
            self.event(NOTE_ON, self.keys[label], velocity)

    # TRLC-LINKS: REQ-SND-875
    def run(self, seconds):
        return Part.run(self, np.zeros((2, round(seconds * FS / BLOCK) * BLOCK), np.float32))


class Piano(Unit, Played):
    play = Played.play

    # TRLC-LINKS: REQ-SND-886
    def __init__(self, path, tmp):
        super().__init__(path, tmp)
        self.labels = [c['label'] for c in controls(path)[0]]

    # TRLC-LINKS: REQ-SND-886
    def turn(self, label, value):
        self.param(self.labels.index(label), value)


# TRLC-LINKS: REQ-SND-886
def instrument(path, tmp, values=()):
    """The instrument at some settings."""
    made = (Kit if path.parent.name == 'drums' else Piano if path.suffix == '.c' else Voices)(path, tmp)
    for label, value in dict(values).items():
        made.turn(label, value)
    made.run(FOLLOWED)
    return made
