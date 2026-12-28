# SPDX-License-Identifier: GPL-3.0-or-later
# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
"""What a rig does, as one number: each measure plays something through a snapshot or an end of the pedal.

`play` gives both sides for an input (Player.take). The first line of a measure says what its number is."""
import math

import numpy as np
import rig as measuring
from rig_player import FS, bands, let_go, level, note, partial, stopped

CLEAN = -40  # dB of harmonics, 1 %: less than that is not told apart
GRID = 20  # Hz between the tones of a chord that repeats itself every 50 ms
QUIET = -90  # dB against the sound itself: nobody hears that


# TRLC-LINKS: REQ-SND-095
def middle_of(y):
    return y.mean(axis=0)


# TRLC-LINKS: REQ-SND-095
def harmonics(play, peak, f=220):
    """dB of the harmonics of a string of f Hz against its fundamental, for a sine of this peak; CLEAN if less."""
    x = np.tile(measuring.sine(f, peak), 2)
    return max(measuring.harmonics(middle_of(play(x)), f), CLEAN)


# TRLC-LINKS: REQ-SND-095
def rough(play):
    """dB of harmonics"""
    return harmonics(play, -20)


# TRLC-LINKS: REQ-SND-095
def rough_low(play):
    """dB of harmonics of the lowest string, at 80 Hz"""
    return harmonics(play, -20, 80)


# TRLC-LINKS: REQ-SND-095
def touch(play):
    """dB that a hard stroke is rougher than one 20 dB softer"""
    return harmonics(play, -12) - harmonics(play, -32)


# TRLC-LINKS: REQ-SND-095
def gains(play):
    """dB of gain in each octave, for noise."""
    x = np.tile(measuring.noise(-24), 2)
    return bands(middle_of(play(x))) - bands(x)


# TRLC-LINKS: REQ-SND-095
def lows(play):
    """dB of 125 Hz against 1 kHz"""
    g = gains(play)
    return g[1] - g[4]


# TRLC-LINKS: REQ-SND-095
def deep(play):
    """dB of 125 Hz against 500 Hz"""
    g = gains(play)
    return g[1] - g[3]


# TRLC-LINKS: REQ-SND-095
def middle(play):
    """dB of the middle, 500 Hz to 1 kHz, against 125 Hz and 4 kHz"""
    g = gains(play)
    return (g[3] + g[4] - g[1] - g[6]) / 2


# TRLC-LINKS: REQ-SND-095
def bright(play):
    """dB of 4 kHz against 250 Hz"""
    g = gains(play)
    return g[6] - g[2]


# TRLC-LINKS: REQ-SND-095
def air(play):
    """dB of 8 kHz against 1 kHz"""
    g = gains(play)
    return g[7] - g[4]


# TRLC-LINKS: REQ-SND-095
def sharp(play):
    """dB of 1 and 2 kHz against 250 Hz"""
    g = gains(play)
    return (g[4] + g[5]) / 2 - g[2]


# TRLC-LINKS: REQ-SND-095
def full(play):
    """dB of 250 Hz against 4 kHz"""
    return -bright(play)


# TRLC-LINKS: REQ-SND-095
def centre(play):
    """octaves of the middle of the spectrum over 1 kHz"""
    power = np.abs(np.fft.rfft(middle_of(play(np.array(measuring.noise(-20)))))) ** 2
    return math.log2((np.fft.rfftfreq(FS, 1 / FS) * power).sum() / power.sum() / 1000)


