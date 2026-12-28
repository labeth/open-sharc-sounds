# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
# SPDX-License-Identifier: GPL-3.0-or-later
"""The drum kits: every General MIDI note plays the drum that the standard names, in every preset."""
import unittest
from itertools import combinations, pairwise
from typing import NamedTuple

import numpy as np
from altered import Change, altered
from bench import Bench
from instrument import Kit
from measures import centre, envelope, louder_at, mono_loss, peak_db, rms_db, spectrum
from module import controls, drum_keys
from sound import FS, LIBRARY, kits

KICKS, STICK, SNARES, CLAP = (35, 36), 37, (38, 40), 39
CLOSED, PEDAL, OPEN = 42, 44, 46
COWBELL = 56
TOMS = (41, 43, 45, 47, 48, 50)
CRASHES, CHINA, SPLASH, RIDES, CUP = (49, 57), 52, 55, (51, 59), 53
# Notes, the centre of their spectrum in Hz and their length in ms
PLACES = ((KICKS, (30, 100), (20, 900)), (SNARES, (180, 4500), (25, 250)), ((STICK,), (400, 3500), (0, 100)),
          ((CLAP,), (1000, 4000), (0, 120)), ((CLOSED, PEDAL, OPEN), (3500, 20000), (0, 900)),
          ((COWBELL,), (400, 3000), (20, 900)), ((*CRASHES, *RIDES, CHINA), (900, 20000), (180, 2000)))
# One note of each group of controls, and the controls that all groups have, at a value apart from the default
GROUPS = {'Kick': 36, 'Snare': 38, 'Stick': 37, 'Clap': 39, 'Hat': 46, 'Tom': 45, 'Crash': 49, 'Ride': 51, 'Perc': 56}
KNOBS = {'Level': -9, 'Tune': 7, 'Decay': 8, 'Pan': 2}
# Controls that make a drum brighter: above which frequency, and within how many samples of the stroke
TONES = {'Kick Click': (1500, 1440), 'Snare Snap': (4000, 4800), 'Hat Tone': (10000, 4800)}
# Drums of noise up to the end of hearing: tuning moves its lower edge only
WIDE = ('Hat', 'Crash')
# Notes that play the drum of another one; the notes of hand drums do where a kit has none of those
SAME = {35: 36, 40: 38, 59: 51}
STANDS_FOR = {60: 50, 61: 48, 62: 47, 63: 47, 64: 45, 65: 48, 66: 43, 67: 56, 68: 56, 69: 54, 70: 54, 71: 54, 72: 54,
              73: 58, 74: 58, 75: 37, 76: 37, 77: 37, 78: 47, 79: 41, 80: 53, 81: 53}
HAND_DRUMS = {'latin': {75: 37}}
RINGING = (OPEN, *CRASHES, CHINA, SPLASH, *RIDES, CUP)
RINGS, ENDS = 12, 3     # seconds after a full stroke in which a drum of these and any other one ends
UNDER = -60             # dBFS: ended
RISE = 1                # dB from one half second to the next one, at most
# A crash whose lowest mode never ends, and modes that gain energy
WRONG = {'does not end': Change('{ 342.0f, 3.32f, 0.006f, 0.0f }', '{ 342.0f, 1e6f, 0.006f, 0.0f }', 'drums.h'),
         'grows': Change('k->a[m] = r * r;', 'k->a[m] = r * r + 0.0001f;', 'kit.h')}


class Hit(NamedTuple):
    """centre: of the spectrum, Hz. length: ms until 20 dB under the peak."""
    centre: float
    length: int
    peak: float
    mono: float
    bands: np.ndarray


# TRLC-LINKS: REQ-SND-875
def measured(x):
    level = envelope(x)
    power = np.abs(np.fft.rfft(x.mean(0)[:24000])) ** 2
    f = np.arange(len(power)) * 2.0
    centre = 2 ** (np.sum(power[10:] * np.log2(f[10:])) / np.sum(power[10:]))
    edges = 40 * 2 ** (np.arange(28) / 3)
    bands = np.array([power[(f >= a) & (f < b)].sum() for a, b in pairwise(edges)])
    return Hit(centre, int(np.nonzero(level > level.max() / 10)[0][-1]), peak_db(x), mono_loss(x),
               10 * np.log10(bands / bands.max() + 1e-5))


