# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
# SPDX-License-Identifier: GPL-3.0-or-later
"""One voice (or the whole kit) of a library sound, compiled by Faust and gcc, played from Python.

FAUST_C names the compiler. There is no default: a test by another Faust than the one meant would not say so.
"""
import ctypes
import json
import os
import re
import subprocess
from functools import cache
from pathlib import Path

import numpy as np

FS = 48000
BLOCK = 32
FOLLOWED = 0.05    # seconds until a sound has taken up its controls
HERE = Path(__file__).resolve().parent
LIBRARY = HERE.parents[1]
# How sounds are built for the PC. The unit's build (soundc) has -ffast-math: a shorter division and regrouped sums, each
# with a known bound. The PC does the arithmetic as written, without fused steps, on every computer. The two differ on
# purpose; test_on_unit.py shows that the difference stays small.
HOST_FLAGS = ('-O2', '-ffp-contract=off', '-shared', '-fPIC')
FAUST = os.environ['FAUST_C']


MAX_CONTROLS = 64    # as in host.c


class Controls(ctypes.Structure):
    _fields_ = (('label', ctypes.c_char_p * MAX_CONTROLS), ('zone', ctypes.POINTER(ctypes.c_float) * MAX_CONTROLS),
                ('lo', ctypes.c_float * MAX_CONTROLS), ('hi', ctypes.c_float * MAX_CONTROLS),
                ('n', ctypes.c_int))


# TRLC-LINKS: REQ-SND-870
def hz(note):
    return 440.0 * 2 ** ((note - 69) / 12)


# TRLC-LINKS: REQ-SND-424
def chosen(only, path):
    """Whether one of `only`, files or directories as seen from the repository, is or holds the sound."""
    return any(path.is_relative_to(LIBRARY.parent / o) for o in only)


# TRLC-LINKS: REQ-SND-424
@cache
def asked():
    """What LIBRARY_PATHS names. A run that would test nothing fails."""
    only = tuple(os.environ.get('LIBRARY_PATHS', '').split())
    if only and not any(chosen(only, u.with_suffix('').with_suffix(kind))
                        for u in LIBRARY.glob('*/*.presets.json') for kind in ('.dsp', '.c')):
        raise ValueError('LIBRARY_PATHS names no sound: ' + ' '.join(only))
    return only


# TRLC-LINKS: REQ-SND-424
def selected(path):
    """Whether LIBRARY_PATHS asks for the sound; without it all are."""
    return not asked() or chosen(asked(), path)


# TRLC-LINKS: REQ-SND-870
def all_sources(*folders):
    """The Faust sounds of some folders of the library."""
    return [p for f in folders for p in all_of(f, '*.dsp')]


# TRLC-LINKS: REQ-SND-870
def sources(*folders):
    """Those of them that are selected."""
    return [p for p in all_sources(*folders) if selected(p)]


# TRLC-LINKS: REQ-SND-875
def kits():
    """The drum kits that are selected; they are C."""
    return [p for p in all_of('drums', '*.c') if selected(p)]


# TRLC-LINKS: REQ-SND-880
def pianos():
    """The instruments of both DSPs that are selected; they are C too."""
    return [p for p in all_of('keys', '*.c') if selected(p)]


# TRLC-LINKS: REQ-SND-424
def all_of(folder, kind):
    found = sorted((LIBRARY / folder).glob(kind))
    if not found:
        raise ValueError('a folder without sounds: ' + folder)
    return found


# TRLC-LINKS: REQ-SND-870
def finite(x):
    """The samples, if every one is a number."""
    if not np.isfinite(x).all():
        raise ArithmeticError('a sample is not finite')
    return x


# TRLC-LINKS: REQ-SND-870
def meets(path, requirement):
    """Whether the sound's header claims a requirement; a few differ by design and say why."""
    with open(path) as fh:
        return requirement in ''.join(fh.readlines()[:4])


# TRLC-LINKS: REQ-SND-886
def has_effect(path):
    """Whether something comes after all of the voices."""
    return '\neffect = ' in path.read_text()


