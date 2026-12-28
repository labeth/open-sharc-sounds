# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
# SPDX-License-Identifier: GPL-3.0-or-later
"""What is heard besides the music when a voice is taken by another note, and when a control is turned.

The changes are judged from 300 Hz up to 16 kHz: a click of a low note has most of its energy at the bottom of that,
one of a filter or of a modulation at the top."""
import re
import unittest

import numpy as np
from altered import Change, altered
from bench import Bench
from instrument import TURN, instrument, voices
from measures import click, peak_db, rms_db, treble
from module import NOTE_OFF, NOTE_ON, controls
from sound import BLOCK, FS, pianos, sources, written

BANDS = ((300, 1000), (1000, 3000), (3000, 8000), (8000, 16000))
STEPS = range(16)          # the change comes so many blocks later: other places on every wave
CHANGE = 0.6               # seconds to it
AROUND = 240               # samples on both sides of it
WINDOW = 8 * AROUND        # samples that are judged: after the change more than two periods of the lowest note
CROSSED = 96               # samples in which one note may blend into the other: no change is softer than such a blend
CLICK = 6                  # dB of treble over that of the notes themselves: the limit of test_instruments.py
WORSE = 24                 # dB over the blend, over the new note alone and over the old one
HIDDEN = -50               # dB re the louder one of the two notes: less than that is not heard beside it
LEFT = 3                   # dB that is left of a loud note when a soft one has taken its voice
UNTIED = {'acid': {'legato': 0}}  # its tied notes are not struck again and stay as loud as the first, as they should
FRESH = -60                # dB re a new note, between the note with and without what joins stolen ones
RAMP = 30                  # blocks in which the engine turns a control
TICK = -34                 # dB re the loudest sample, over 7 kHz, for a turn from one end to the other
ABOVE = 2                  # times the treble that the sound has by itself before and after
JOIN = 'gap = select2(strike, 1.96 * gap1 - 0.9604 * gap2, (2 * y1 - y2 - u) * (abs(y1) + abs(y2) > 0.0001));'


# TRLC-LINKS: REQ-SND-871
def energies(x):
    """The energy of a change in the middle of x, in each band."""
    s = np.abs(np.fft.rfft(x * np.hanning(len(x)), 4096)) ** 2
    f = np.arange(len(s)) * FS / 4096
    return np.array([s[(f >= low) & (f < high)].sum() for low, high in BANDS])


# TRLC-LINKS: REQ-SND-871
def blend(old, new):
    """The old note until the middle, then the new one."""
    at = np.clip((np.arange(len(old)) - len(old) / 2) / CROSSED + 0.5, 0, 1)
    g = 0.5 - 0.5 * np.cos(np.pi * at)
    return old * (1 - g) + new * g


# TRLC-LINKS: REQ-SND-871
def excess(*sounds):
    """How much louder a change is than the notes themselves, a blend of them and what goes on after it, in the worst
    band, in dB. The new note may go on where the old one was, before a slow attack would let it. `sounds`: the
    voice that is taken, the old note and the new one alone."""
    taken, old, new = (x[:2 * AROUND] for x in sounds)
    after = [sounds[0][k:k + 2 * AROUND] for k in range(2 * AROUND, WINDOW - 2 * AROUND + 1, AROUND)]
    heard = max(np.mean(np.square(x)) for x in (old, new)) * len(old) / 2 * len(old) * 10 ** (HIDDEN / 10)
    allowed = np.max([energies(x) for x in (*after, old, new, blend(old, new))], axis=0)
    return float(10 * np.log10(np.max(energies(taken) / np.maximum(allowed, heard))))


# TRLC-LINKS: REQ-SND-871
def tick(x):
    """The treble in the 20 ms from 0.5 s on, in dB re the loudest sample; none if the sound has as much before or after."""
    heard = treble(x.mean(0))
    start, end = FS // 2 - BLOCK, FS // 2 + (RAMP + 6) * BLOCK
    own = max(np.max(heard[start - 4800:start]), np.max(heard[end:end + 4800]))
    most = np.max(heard[start:end])
    return peak_db(most) - peak_db(x) if most > ABOVE * own else -np.inf


# TRLC-LINKS: REQ-SND-871
def hear(made, events, seconds):
    x = made.play(events, seconds)
    made.close()
    return x


