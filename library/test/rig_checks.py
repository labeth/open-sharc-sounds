# SPDX-License-Identifier: GPL-3.0-or-later
# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
"""The kinds of promises of the rigs. Each check takes a Player and says what the rig does not do.

A place is the name of a snapshot, the same and a sound that is taken out of it, or an end of the pedal."""
import math

import numpy as np
import rig as measuring
from rig_measures import middle_of, over
from rig_player import FS, at_least, at_most, hum, level, note

PULSE = 3  # dB between the loud and the soft part of a pulse


# TRLC-LINKS: REQ-SND-095
def least(measure, place, value):
    """The measure is at least this in one place."""
    # TRLC-LINKS: REQ-SND-095
    def check(player):
        return at_least(measure(player.take(place)), value, f"{place}: {measure.__doc__}")
    return check


# TRLC-LINKS: REQ-SND-095
def most(measure, place, value):
    """The measure is at most this in one place."""
    # TRLC-LINKS: REQ-SND-095
    def check(player):
        return at_most(measure(player.take(place)), value, f"{place}: {measure.__doc__}")
    return check


# TRLC-LINKS: REQ-SND-095
def more(measure, places, value):
    """The measure is higher in the first of two places than in the other, by at least this."""
    place, other = places
    # TRLC-LINKS: REQ-SND-095
    def check(player):
        change = measure(player.take(place)) - measure(player.take(other))
        return at_least(change, value, f"{place} against {other}: {measure.__doc__}")
    return check


# TRLC-LINKS: REQ-SND-095
def turned(measure, value):
    """The pedal raises the measure by at least this from the heel to the toe."""
    return more(measure, ("toe", "heel"), value)


# TRLC-LINKS: REQ-SND-095
def rising(player):
    """The swell takes the pick away; without it the pick is there."""
    x = np.concatenate([np.zeros(FS // 2), note(196, 2)]) + hum(FS * 5 // 2)
    slow, quick = (rise(player.one(x, name)[FS // 2 :]) for name in ("Swell", "Bells"))
    return at_least(slow, 200, "ms until a swell is there") + at_most(quick, 60, "ms until a bell is there")


# TRLC-LINKS: REQ-SND-095
def rise(y):
    """ms until a note is within 6 dB of its loudest 10 ms."""
    blocks = np.array([level(y[k : k + 480]) for k in range(0, len(y) - 479, 480)])
    return 10 * int(np.argmax(blocks > blocks.max() - 6))


# TRLC-LINKS: REQ-SND-095
def pulsing(shot, rate, off=()):
    """The level goes up and down at a rate in Hz; `off` are sounds that beat by themselves."""
    # TRLC-LINKS: REQ-SND-095
    def check(player):
        x = 10 ** (-24 / 20) * np.sin(2 * np.pi * 1500 / FS * np.arange(8 * FS))
        out = player.hear(x, player.shot(shot), off=off)[0][4 * FS :]  # one side: two microphones cancel; a rotor needs time
        size = FS // 100
        course = np.sqrt(np.mean(out[: len(out) // size * size].reshape(-1, size) ** 2, axis=1))
        spectrum = np.abs(np.fft.rfft(course - course.mean()))
        peak = np.fft.rfftfreq(len(course), 0.01)[spectrum.argmax()]
        depth = 20 * math.log10(np.percentile(course, 95) / np.percentile(course, 5))
        near = max(8, 100 * 0.25 / rate)  # %: four seconds tell rates apart that differ by 0.25 Hz
        return (at_least(depth, PULSE, f"{shot}: dB of the pulse")
                + at_most(abs(peak - rate) / rate * 100, near, f"{shot}: % that the pulse is off {rate} Hz"))
    return check


# TRLC-LINKS: REQ-SND-095
def bounced(player):
    """One echo after 125 ms, and none after it."""
    x = np.concatenate([np.zeros(FS // 10), note(330, 0.04), np.zeros(FS // 2)])
    out = player.one(x, "Bounce")
    first, second = (level(out[FS // 10 + k * FS // 8 :][: FS // 20]) for k in (1, 2))
    direct = level(out[FS // 10 :][: FS // 20])
    return (at_least(first - direct, -12, "dB of the echo against the note")
            + at_most(second - first, -20, "dB of a second echo against the first"))


# TRLC-LINKS: REQ-SND-095
def second_voice(player):
    """Over an A of the key of A minor, the C."""
    both, alone = (over(player.take(name), 440, 523.25 / 440) for name in ("Harmony", "Alone"))
    return (at_least(both, -12, "dB of the third against the note")
            + at_least(both - alone, 15, "dB that the switch adds to the third"))


# TRLC-LINKS: REQ-SND-095
def course(player, shot, seconds):
    """dBFS every 10 ms of what follows a short note."""
    out = player.hear(np.concatenate([note(440, 0.04), np.zeros(int(seconds * FS))]), player.shot(shot))
    return np.array([level(out[:, k : k + 960]) for k in range(0, int(seconds * FS), 480)])


# TRLC-LINKS: REQ-SND-095
def echoes(shot, *beats):
    """An echo of a short note stands out at each of these places, in quarter notes at the tempo of the rig."""
    # TRLC-LINKS: REQ-SND-095
    def check(player):
        beat = 60 / player.rig["tempo"]
        got = course(player, shot, max(beats) * beat + 0.2)
        for place in beats:
            at = round(place * beat * 100)
            yield from at_least(got[at : at + 5].max() - got[at - 5 : at - 1].max(), 6, f"{shot}: dB of the echo at {at * 10} ms")
    return check


# TRLC-LINKS: REQ-SND-095
def steps_back(shot, sound, value):
    """The echo of a sound is softer while the player plays than after it: by at least this."""
    # TRLC-LINKS: REQ-SND-095
    def check(player):
        playing = measuring.plucks((220, 262, 294, 330, 294, 262, 220, 262), 0.3, -14)
        x, end = np.concatenate([playing, np.zeros(FS)]), len(playing)
        both, alone = (middle_of(player.take(place)(x)) for place in (shot, (shot, sound)))
        echo = both - alone
        change = level(echo[end : end + FS // 2]) - level(echo[end - FS // 2 : end])
        return at_least(change, value, f"{shot}: dB that the echo rises after the last note")
    return check
