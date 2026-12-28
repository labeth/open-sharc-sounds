# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
# SPDX-License-Identifier: GPL-3.0-or-later
"""Every instrument, kit and guitar to MIDI on the simulated unit: built by soundc, on the engine image, played by
note messages. What comes out of the unit is the wave that the PC gives.

A sound can be right on the PC and silent in the unit: a header that declares no events was such a fault. Noise and
slow movements run on from the moment a sound is loaded, so the PC waits before it plays: as long as the unit did,
which is one of WAITS, and any fault in the sound leaves a difference at every one of them. The two parts of the piano
get their notes in blocks of their own, so there it is the level that is compared.
Each sound takes half a minute and its build a minute or more (library/test/on_unit.py names the tools)."""
import sys
import unittest
from pathlib import Path

import numpy as np
from altered import Change, altered
from bench import Bench
from built import module
from instrument import Kit
from measures import rms_db
from module import NOTE_ON, Unit, drum_keys
from promises import guitar_string
from scipy.signal import correlate
from sound import BLOCK, FS, LIBRARY, hz, kits, pianos, sources

sys.path.append(str(LIBRARY / 'test'))
import needs
import on_unit

LOUD = 1.5                                  # dB between the levels of the piano
LATE = 0.006                                # seconds: the way of a message and the converters, at most
START = 0.06                                # seconds until the graph is live
INTO = 7                                    # samples: where in a block of the unit the guitar begins
KEY, VELOCITY = 60, 0.8
STROKE = 0.05                               # seconds from one drum to the next
WAITS = range(120)                          # blocks before the PC plays
SAME = -30                                  # dB: the difference in a stretch against the stretch, 0.3 dB of level
QUIET = -50                                 # dB: a stretch counts as at least so loud
OPEN = '0 both load 20\n%s0 1 graph_begin\n'
LOAD = '0 %s module %d %s\n'
OUT = '0 2 node 9 gain2 0 0 in=linkin0,linkin0 out=out6,out7\n0 2 graph_end\n'
ALONE = '0 1 graph_end\n0 2 graph_begin\n0 2 node 1 m1 1 0 in= out=out6,out7\n0 2 graph_end\n'
WHOLE = ('0 1 node 1 m1 1 0 in= out=linkout0,linkout1\n0 1 graph_end\n'
         '0 2 graph_begin\n0 2 node 1 m1 1 0 in=linkin0,linkin1 out=out6,out7\n0 2 graph_end\n')
LISTENS = '0 1 node 1 m1 0 0 in=in7 out=linkout0,g1\n0 1 graph_end\n0 2 graph_begin\n' + OUT
PLAYED = ('0 1 node 1 m1 0 0 in=in7 out=g0\n0 1 node 2 m2 1 0 in= out=linkout0,g1\n0 1 graph_end\n'
          '0 1 route 1 0\n0 2 graph_begin\n') + OUT


# TRLC-LINKS: REQ-SND-885
def notes(played):
    """The messages for (seconds, key, velocity), 0 of which lets the key go; both DSPs get them."""
    return ''.join('%.3f both %s\n' % (1000 * (START + t), 'note_on 1 %d %g' % (key, v) if v else 'note_off 1 %d' % key)
                   for t, key, v in played)


# TRLC-LINKS: REQ-SND-885
def delay(unit, pc):
    """How many samples after the PC the unit gives the same: where the two agree best. The level does not matter."""
    return int(np.argmax(correlate(unit[:len(pc) + round(LATE * FS)], pc, 'valid', 'fft')))


# TRLC-LINKS: REQ-SND-885
def recorded(x):
    """As the unit gives it, which is a little longer."""
    return np.concatenate([x, np.zeros(round(LATE * FS))])


# TRLC-LINKS: REQ-SND-885
def beside(unit, pc, step):
    """In dB, how much the unit differs from the PC in each stretch of `step` seconds."""
    n = round(step * FS)
    stretches = [(unit[a:a + n], pc[a:a + n]) for a in range(0, len(pc) - n + 1, n)]
    return np.array([rms_db(u - p) - max(rms_db(p), QUIET) for u, p in stretches])


# TRLC-LINKS: REQ-SND-885
def begun(*modules):
    """The start of a script, for modules as (DSP, id, file)."""
    return OPEN % ''.join(LOAD % m for m in modules)