# TRLC-LINKS: REQ-SND-095
def after(play, x):
    """dB of the second after a chord of half a second against the chord."""
    y = play(x)
    return max(level(y[:, FS * 13 // 20 : FS * 33 // 20]) - level(y[:, : FS // 2]), QUIET)


# TRLC-LINKS: REQ-SND-095
def tail(play):
    """dB of the second after a chord against the chord"""
    return after(play, stopped(np.array(measuring.strum()[: FS // 2]), 1.2))


# TRLC-LINKS: REQ-SND-095
def rest(play):
    """dB of the second after a chord against the chord, with the noise of the pickup"""
    return after(play, let_go(np.array(measuring.strum()[: FS // 2]), 1.2))


# TRLC-LINKS: REQ-SND-095
def quick(play):
    """dB of the tenth of a second in which a quick echo comes against the short note before it"""
    y = middle_of(play(np.concatenate([note(330, 0.04), np.zeros(FS // 2)])))
    return level(y[FS // 10 : FS // 5]) - level(y[: FS // 10])


# TRLC-LINKS: REQ-SND-095
def late(play):
    """dBFS three seconds after a chord"""
    return level(middle_of(play(stopped(np.array(measuring.strum()[: FS // 2]), 3.5)))[3 * FS :])


# TRLC-LINKS: REQ-SND-095
def width(play):
    """dB of the difference of the sides against their sum"""
    y = play(measuring.strum())
    return max(level(y[0] - y[-1]) - level(y[0] + y[-1]), QUIET)


# TRLC-LINKS: REQ-SND-095
def moving(play):
    """dB that a held chord moves up and down in its parts"""
    tones = sorted({GRID * round(200 * 25 ** (k / 15) / GRID) for k in range(16)})
    at = 2 * np.pi * np.arange(7 * FS) / FS
    x = 0.01 * sum(np.sin(f * at + 2.4 * k * k) for k, f in enumerate(tones))
    y = middle_of(play(x))[2 * FS :]
    blocks = np.abs(np.fft.rfft(y.reshape(-1, FS // GRID), axis=1))[:, [f // GRID for f in tones]]
    course = 20 * np.log10(blocks + 1e-6)
    return float(np.mean(np.percentile(course, 95, axis=0) - np.percentile(course, 5, axis=0)))


# TRLC-LINKS: REQ-SND-095
def loss(play):
    """dB that a note loses in a second and a half"""
    y = middle_of(play(note(294, 2)))
    return level(y[FS // 5 : FS // 2]) - level(y[3 * FS // 2 : 2 * FS])


# TRLC-LINKS: REQ-SND-095
def spread(play):
    """dB between soft and hard strokes that are 12 dB apart"""
    strokes = [note(f, 0.4, -14 if k % 2 else -26) for k, f in enumerate((220, 247, 262, 294, 330, 294))]
    parts = [level(p[: FS // 5]) for p in np.split(middle_of(play(np.concatenate(strokes))), 6)[2:]]
    return abs(np.mean(parts[1::2]) - np.mean(parts[::2]))


# TRLC-LINKS: REQ-SND-095
def bottom(play):
    """dB of the lowest string in all that sounds"""
    y = middle_of(play(note(49, 1.5)))[FS // 4 :]
    return partial(y, 49) - level(y)


# TRLC-LINKS: REQ-SND-095
def boomy(play):
    """dB of the fundamental in all that sounds of the low E of a guitar"""
    y = middle_of(play(note(82.41, 1.0, -12)))[FS // 10 :]
    return partial(y, 82.41) - level(y)


# TRLC-LINKS: REQ-SND-095
def over(play, f, ratio):
    """dB of what sounds at `ratio` times a note of f, against the note."""
    y = middle_of(play(note(f, 1.5)))[FS // 2 :]
    return partial(y, ratio * f) - partial(y, f)


# TRLC-LINKS: REQ-SND-095
def octave(play):
    """dB of the octave above a high note"""
    return over(play, 587.33, 2)


# TRLC-LINKS: REQ-SND-095
def climb(play):
    """dB of the octave above a pure tone in what sounds after it, against the tone there"""
    y = middle_of(play(stopped(np.array(measuring.sine(440, -20)[: FS // 2]), 1.2)))[FS * 6 // 10 : FS * 16 // 10]
    return partial(y, 880) - partial(y, 440)


# TRLC-LINKS: REQ-SND-095
def under(play):
    """dBFS of the octave under a bass note"""
    return partial(middle_of(play(note(82.41, 1.5)))[FS // 2 :], 41.2)


# TRLC-LINKS: REQ-SND-095
def third(play):
    """dB of the C over an A, the third in A minor"""
    return over(play, 440, 523.25 / 440)


# TRLC-LINKS: REQ-SND-095
def growing(play, f):
    """dB that a tone of f grows when it is played 30 dB louder."""
    soft, loud = (level(play(np.array(measuring.sine(f, peak)))[:, FS // 2 :]) for peak in (-42, -12))
    return loud - soft


# TRLC-LINKS: REQ-SND-095
def boom(play):
    """dB that a boom at 160 Hz grows when it is played 30 dB louder"""
    return growing(play, 160)


# TRLC-LINKS: REQ-SND-095
def harshness(play):
    """dB that a tone at 3 kHz grows when it is played 30 dB louder"""
    return growing(play, 3000)


# TRLC-LINKS: REQ-SND-095
def shrill(play):
    """dB of a loud tone at 3 kHz over one at 500 Hz"""
    high, low = (level(play(np.array(measuring.sine(f, -12)))[:, FS // 2 :]) for f in (3000, 500))
    return high - low


# TRLC-LINKS: REQ-SND-095
def weight(play):
    """dB of the octaves at 63 and 125 Hz against 1 kHz in a bass note"""
    b = bands(middle_of(play(note(82.41, 1.5))))
    return max(b[0], b[1]) - b[4]


# TRLC-LINKS: REQ-SND-095
def swinging(play):
    """dB of the pulse of a held tone"""
    y = play(10 ** (-24 / 20) * np.sin(2 * np.pi * 1500 / FS * np.arange(6 * FS)))[0][2 * FS :]
    course = [level(y[k : k + FS // 100]) for k in range(0, len(y), FS // 100)]
    return float(np.percentile(course, 95) - np.percentile(course, 5))


# TRLC-LINKS: REQ-SND-095
def ending(play):
    """ms until 40 dB are gone after the hand has stopped the strings"""
    y = np.abs(middle_of(play(let_go(measuring.strum()[: FS // 2]))))
    blocks = np.array([level(y[k : k + 480]) for k in range(0, len(y) - 479, 480)])
    return 10 * int(np.nonzero(blocks > blocks.max() - 40)[0][-1]) - 500


# TRLC-LINKS: REQ-SND-095
def stopping(play):
    """ms in which a string that rings on falls from 12 to 40 dB down"""
    y = middle_of(play(note(110, 4)))
    blocks = np.array([level(y[k : k + 480]) for k in range(0, len(y) - 479, 480)])
    near, gone = (np.nonzero(blocks > blocks.max() - down)[0][-1] for down in (12, 40))
    return 10.0 * int(gone - near) if gone < len(blocks) - 1 else math.inf


# TRLC-LINKS: REQ-SND-095
def ringing(play):
    """ms until a string that rings on is 40 dB down"""
    y = middle_of(play(note(110, 4)))
    blocks = np.array([level(y[k : k + 480]) for k in range(0, len(y) - 479, 480)])
    return 10.0 * int(np.nonzero(blocks > blocks.max() - 40)[0][-1])
