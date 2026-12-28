# ENGMODEL-OWNER-UNIT: FU-SND-GUITAR-MIDI
# SPDX-License-Identifier: GPL-3.0-or-later
"""Real electric guitar for the test: the Guitar-TECHS data set, which is not in the repository.

H. Pedroza Villalobos, T. Taheri, W. Abreu, R. Corey, I. R. Roman, "Guitar-TECHS: an electric guitar
dataset covering techniques, musical excerpts, chords and scales using a diverse array of hardware",
ICASSP 2025; CC BY 4.0, https://zenodo.org/records/14963133. A directory holds the unpacked archives. Of
them the direct input is used, with the MIDI file of a pickup per string beside it.

Players 1 and 2 may be looked at; player 2 was a proof until the first run on 2026-12-23. Player 3 is a proof that
has been opened once. Bends and harmonics are left out: their labels
name a fret and not the pitch that sounds.

The rules for the labels were fixed before players 2 and 3 were fetched:
- A file whose labels all have one channel over more than two octaves names no strings: they are -1.
- One offset per file: the shift, up to 0.2 s, at which the labels meet the rises of the energy best. The
  pickup's own detection takes that time.
- Each onset moves to the attack near it, by the rule of recordings.py. Without an attack it stays, and
  does not count for the latency.
- A label is dropped as a slip of the pickup's detection when it is shorter than 60 ms and has no attack, or
  when it ends before the attack near it or less than 30 ms after it: that attack is another note's. So is one
  in the first 0.1 s.
- Of two labels within 30 ms the longer one stays: one attack is one note.
The rule for a label that ends before an attack came last, after a look at missed notes of player 1. So
`Recording.others` has the notes without this one rule, and with no rule but the offset. The rule for the
attack itself changed on 2026-12-23, see recordings.py, and `others` has the notes by the old one too.
"""
from dataclasses import dataclass, replace
from functools import partial

import mido
import numpy as np
from pluck import FS
from recordings import ABOVE, ATTACK, Labels, Played, Recording, attack, first_peak, marked
from scipy.io import wavfile
from scipy.signal import resample_poly, sosfiltfilt

KEYS = ('Ab', 'A', 'Bb', 'B', 'C', 'Db', 'D', 'Eb', 'E', 'F', 'Gb', 'G')
KINDS = {'scales': ('scales', KEYS), 'single notes': ('singlenotes', ('allsinglenotes',)),
         'palm mute': ('techniques', ('PalmMute',)), 'vibrato': ('techniques', ('Vibrato',))}
LONGEST_OFFSET = 200         # ms
SHORT, ONE_ATTACK, BEGIN = 0.06, 0.03, 0.1


@dataclass(frozen=True)
class Label:
    onset: float
    end: float
    pitch: int
    string: int


# TRLC-LINKS: REQ-SND-862
def files(directory, proof):
    """Player and kind of playing: the MIDI files."""
    if proof:
        return {'music': sorted((directory / 'P3_music/midi').glob('*.mid')) or [directory / 'P3_music/midi']}
    return {'player %d, %s' % (player, kind): [directory / ('P%d_%s' % (player, folder)) / 'midi' / ('midi_%s.mid' % n)
                                               for n in names]
            for player in (1, 2) for kind, (folder, names) in KINDS.items()}


# TRLC-LINKS: REQ-SND-862
def note_messages(path):
    """Seconds, message, and whether a note begins; a note on without velocity ends one."""
    now = 0.0
    for message in mido.MidiFile(path):
        now += message.time
        if message.type in ('note_on', 'note_off'):
            yield now, message, message.type == 'note_on' and message.velocity > 0