class Compared(Bench):
    """How a sound of the unit is set against the PC."""

    # TRLC-LINKS: REQ-SND-885
    def nearest(self, unit, pcs, step):
        """`beside` for the one of `pcs` that is most like the unit."""
        return min((beside(unit[delay(unit, pc):], pc, step) for pc in pcs), key=max)

    # TRLC-LINKS: REQ-SND-885, REQ-SND-871
    def notes_after(self, path, waits):
        """A note and its release on the PC, for each number of blocks that its effect has run before."""
        s = self.voice(path)
        note = np.concatenate([s.note(KEY, 0.4, VELOCITY), s.release(0.2)], axis=1)
        for n in (waits if '\neffect = ' in path.read_text() else [0]):
            yield self.heard(path, {}, np.pad(note, ((0, 0), (n * BLOCK, 0))))[0, n * BLOCK:]

    # TRLC-LINKS: REQ-SND-885, REQ-SND-875
    def strokes_after(self, path, waits):
        """Every drum of a kit on the PC, for each number of blocks before the first."""
        for n in waits:
            k = Kit(path, self.tmp)
            self.addCleanup(k.close)
            k.run(n * BLOCK / FS)
            yield k.play([(STROKE * i, NOTE_ON, key, VELOCITY) for i, key in enumerate(drum_keys(path))],
                         STROKE * len(drum_keys(path)))[0]


# TRLC-LINKS: REQ-SND-885, REQ-SND-875
def softened(kit):
    """(its place, the sound of the kit) for each drum that is heard, with that drum 3 dB softer."""
    n = round(STROKE * FS)
    for a in range(0, len(kit), n):
        if rms_db(kit[a:a + n]) > QUIET:
            wrong = kit.copy()
            wrong[a:a + n] *= 10 ** (-3 / 20)
            yield a // n, wrong