# TRLC-LINKS: REQ-SND-870
def presets(path):
    with open(path.with_suffix('.presets.json')) as fh:
        return {p['name']: p['params'] for p in json.load(fh)['presets']}


# TRLC-LINKS: REQ-SND-888
def written(path):
    """The controls that a sound's source names, those of the library included. Faust leaves out what has no effect."""
    text = path.read_text()
    found = set(re.findall(r'(?:hslider|nentry)\("\[\d+\]([^\[]+)\[', text))
    if 'in.envelope(' in text:
        found |= {'Attack', 'Decay', 'Sustain', 'Release'}
    if 'in.level' in text:
        found.add('Level')
    return found


# TRLC-LINKS: REQ-SND-885
def includes(path):
    """Where Faust looks for a sound's libraries: beside the sound first, for one that comes with its own. The last wins."""
    return '-I', str(LIBRARY / 'lib'), '-I', str(Path(path).resolve().parent)


class Sound:
    """A compiled sound. `program` is `process` or `effect`."""

    # TRLC-LINKS: REQ-SND-870
    def __init__(self, path, tmp, program='process'):
        name = '%s-%s' % (Path(path).stem, program)
        c, so = Path(tmp) / (name + '.c'), Path(tmp) / (name + '.so')
        if not so.exists():
            subprocess.run([FAUST, '-lang', 'c', '-single', '-cn', 'snd', '-pn', program, *includes(path),
                            str(path), '-o', str(c)], check=True)
            subprocess.run(['cc', *HOST_FLAGS, '-w',
                            '-DSOUND_C="%s"' % c, str(HERE / 'host.c'), '-o', str(so), '-lm'],
                           check=True)
        self.lib = ctypes.CDLL(str(so))
        self.lib.sound_new.restype = ctypes.c_void_p
        self.controls = Controls()
        self.dsp = ctypes.c_void_p(self.lib.sound_new(ctypes.byref(self.controls)))
        n = self.controls.n
        self.zones = {self.controls.label[i].decode(): self.controls.zone[i] for i in range(n)}
        self.ranges = {self.controls.label[i].decode(): (self.controls.lo[i], self.controls.hi[i])
                       for i in range(n)}
        self.inputs = self.lib.sound_inputs(self.dsp)

    # TRLC-LINKS: REQ-SND-870
    def close(self):
        self.lib.sound_free(self.dsp)

    # TRLC-LINKS: REQ-SND-870
    def set(self, **values):
        """Writes controls by label; `_` stands for a space."""
        self.put({k.replace('_', ' '): v for k, v in values.items()})

    # TRLC-LINKS: REQ-SND-870
    def put(self, values):
        for label, v in values.items():
            self.zones[label][0] = v

    # TRLC-LINKS: REQ-SND-870
    def run(self, seconds, x=None):
        """The next stereo stretch, rounded to whole blocks; x: the input channels."""
        n = round(seconds * FS / BLOCK) * BLOCK
        out = np.zeros((2, n), np.float32)
        x = np.zeros((max(1, self.inputs), n), np.float32) if x is None else x
        x = np.ascontiguousarray(x[:, :n], np.float32)
        if x.shape != (max(1, self.inputs), n):
            raise ValueError('the input has %s channels and samples, the sound takes %s' % (x.shape, (self.inputs, n)))
        ptr = ctypes.POINTER(ctypes.c_float)
        self.lib.sound_run(self.dsp, x.ctypes.data_as(ptr), out.ctypes.data_as(ptr), n)
        return finite(out)

    # TRLC-LINKS: REQ-SND-870
    def note(self, note, seconds, velocity=0.7):
        """Key down; the sound of `seconds`."""
        self.set(freq=hz(note), gain=velocity, gate=1)
        return self.run(seconds)

    # TRLC-LINKS: REQ-SND-871
    def release(self, seconds):
        self.set(gate=0)
        return self.run(seconds)

    # TRLC-LINKS: REQ-SND-871
    def steal(self, note, seconds, velocity=0.7):
        """The voice goes to another note as soundc does it: the gate is 0 for one block."""
        x = self.release(BLOCK / FS)
        return np.concatenate([x, self.note(note, seconds, velocity)], axis=1)