class Kits(Bench):

    # TRLC-LINKS: REQ-SND-875
    def struck(self, path, strokes, values=()):
        """A kit just after its strokes: {label of a drum: velocity}."""
        k = Kit(path, self.tmp)
        self.addCleanup(k.close)
        k.put(values)
        k.strike(strokes)
        return k

    # TRLC-LINKS: REQ-SND-875
    def stroke(self, path, strokes, values=()):
        return self.struck(path, strokes, values).run(2)

    # TRLC-LINKS: REQ-SND-875
    def kit(self, path, values):
        return {n: measured(self.stroke(path, {name: 0.9}, values)) for n, name in drum_keys(path).items()}

    # TRLC-LINKS: REQ-SND-875
    def test_each_note_is_its_drum(self):
        self.every(kits(), self.check_drums)

    # TRLC-LINKS: REQ-SND-875
    def check_drums(self, path):
        k = self.kit(path, {})
        for notes, heights, length in PLACES:
            for n in notes:
                self.within(heights, k[n].centre, 'centre of %d' % n)
                self.within(length, k[n].length, 'length of %d' % n)

    # TRLC-LINKS: REQ-SND-875, REQ-SND-886, REQ-SND-133
    def test_the_order_of_drums_holds_in_every_preset(self):
        self.every_preset(kits(), self.check_order)

    # TRLC-LINKS: REQ-SND-875, REQ-SND-886, REQ-SND-133
    def check_order(self, path, values):
        k = self.kit(path, values)
        self.assertEqual([a for a, b in pairwise(TOMS) if k[a].centre >= k[b].centre], [])
        self.assertLess(max(k[n].centre for n in KICKS), min(k[n].centre for n in (*SNARES, STICK, CLAP)))
        self.assertLess(k[PEDAL].length, k[CLOSED].length)
        self.assertLess(3 * k[CLOSED].length, k[OPEN].length)
        self.assertLess(k[SPLASH].length, k[CHINA].length)
        self.assertLess(k[CHINA].length, k[CRASHES[0]].length)
        self.assertLess(max(k[n].centre for n in TOMS), min(k[n].centre for n in (CLOSED, OPEN, *CRASHES)))
        for n, hit in k.items():
            self.within((-26, 3), hit.peak, 'peak of %d' % n)
            self.assertLess(hit.mono, 4, n)

    # TRLC-LINKS: REQ-SND-875
    def test_every_drum_ends(self):
        self.every_preset(kits(), self.check_ends)

    # TRLC-LINKS: REQ-SND-875
    def check_ends(self, path, values):
        for name in dict.fromkeys(drum_keys(path).values()):
            self.check_end(path, name, values)

    # TRLC-LINKS: REQ-SND-875
    def check_end(self, path, name, values=()):
        """A drum falls all the time after a full stroke and is under UNDER in its time and a second longer."""
        rings = name in [drum_keys(path)[n] for n in RINGING]
        end = RINGS if rings else ENDS
        x = self.struck(path, {name: 1.0}, values).run(end + 1)
        halves = [rms_db(part) for part in np.split(x, 2 * (end + 1), axis=1)]
        self.assertGreater(halves[0], UNDER, name)
        self.assertLess(max(b - a for a, b in pairwise(halves) if a > 2 * UNDER), RISE, name + ' grows')
        self.assertLess(peak_db(x[:, end * FS:]), UNDER, name + ' does not end')

    # TRLC-LINKS: REQ-SND-875
    def test_a_crash_without_end_is_found(self):
        kit = self.wanted(LIBRARY / 'drums/studio.c')
        for fault, change in WRONG.items():
            wrong = altered(kit, self.tmp, change)
            with self.assertRaisesRegex(AssertionError, fault):
                self.check_end(wrong, drum_keys(wrong)[CRASHES[0]])

    # TRLC-LINKS: REQ-SND-875
    def test_only_the_notes_of_one_drum_sound_alike(self):
        self.every(kits(), self.check_differences)

    # TRLC-LINKS: REQ-SND-875
    def check_differences(self, path):
        k = self.kit(path, {})
        other = {**SAME, **HAND_DRUMS.get(path.stem, STANDS_FOR)}
        for a, b in combinations(k, 2):
            self.assertEqual(alike(k[a], k[b]), other.get(a, a) == other.get(b, b), (a, b))

    # TRLC-LINKS: REQ-SND-875
    def test_the_cowbell_has_two_tones(self):
        self.every(kits(), self.check_cowbell)

    # TRLC-LINKS: REQ-SND-875
    def check_cowbell(self, path):
        """The two lowest are a fifth apart, with nothing between them: no other small drum has that."""
        s, w = spectrum(self.stroke(path, {drum_keys(path)[COWBELL]: 0.9}).mean(0)[:9600])
        low, between, high = (s[int(a / w):int(b / w)].max() for a, b in ((540, 610), (680, 760), (820, 910)))
        self.assertGreater(min(low, high), 3 * between)

    # TRLC-LINKS: REQ-SND-875
    def test_the_bell_of_the_ride_rings(self):
        self.every(kits(), self.check_bell)

    # TRLC-LINKS: REQ-SND-875
    def check_bell(self, path):
        """The cup's tone stands out more than under a stroke on the bow."""
        bow, bell = (self.stroke(path, {drum_keys(path)[n]: 0.9}).mean(0)[2400:26400] for n in (RIDES[0], CUP))
        self.assertGreater(louder_at(bell, 1250, 850), louder_at(bow, 1250, 850) + 6)

    # TRLC-LINKS: REQ-SND-888
    def test_every_control_does_what_it_says(self):
        self.every(kits(), self.check_knobs)

    # TRLC-LINKS: REQ-SND-888
    def check_knobs(self, path):
        self.assertEqual({c['label'] for c in controls(path)[0]}, {'%s %s' % (g, k) for g in GROUPS for k in KNOBS} | set(TONES))
        plain = {g: self.stroke(path, {self.pad(path, g): 0.9}) for g in GROUPS}
        for group in GROUPS:
            with self.subTest('%s: %s' % (path.stem, group)):
                self.check_level(path, group)
                self.check_tune(path, group)
                self.check_decay(path, group)
                self.check_neighbours(path, group, plain)
        for label, (f, n) in TONES.items():
            dark, middle, bright = (share_above(f, k.run(2).mean(0)[:n]) for k in self.turned(path, label, (0, 5, 10)))
            self.assertLess(dark + 0.2, middle, label)
            self.assertLess(middle + 0.2, bright, label)
            self.assertLess(dark + 0.7, bright, label)

    # TRLC-LINKS: REQ-SND-888
    def pad(self, path, group):
        return drum_keys(path)[GROUPS[group]]

    # TRLC-LINKS: REQ-SND-888
    def turned(self, path, label, values):
        """The drum that a control belongs to, struck at some values of it."""
        return [self.struck(path, {self.pad(path, label.split()[0]): 0.9}, {label: v}) for v in values]

    # TRLC-LINKS: REQ-SND-888
    def check_level(self, path, group):
        """In decibels, where the kit's overload has no part in it; fully left is off."""
        off, low, high = (peak_db(k.run(2)) for k in self.turned(path, group + ' Level', (-40, -30, -18)))
        self.assertLess(off, -120)
        self.within((11.5, 12.2), high - low, 'Level')

    # TRLC-LINKS: REQ-SND-888
    def check_tune(self, path, group):
        """In semitones: the spectrum moves by them, or for a band of noise its centre."""
        low, high = (k.run(2) for k in self.turned(path, group + ' Tune', (-5, 5)))
        centres = 12 * np.log2(centre(high.mean(0)[:24000]) / centre(low.mean(0)[:24000]))
        steps = min(moved(low, high), centres, key=lambda s: abs(s - 10))
        self.within((3 if group in WIDE else 8, 12), steps, 'Tune')

    # TRLC-LINKS: REQ-SND-888
    def check_decay(self, path, group):
        """0 to 10 are a fifth to five times of the length; what strikes the drum stays as short as it is, and
        a room goes on for its own time."""
        by, least, longer = (10, 1, 1) if path.stem == 'bigroom' else (35, 1.3, 1.15)
        short, middle, long = (fallen(k.run(8), by) for k in self.turned(path, group + ' Decay', (0, 5, 10)))
        self.assertLess(least * short, middle * 1.03)
        self.assertLess(longer * middle, long)
        self.assertLess(least ** 4 * short, long)

    # TRLC-LINKS: REQ-SND-888
    def check_neighbours(self, path, group, plain):
        """The controls of a drum leave the others as they are."""
        values = {'%s %s' % (group, k): v for k, v in KNOBS.items()} | {k: 10 for k in TONES if k.startswith(group)}
        for other in set(GROUPS) - {group}:
            x = self.stroke(path, {self.pad(path, other): 0.9}, values)
            self.assertTrue(np.array_equal(x, plain[other]), other)

    # TRLC-LINKS: REQ-SND-875
    def test_the_toms_go_from_left_to_right_and_pan_moves_a_drum(self):
        self.every(kits(), self.check_sides)

    # TRLC-LINKS: REQ-SND-875
    def check_sides(self, path):
        toms = [self.side(path, drum_keys(path)[n]) for n in TOMS]
        self.assertEqual(toms, sorted(toms))
        self.within((-2, 2), self.side(path, drum_keys(path)[KICKS[0]]), 'kick')
        for name, note in (('Kick', 36), ('Snare', 38), ('Hat', 42), ('Crash', 49), ('Ride', 51), ('Perc', 56)):
            pad = drum_keys(path)[note]
            self.assertLess(self.side(path, pad, {name + ' Pan': -10}) + 6, self.side(path, pad, {name + ' Pan': 10}))

    # TRLC-LINKS: REQ-SND-875
    def side(self, path, pad, values=()):
        """How much louder a stroke is on the right, in dB."""
        left, right = self.stroke(path, {pad: 0.9}, values)[:, :12000]
        return rms_db(right) - rms_db(left)

    # TRLC-LINKS: REQ-SND-872
    def test_velocity_changes_level_and_not_the_drum(self):
        self.every(kits(), self.check_velocity)

    # TRLC-LINKS: REQ-SND-872
    def check_velocity(self, path):
        for n, name in drum_keys(path).items():
            soft, middle, hard = (loudest(self.stroke(path, {name: v})) for v in (0.3, 0.65, 1.0))
            self.assertTrue(soft + 1 < middle < hard - 0.5, (n, soft, middle, hard))
            self.within((3, 26), hard - soft, n)