class Faults(Compared):
    """What a wrong image would give is not taken for the sound, also where noise makes each stroke another one. Each
    fault is found where it is, at its size, and nowhere else."""

    # TRLC-LINKS: REQ-SND-885, REQ-SND-875
    def test_a_drum_that_is_too_soft(self):
        """By 3 dB, which leaves a difference of -10.7 dB. Every sixth wait is enough here: the kit has waited one of
        them."""
        self.every([p for p in kits() if p.stem in ('latin', 'lofi', 'clubanalog')], self.check_softer_drums)

    # TRLC-LINKS: REQ-SND-885, REQ-SND-875
    def check_softer_drums(self, path):
        pcs = list(self.strokes_after(path, WAITS[::6]))
        for i, wrong in softened(pcs[42 // 6]):
            self.only(i, (-10.8, -10.6), self.nearest(recorded(wrong), pcs, STROKE))

    # TRLC-LINKS: REQ-SND-885
    def test_a_partial_that_is_wrong(self):
        """The fourth partial of the vibraphone's bar, a quarter tone off, 20 dB under the third stretch, and only
        there."""
        pcs = list(self.notes_after(self.wanted(LIBRARY / 'keys/vibes.dsp'), WAITS))
        n = round(0.1 * FS)
        wrong = pcs[55].copy()
        there = wrong[2 * n:3 * n]
        there += np.sin(2 * np.pi * 4 * hz(KEY + 0.5) * np.arange(n) / FS) * 10 ** ((rms_db(there) - 20 + 3) / 20)
        self.only(2, (-20.5, -19.5), self.nearest(recorded(wrong), pcs, 0.1))

    # TRLC-LINKS: REQ-SND-885, REQ-SND-875
    def test_a_hat_with_a_wrong_square(self):
        """One of the six squares of the metal is 1 % sharp: it leaves the others while the hat rings."""
        kit = self.wanted(LIBRARY / 'drums/clubanalog.c')
        wrong = altered(kit, self.tmp, Change('1.6532f', '1.6697f', 'kit.h'))
        labels = list(drum_keys(kit).values())
        unit = recorded(next(self.strokes_after(wrong, [42])))
        found = self.nearest(unit, self.strokes_after(kit, WAITS), STROKE)
        self.within((-20, 6), found[labels.index('Open Hat')], 'the hat')
        self.assertLess(found[labels.index('Kick')], SAME)

    # TRLC-LINKS: REQ-SND-885
    def only(self, i, size, found):
        self.within(size, found[i], 'stretch %d' % i)
        self.assertLess(max(np.delete(found, i)), SAME)


@needs.tools('SOUNDC', 'DSP_RENDER', 'ENGINE_LDR')
class OnUnit(Compared):

    # TRLC-LINKS: REQ-SND-885
    def unit(self, script, x):
        """The left channel of the unit from the first note on; x is what the guitar plays. Both are given as inside the
        unit, before and behind its converters."""
        file = Path(self.tmp) / 'script.txt'
        file.write_text(script)
        lead = np.zeros(round(START * FS))
        played = np.concatenate([lead, recorded(x)]) * on_unit.HEARD
        return np.array(on_unit.render(Path(self.tmp), played, file))[len(lead):] / on_unit.HEARD

    # TRLC-LINKS: REQ-SND-885
    def alike(self, unit, pcs, step):
        self.assertLess(max(self.nearest(unit, pcs, step)), SAME)

    # TRLC-LINKS: REQ-SND-880
    def as_loud(self, unit, pc, step):
        late, n = delay(unit, pc), round(step * FS)
        for a in range(0, len(pc) - n + 1, n):
            if rms_db(pc[a:a + n]) > QUIET:
                self.within((-LOUD, LOUD), rms_db(unit[late + a:late + a + n]) - rms_db(pc[a:a + n]), 'stretch %d' % (a // n))

    # TRLC-LINKS: REQ-SND-885, REQ-SND-871
    def test_instruments(self):
        self.every([p for p in sources('synth', 'keys') if p.stem != 'guitarsynth'], self.check_instrument)

    # TRLC-LINKS: REQ-SND-885, REQ-SND-871
    def check_instrument(self, path):
        script = begun((2, 1, module(path).file)) + ALONE + notes([(0, KEY, VELOCITY), (0.4, KEY, 0)])
        self.alike(self.unit(script, np.zeros(round(0.6 * FS))), self.notes_after(path, WAITS), 0.1)

    # TRLC-LINKS: REQ-SND-885, REQ-SND-875
    def test_kits(self):
        self.every(kits(), self.check_kit)

    # TRLC-LINKS: REQ-SND-885, REQ-SND-875
    def check_kit(self, path):
        self.alike(self.unit(*self.strokes(path)), self.strokes_after(path, WAITS), STROKE)

    # TRLC-LINKS: REQ-SND-885, REQ-SND-875
    def strokes(self, path):
        """All drums one after the other: the script for the unit, and a guitar that is silent."""
        played = [(STROKE * i, key, VELOCITY) for i, key in enumerate(drum_keys(path))]
        return begun((2, 1, module(path).file)) + ALONE + notes(played), np.zeros(round(STROKE * len(played) * FS))

    # TRLC-LINKS: REQ-SND-885, REQ-SND-875
    def test_a_kit_at_half_its_level(self):
        """It is not taken for the kit, although the converters halve what the unit plays."""
        kit = self.wanted(LIBRARY / 'drums/studio.c')
        soft = altered(kit, self.tmp, Change('.level = 0.513f', '.level = 0.2565f'))
        found = self.nearest(self.unit(*self.strokes(soft)), self.strokes_after(kit, WAITS), STROKE)
        self.within((-6.2, -5.8), max(found), 'the kit')

    # TRLC-LINKS: REQ-SND-880, REQ-SND-882
    def test_the_pianos_on_both_dsps(self):
        self.every(pianos(), self.check_piano)

    # TRLC-LINKS: REQ-SND-880, REQ-SND-882
    def check_piano(self, path):
        """Ten keys, so that both parts play."""
        played = [(0.05 * i, 40 + 5 * i, VELOCITY) for i in range(10)]
        script = begun(*((dsp, 1, module(path).file) for dsp in (1, 2))) + WHOLE + notes(played)
        u = Unit(path, self.tmp)
        self.addCleanup(u.close)
        pc = u.play([(t, NOTE_ON, key, v) for t, key, v in played], 0.7)[0]
        self.as_loud(self.unit(script, np.zeros(len(pc))), pc, 0.1)

    # TRLC-LINKS: REQ-SND-877
    def test_the_synthesiser_that_listens(self):
        path = self.wanted(LIBRARY / 'synth/guitarsynth.dsp')
        x = guitar_string(hz(KEY), 0.5, 0.3)
        self.alike(self.unit(begun((1, 1, module(path).file)) + LISTENS, x), self.guitar_after(path, x, WAITS), 0.1)

    # TRLC-LINKS: REQ-SND-877
    def guitar_after(self, path, x, waits):
        """What the sound makes of the guitar on the PC, for each number of blocks before the guitar."""
        for n in waits:
            quiet = n * BLOCK + INTO
            played = np.pad(x, (quiet, BLOCK - INTO))
            yield self.voice(path).run(len(played) / FS, played[None])[0, quiet:quiet + len(x)]

    # TRLC-LINKS: REQ-SND-860
    def test_guitar_to_midi_plays_a_synthesiser(self):
        """The string is heard only as notes: the synthesiser has no input."""
        converter = self.wanted(LIBRARY / 'midi/guitar-to-midi.c')
        synth = LIBRARY / 'synth/ladder.dsp'
        x = guitar_string(hz(KEY), 0.6, 0.3)
        script = begun((1, 1, module(converter).file), (1, 2, module(synth).file)) + PLAYED
        got = self.unit(script, x)
        pc = self.voice(synth).note(KEY, 0.6, VELOCITY)[0]
        self.assertGreater(rms_db(got[4800:]), rms_db(pc[4800:]) - 12)
        self.assertLess(rms_db(self.unit(script, 0 * x)), -90)


if __name__ == '__main__':
    unittest.main()