class Changes(Bench):

    # TRLC-LINKS: REQ-SND-871
    def at(self, path, values=()):
        return instrument(path, self.tmp, values)

    # TRLC-LINKS: REQ-SND-871
    def instruments(self):
        return [p for p in sources('synth', 'keys') if p.stem != 'guitarsynth']

    # TRLC-LINKS: REQ-SND-871
    def test_a_voice_that_another_note_takes_does_not_click(self):
        self.every(self.instruments(), self.check_taken)

    # TRLC-LINKS: REQ-SND-871
    def check_taken(self, path):
        """Every voice sounds, one of them loud; a new note takes that one, for it is the oldest."""
        for low, velocity in ((28, 0.05), (52, 0.05), (28, 0.8), (52, 0.8)):
            chord = [(0, NOTE_ON, low + voices(path) - 1 - k, 0.02 if k else 1.0) for k in range(voices(path))]
            worst = max(self.taken(path, chord, (CHANGE + k * BLOCK / FS, NOTE_ON, low + 12, velocity)) for k in STEPS)
            self.assertLess(worst, WORSE, '%d at %.2f' % (low + 12, velocity))

    # TRLC-LINKS: REQ-SND-871
    def taken(self, path, chord, new):
        start = round(new[0] * FS) - AROUND
        return excess(*(hear(self.at(path), events, new[0] + WINDOW / FS).mean(0)[start:]
                        for events in ([*chord, new], chord, [new])))

    # TRLC-LINKS: REQ-SND-871
    def test_no_moment_of_a_release_or_of_a_taken_voice_clicks(self):
        """Judged beside the held note and the beginning of the new one, not beside what goes on after the change."""
        self.every(self.instruments(), self.check_moments)

    # TRLC-LINKS: REQ-SND-871
    def check_moments(self, path):
        for key in (45, 57, 69):
            held = [(0, NOTE_ON, key, 1.0)]
            self.assertLess(self.treble_at(path, held, (NOTE_OFF, key, 0)), CLICK, '%d released' % key)
            chord = held + [(0, NOTE_ON, key - k, 0.02) for k in range(1, voices(path))]
            for velocity in (0.05, 0.8):
                new = (NOTE_ON, key + 7, velocity)
                self.assertLess(self.treble_at(path, chord, new), CLICK, '%d taken at %.2f' % (key, velocity))

    # TRLC-LINKS: REQ-SND-871
    def treble_at(self, path, before, change):
        """The treble at the change in the worst of the moments, in dB over that of the notes themselves."""
        begun = [0] if change[0] == NOTE_OFF else hear(self.at(path), [(0.1, *change)], 0.2).mean(0)
        moments = [CHANGE + k * BLOCK / FS for k in STEPS]
        return max(click(hear(self.at(path), [*before, (at, *change)], at + 0.05).mean(0), round(at * FS),
                         np.max(treble(begun)) if len(begun) > 1 else 0) for at in moments)

    # TRLC-LINKS: REQ-SND-872
    def test_a_soft_note_is_soft_on_the_voice_of_a_loud_one(self):
        self.every(self.instruments(), self.check_soft)

    # TRLC-LINKS: REQ-SND-872
    def check_soft(self, path):
        chord = [(0, NOTE_ON, 39 + voices(path) - k, 0.02 if k else 1.0) for k in range(voices(path))]
        soft = [(CHANGE, NOTE_ON, 64, 0.1)]
        after = slice(round((CHANGE + 0.04) * FS), None)
        taken, others, alone = (hear(self.at(path, UNTIED.get(path.stem, {})), events, CHANGE + 0.2)[:, after]
                                for events in (chord + soft, chord[1:], soft))
        self.assertLess(rms_db(taken), rms_db(np.concatenate([others, alone])) + 3.01 + LEFT)

    # TRLC-LINKS: REQ-SND-871, REQ-SND-872
    def test_what_joins_two_notes_leaves_a_new_one_alone(self):
        """The attack of a note on a free voice is that of the sound without the join, sample by sample."""
        self.every([p for p in self.instruments() if 'in.joined' in p.read_text()], self.check_fresh)

    # TRLC-LINKS: REQ-SND-871, REQ-SND-872
    def check_fresh(self, path):
        plain = altered(path, self.tmp, Change(JOIN, 'gap = 0;', 'inst.lib'))
        for velocity in (0.05, 1.0):
            with_it, without = (hear(self.at(p), [(0, NOTE_ON, 55, velocity)], 0.1) for p in (path, plain))
            self.assertLess(peak_db(with_it - without) - peak_db(without), FRESH, velocity)

    # TRLC-LINKS: REQ-SND-871
    def test_a_control_turned_at_once_does_not_tick(self):
        """The engine takes 20 ms from one value to another, in steps of a block."""
        self.every([*self.instruments(), *pianos()], self.check_turns)

    # TRLC-LINKS: REQ-SND-871
    def check_turns(self, path):
        for label, (low, high) in self.turned(path).items():
            for start, end in ((low, high), (high, low)):
                turn = [(0.5 + k * BLOCK / FS, TURN, label, start + (end - start) * (k + 1) / RAMP) for k in range(RAMP)]
                x = hear(self.at(path, {label: start}), [(0, NOTE_ON, 48, 0.8), *turn], 0.7)
                self.assertLess(tick(x), TICK, '%s from %g to %g' % (label, start, end))

    # TRLC-LINKS: REQ-SND-871
    def turned(self, path):
        """The ranges of the knobs. A choice jumps by its nature; Attack starts the rise of a held note afresh."""
        if path.suffix == '.c':
            ranges = {c['label']: (c['min'], c['max']) for c in controls(path)[0]}
        else:
            ranges = {label: ends for label, ends in self.controls(path).items() if label in written(path)}
        chosen = re.findall(r'nentry\("\[\d+\]([^\[]+)\[', path.read_text())
        return {label: ends[:2] for label, ends in ranges.items() if label not in (*chosen, 'Attack')}


if __name__ == '__main__':
    unittest.main()