# TRLC-LINKS: REQ-SND-872
def loudest(x):
    """The highest level of the drum, which one peak of a noise does not decide, in dB."""
    return 20 * np.log10(envelope(x).max())


# TRLC-LINKS: REQ-SND-875
def alike(a, b):
    return np.abs(a.bands - b.bands).max() < 1 and abs(a.length - b.length) < 0.05 * a.length


# TRLC-LINKS: REQ-SND-888
def fallen(x, by):
    """Milliseconds until all that is still to come has `by` dB less energy than the whole sound."""
    left = np.cumsum((x ** 2).sum(0)[::-1])[::-1]
    return 1000 * np.nonzero(left > left[0] * 10 ** (-by / 10))[0][-1] / FS


# TRLC-LINKS: REQ-SND-888
def share_above(f, x):
    """The part of the energy above a frequency, in dB."""
    power = np.abs(np.fft.rfft(x, FS)) ** 2
    return 10 * np.log10(power[f:].sum() / power[20:].sum())


# TRLC-LINKS: REQ-SND-888
def moved(x, y):
    """How many semitones the spectrum of y lies over that of x: the shift with the best match of both."""
    at = 40 * 2 ** (np.arange(0, 100, 0.25) / 12)
    levels = []
    for sound in (x, y):
        power = np.abs(np.fft.rfft(sound.mean(0)[:24000], 48000)) ** 2
        smooth = np.array([power[int(f / 1.03):int(f * 1.03) + 1].mean() for f in at])
        levels.append(np.maximum(10 * np.log10(smooth / smooth.max()), -50))
    a, b = levels
    match = [np.corrcoef(a[:len(a) - k], b[k:])[0, 1] for k in range(100)]
    return int(np.argmax(match)) / 4


if __name__ == '__main__':
    unittest.main()