# TRLC-LINKS: REQ-SND-862
def labels_of(path):
    """Channel 1 is the high E, string 5."""
    open_notes, found = {}, []
    for now, message, begins in note_messages(path):
        key = message.channel, message.note
        if begins:
            open_notes.setdefault(key, []).append(now)
        elif open_notes.get(key):
            found.append(Label(open_notes[key].pop(0), now, message.note, 5 - message.channel))
    pitches = [n.pitch for n in found]
    if len({n.string for n in found}) == 1 and max(pitches) - min(pitches) > 24:
        found = [replace(n, string=-1) for n in found]
    return sorted(found, key=lambda n: n.onset)


# TRLC-LINKS: REQ-SND-861
def offset_of(above, labels):
    """Seconds that the labels are late."""
    energy = np.sqrt(np.convolve(above ** 2, np.ones(96) / 96, 'same')[::48])
    level = np.log(energy + 1e-4)
    rises = np.pad(np.maximum(level[4:] - level[:-4], 0), LONGEST_OFFSET + 4)
    at = np.array([int(1000 * n.onset) for n in labels]) + LONGEST_OFFSET + 4
    late = np.arange(-LONGEST_OFFSET, LONGEST_OFFSET + 1)
    match = [rises[np.minimum(at - k, len(rises) - 1)].mean() for k in late]
    return late[np.argmax(np.convolve(match, np.ones(5), 'same'))] / 1000


# TRLC-LINKS: REQ-SND-861, REQ-SND-862
def on_attacks(labels, x, near):
    """The notes at their attacks, without the slips that have none; near(t) gives the attack near t and its rise."""
    notes = []
    for n in labels:
        onset, rise = near(n.onset)
        seen = bool(rise >= ATTACK)
        onset = onset if seen else n.onset
        if n.onset < BEGIN or (n.end - onset < SHORT and not seen):
            continue
        notes.append(Played(onset, n.end, n.pitch, n.string, first_peak(x, onset), seen, slid=False))
    return sorted(notes, key=lambda n: n.onset)


# TRLC-LINKS: REQ-SND-862
def long_enough(notes):
    """Without the labels that end before the attack near them or less than 30 ms after it."""
    return [n for n in notes if not n.attack or n.end - n.onset >= ONE_ATTACK]


# TRLC-LINKS: REQ-SND-862
def one_per_attack(notes):
    kept = notes[:1]
    for n in notes[1:]:
        if n.onset - kept[-1].onset >= ONE_ATTACK:
            kept.append(n)
        elif n.end - n.onset > kept[-1].end - kept[-1].onset:
            kept[-1] = n
    return kept


# TRLC-LINKS: REQ-SND-862
def load(path):
    """The direct input, peaks at -6 dBFS, and its notes in order."""
    folder = path.parent.parent / 'audio/directinput'
    rate, x = wavfile.read(folder / path.name.replace('midi_', 'directinput_').replace('.mid', '.wav'))
    x = x.reshape(len(x), -1).mean(1) / np.iinfo(x.dtype).max
    x = resample_poly(x, FS // 300, rate // 300)
    x *= 0.5 / np.abs(x).max()
    above = sosfiltfilt(ABOVE, x)
    given = labels_of(path)
    offset = offset_of(above, given)
    labels = [replace(n, onset=n.onset - offset, end=n.end - offset) for n in given]
    raw = [Played(n.onset, n.end, n.pitch, n.string, 0.0, attack=False, slid=False) for n in labels]
    moved = on_attacks(labels, x, partial(attack, above))
    kept = long_enough(moved)
    notes = one_per_attack(kept)
    old = one_per_attack(long_enough(on_attacks(labels, x, partial(attack, above, steepest=True))))
    all_moved = one_per_attack([replace(n, end=max(n.end, n.onset + ONE_ATTACK)) for n in moved])
    done = Labels(len(given), len(given) - len(kept), len(kept) - len(notes), float(offset))
    others = {'steepest rise': marked(x, old), 'no late rule': marked(x, all_moved), 'raw labels': marked(x, raw)}
    return Recording(path.stem.removeprefix('midi_'), x.astype(np.float32), marked(x, notes), done, others)
