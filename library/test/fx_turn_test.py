#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
"""One control of an effect turned from one setting to another: a quantity that belongs to its name goes the
way and about as far as its name, its unit and the design say.

  python3 library/test/fx_turn_test.py [SOUND ...]

fx_control_sweep.py tells which controls still need a line here."""
import math
import statistics
import sys

from fx_checks import Response, apart_by, cycle, swing, tracks, turn
from fx_knob_test import CHORD, mean_time, one_or_two, peak, put
from fx_pitch_test import added
from fx_reverb_test import echo_density
from fx_rig import main
from fx_signal import (
    FS,
    Spectrum,
    burst,
    envelope,
    impulse,
    ping,
    pitch_track,
    rms,
    silence,
    then,
    tone,
)

WET = {"Mix": 100}
ONCE = {"Mix": 100, "Feedback": 0}
HISS = burst(1.5, 0, 0.1)
SOFT = silence(2) + tone([220, 440, 660], 1, 0.01)  # the pause opens any swell
FIFTH = tone([220], 1) + tone([330], 3)


# TRLC-LINKS: REQ-SND-846
def turns(knob, wanted, **values):
    """A check that a quantity changes by least..most from the first setting of a knob to the second.
    `knob` is (label, first, second); `wanted` is (heard, least, most), and heard(rig, **settings) a number."""
    label, first, second = knob
    heard, least, most = wanted
    def check(rig):
        a, b = (heard(rig, **{**values, label: v}) for v in (first, second))
        yield least <= b - a <= most, f"{label} {first:g} to {second:g}: {heard.__name__} {a:.3g} to {b:.3g}, wanted {least:g} to {most:g} more"
    return check


# ---- quantities ----

# TRLC-LINKS: REQ-SND-846
def treble(rig, **values):
    """dB of 6 to 12 kHz against 300 to 800 Hz, of noise."""
    s = Spectrum(rig.play(HISS, **values)[0], 0.4)
    return s.band(6000, 12000) - s.band(300, 800)


# TRLC-LINKS: REQ-SND-846
def bass(rig, **values):
    """dB of 60 to 120 Hz against 1 to 2 kHz, of noise."""
    s = Spectrum(rig.play(HISS, **values)[0], 0.4)
    return s.band(60, 120) - s.band(1000, 2000)


# TRLC-LINKS: REQ-SND-846
def third(rig, **values):
    """dB of the third harmonic of a tone of 300 Hz."""
    s = Spectrum(rig.play(tone([300], 2, 0.2), **values)[0], 1)
    return s.line(900) - s.line(300)


# TRLC-LINKS: REQ-SND-846
def level_of(hz, side=0):
    """The level in dB of one frequency when a tone of 440 Hz is played."""
    def level(rig, **values):
        return Spectrum(rig.play(tone([440], 2, 0.05), **values)[side], 1).line(hz)
    return level


# TRLC-LINKS: REQ-SND-846
def cents_from(hz, side=0):
    """Cents from hz to the strongest line within a third of an octave of it, when a tone of 440 Hz is played."""
    def cents(rig, **values):
        got = Spectrum(rig.play(tone([440], 2, 0.05), **values)[side], 1).top(hz / 1.26, hz * 1.26)
        return 1200 * math.log2(got / hz)
    return cents


# TRLC-LINKS: REQ-SND-846
def blur(rig, **values):
    """dB of what stands beside a steady tone of 997 Hz, more than 10 Hz away and less than an octave."""
    return Spectrum(rig.play(tone([997], 4, 0.05), **values)[0], 1.5).beside([997], 10, (500, 2000))


# TRLC-LINKS: REQ-SND-846
def lateness(rig, **values):
    """Milliseconds from an impulse to its strongest answer."""
    return Response(rig, **values).late()


# TRLC-LINKS: REQ-SND-846
def last_voice(rig, **values):
    """Milliseconds from an impulse to the last answer that is not 20 dB softer than the strongest."""
    y = Response(rig, **values).impulse[0]
    loud = max(map(abs, y)) / 10
    return max(i for i, v in enumerate(y) if abs(v) > loud) * 1000 / FS


# TRLC-LINKS: REQ-SND-846
def octaves_of_notch(rig, **values):
    """Octaves from 100 Hz to the lowest notch."""
    return math.log2(Response(rig, **values).notches(40)[0] / 100)


# TRLC-LINKS: REQ-SND-846
def sharpness(rig, **values):
    """dB from the middle of the response to its top."""
    levels = [v for _, v in Response(rig, **values).curve(100, 8000)]
    return max(levels) - statistics.median(levels)


# TRLC-LINKS: REQ-SND-846
def hollow(rig, **values):
    """dB from the deepest notch of the response to its middle."""
    levels = [v for _, v in Response(rig, **values).curve(100, 8000)]
    return statistics.median(levels) - min(levels)


# TRLC-LINKS: REQ-SND-846
def hollow_share(rig, **values):
    """The share of the octaves in which the response is 3 dB or more under its top."""
    levels = [v for _, v in Response(rig, **values).curve(100, 8000)]
    return sum(v < max(levels) - 3 for v in levels) / len(levels)


# TRLC-LINKS: REQ-SND-846
def hump(rig, **values):
    """dB of 95 Hz against 1 kHz."""
    s = Spectrum(rig.play(tone([95, 1000], 2, 0.02), **values)[0], 1)
    return s.line(95) - s.line(1000)


# TRLC-LINKS: REQ-SND-846
def wavering(rig, **values):
    """Cents to each side by which a steady tone wavers."""
    return swing(tracks(rig, **values)[0])


# TRLC-LINKS: REQ-SND-846
def early_wavering(rig, **values):
    """The same in the second half second of the tone alone."""
    return swing(tracks(rig, 1, **values)[0][:100])


# TRLC-LINKS: REQ-SND-846
def turnings(rig, **values):
    """How often in a second the pitch of a steady tone turns round. A turn counts from 3 cents on."""
    track, count, way, extreme = tracks(rig, 6, **values)[0], 0, 1, -math.inf
    for v in track:
        extreme = max(extreme, way * v)
        if way * v < extreme - 3:
            count, way, extreme = count + 1, -way, -way * v
    return count / (len(track) / 200)


# TRLC-LINKS: REQ-SND-846
def pulsing(hz):
    """The level of a steady tone, every 2 ms from 1 s on, as a share of its largest."""
    def levels(rig, **values):
        e = [10 ** (v / 20) for v in envelope(rig.play(tone([hz], 4, 0.05), **values)[0], 0.002)[500:]]
        return [v / max(e) for v in e]
    return levels


# TRLC-LINKS: REQ-SND-846
def depth(rig, **values):
    """dB from the lowest to the highest level of a steady tone."""
    e = pulsing(1000)(rig, **values)
    return 20 * math.log10(max(e) / (min(e) + 1e-9))


# TRLC-LINKS: REQ-SND-846
def squareness(rig, **values):
    """How far the level of a pulse is from its middle on average: 1 for a square, 0.64 for a sine, 0.5 for a
    triangle."""
    e = pulsing(2000)(rig, **values)
    top, bottom = max(e), min(e)
    return sum(abs(2 * (v - bottom) / (top - bottom) - 1) for v in e) / len(e)


# TRLC-LINKS: REQ-SND-846
def steepness(hz):
    """The largest change of the level of a steady tone in 10 ms, as a share of its largest level."""
    levels = pulsing(hz)
    def steep(rig, **values):
        e = levels(rig, **values)
        return max(abs(b - a) for a, b in zip(e, e[5:], strict=False))
    return steep


# TRLC-LINKS: REQ-SND-846
def climb(rig, **values):
    """The same as steepness, upwards only: how fast the sound comes back."""
    e = pulsing(1000)(rig, **values)
    return max(b - a for a, b in zip(e, e[5:], strict=False))


# TRLC-LINKS: REQ-SND-846
def pulse_rate(rig, **values):
    """How often in a second a steady tone gets louder and softer, once a rotor has its speed."""
    e = [10 ** (v / 20) for v in envelope(rig.play(tone([1500], 14, 0.05), **values)[0], 0.005)[1000:]]
    mean = sum(e) / len(e)
    return max((r / 20 for r in range(5, 80)), key=lambda hz: abs(turn([v - mean for v in e], hz)))


# TRLC-LINKS: REQ-SND-846
def level_between(x, start, end):
    """A quantity: the level in dB of the answer to x between two times."""
    def level(rig, **values):
        return rms(rig.play(x, **values)[0], start, end)
    return level


# TRLC-LINKS: REQ-SND-846
def second_repeat(time):
    """A quantity: dB from the first repeat of a short tone to the second, `time` seconds later."""
    x = then(tone([500], 0.4), 3 * time)
    def step(rig, **values):
        y = rig.play(x, **{"Time": 1000 * time, **values})[0]
        first, second = (rms(y, k * time + 0.15, k * time + 0.35) for k in (1, 2))
        return second - first
    return step


# TRLC-LINKS: REQ-SND-846
def opening(rig, **values):
    """Milliseconds until a soft steady tone has come up to half of its amplitude, after a pause that opens any swell."""
    e = envelope(rig.play(silence(2) + tone([500], 2.5, 0.02), **values)[0], 0.002)
    return 2 * next(i for i, v in enumerate(e) if v > e[-1] - 6)


# TRLC-LINKS: REQ-SND-846
def sliding(x, start, hz):
    """A quantity: milliseconds from `start` s into x until the answer has come within 50 cents of hz."""
    def slide(rig, **values):
        track = pitch_track(rig.play(x, **values)[0], hz)[round(200 * start):round(200 * start) + 380]
        return 5 * max((i for i, v in enumerate(track) if abs(v) > 50), default=0)
    return slide


# TRLC-LINKS: REQ-SND-846
def added_time(rig, **values):
    """Milliseconds from a short tone to the middle of what is added to it."""
    return mean_time(added(rig, then(ping(600, 0.03), 0.3), **values), 0)


# TRLC-LINKS: REQ-SND-846
def left_of(hz):
    """A quantity: dB by which a frequency is louder on the left than on the right."""
    def lead(rig, **values):
        left, right = (Spectrum(y, 1).line(hz) for y in rig.play(tone([440], 2, 0.05), **values))
        return left - right
    return lead


# TRLC-LINKS: REQ-SND-846
def apartness(rig, **values):
    """dB of the difference of the sides against the left one, of noise."""
    left, right = rig.play(HISS, **values)
    return apart_by([left], [right])


# TRLC-LINKS: REQ-SND-846
def between_sides(rig, **values):
    """The level in dB of the difference of the sides when a tone of 440 Hz is played."""
    left, right = rig.play(tone([440], 2, 0.05), **values)
    return Spectrum([a - b for a, b in zip(left, right, strict=True)], 1).line(440)


# TRLC-LINKS: REQ-SND-846
def loud_treble(rig, **values):
    """dB of 1.5 to 6 kHz against 100 to 400 Hz of a loud low note."""
    s = Spectrum(rig.play(tone([110 * k for k in range(1, 40)], 1.5, 0.02), **values)[0], 0.5)
    return s.band(1500, 6000) - s.band(100, 400)


# TRLC-LINKS: REQ-SND-846
def density(rig, **values):
    """The density of the echoes 50 ms after a click, 1 for noise."""
    return echo_density(rig.play(impulse(0.5), **values)[0], 0.05)


# TRLC-LINKS: REQ-SND-846
def crest(rig, **values):
    """dB from the mean level of the answer to an impulse to its largest sample."""
    y = Response(rig, 0.3, **values).impulse[0]
    return 20 * math.log10(max(map(abs, y)) + 1e-9) - rms(y)


# ---- checks of one sound ----

# TRLC-LINKS: REQ-SND-832
def frozen(rig):
    """What was played last goes on under Freeze, and ends with it."""
    x = tone([440], 2) + silence(4)
    y = rig.play(x, [(round(1.5 * FS), {"Freeze": 1}), (round(4.5 * FS), {"Freeze": 0})], Reach=500, **ONCE)[0]
    yield rms(y, 3, 4.4) > -45, f"held at {rms(y, 3, 4.4):.0f} dBFS"
    yield rms(y, 5.7, 6) < -70, f"released to {rms(y, 5.7, 6):.0f} dBFS"


# TRLC-LINKS: REQ-SND-838
def swept_carrier(rig):
    """Rate is how often in a second the oscillator goes up and down by Sweep."""
    for rate in (0.5, 2):
        y = rig.play(tone([100], 2.2 / rate), Freq=1000, Sweep=10, Rate=rate, Touch=0, Shape=0, Tone=16, **WET)[0]
        for part, carrier in ((0.25, 1782), (0.75, 561)):
            at, wide = (1 + part) / rate, 0.03 / rate
            got = Spectrum(y, at - wide, at + wide).top(carrier * 0.7, carrier * 1.4)
            yield abs(got - carrier) < 100 + 0.05 * carrier, f"Rate {rate}: after {at:.2f} s {got:.0f} Hz, wanted {carrier} with 100 to each side"


TABLE = {
    "delay/bucket_delay": [cycle(0.5, Rate=2, Mod=100, Time=100, **ONCE), cycle(0.25, Rate=4, Mod=100, Time=100, **ONCE),
                           turns(("Grit", 0, 100), (third, 10, 60), Mod=0, **ONCE),
                           turns(("Tone", 0, 100), (treble, 12, 60), Time=100, Mod=0, **ONCE)],
    "delay/filter_delay": [turns(("Resonance", 0, 100), (sharpness, 6, 30), Sweep=0, Touch=0, Type=1, Filter=900, Time=100, **ONCE),
                           turns(("Resonance", 0, 100), (second_repeat(0.6), -10.5, -8), Sweep=0, Touch=0, Type=0, Filter=6000, Feedback=90, **WET)],
    # an average pass loses 0.9 in the grains; Plain alone does not
    "delay/glass_grains": [turns(("Feedback", 30, 90), (second_repeat(0.6), 8, 11), Plain=100, Pitch=1, **WET),
                           turns(("High Cut", 1, 16), (treble, 8, 45), Plain=100, **ONCE),
                           turns(("Grain", 60, 400), (blur, -60, -6), Pitch=1, Plain=0, **ONCE),
                           turns(("Plain", 0, 100), (level_of(440), 40, 300), Pitch=3, **ONCE)],
    "delay/grain_cloud": [frozen, one_or_two("Spread", CHORD, **ONCE),
                          turns(("Grain", 20, 300), (blur, -60, -6), Octaves=0, Scatter=0, **ONCE),
                          turns(("Feedback", 0, 85), (level_between(burst(0.3, 2), 1, 1.5), 20, 300), Reach=100, **WET)],
    "delay/lofi_delay": [turns(("Jitter", 0, 100), (blur, 10, 80), Rate=8, Bits=14, **ONCE)],
    "delay/ping_pong_delay": [turns(("High Cut", 1, 16), (treble, 8, 60), Width=0, Time=100, **ONCE)],
    "delay/pitch_delay": [turns(("Fine", -50, 50), (cents_from(440), 96, 104), Interval=0, Time=100, **ONCE),
                          turns(("High Cut", 1, 16), (treble, 8, 60), Interval=0, Time=100, **ONCE)],
    "delay/pulse_delay": [turns(("Pulse", 0, 100), (depth, 10, 200), Soft=100, Pan=0, Pulses=2, Time=500, **ONCE),
                          turns(("Soft", 0, 100), (squareness, -0.5, -0.12), Pulse=80, Pan=0, Pulses=2, Time=500, **ONCE)],
    # Two pieces of noise with the gains g and 1 - g: over a fade their power is 2/3 on average, beside it 1.
    # The fade is all of a piece at 0 and an eighth of it at 100: -1.76 and -0.18 dB.
    "delay/reverse_delay": [turns(("Feedback", 0, 90), (level_between(burst(0.3, 2.2), 1.2, 2), 20, 300), Time=200, **WET),
                            turns(("Edge", 0, 100), (level_between(burst(8, 0, 0.1), 1, 8), 1.2, 2), Time=100, **ONCE),
                            turns(("High Cut", 1, 16), (treble, 8, 60), Time=100, **ONCE)],
    "delay/smear_delay": [turns(("Mod", 0, 100), (wavering, 1, 30), Smear=100, Time=100, **ONCE)],
    "delay/stutter": [cycle(0.4, Slice=100, Auto=1, Repeats=2, Fade=6), cycle(1.2, Slice=100, Auto=1, Repeats=6, Fade=6)],
    # the gain is the square of a line that rises for Swell ms: half after 0.71 of it
    "delay/swell_delay": [turns(("Swell", 100, 1000), (opening, 500, 760), Time=200, Sens=24, **ONCE),
                          turns(("Sens", -24, 24), (opening, 500, 900), Swell=1000, Time=200, **ONCE),
                          turns(("Feedback", 30, 90), (second_repeat(0.6), 8, 11), Swell=30, **WET),
                          turns(("High Cut", 1, 16), (treble, 8, 60), Time=100, **ONCE)],
    "delay/tape_echo": [turns(("Bump", 0, 4), (hump, 3.3, 4.7), Time=100, Drive=0, **ONCE, **{"Wow Flutter": 0})],
    "delay/three_head_echo": [turns(("Tone", 1, 12), (treble, 12, 60), Time=100, Heads=1, **ONCE)],
    "reverb/bloom": [turns(("Sens", -24, 24), (level_between(SOFT, 2, 2.2), -80, -6), Rise=1000, **WET)],
    "reverb/chamber": [turns(("Density", 0, 100), (density, 0.15, 1.2), **{"Pre Delay": 0}, **WET)],
    "reverb/gated_reverb": [turns(("Release", 5, 500), (level_between(burst(0.03, 1), 0.4, 0.5), 20, 300), **{"Open Time": 200}, **WET),
                            turns(("Threshold", -60, 0), (level_between(burst(0.5, 0.5, 0.02), 0.1, 0.5), -300, -40), **WET)],
    "reverb/lofi_reverb": [turns(("Bits", 5, 14), (blur, -90, -15), Rate=32, Warp=0, **WET)],
    "reverb/spring": [turns(("Low Cut", 20, 800), (bass, -60, -10), **WET), turns(("Wobble", 0, 100), (wavering, 1, 60), Decay=0.5, **WET)],
    "reverb/echo_room": [turns(("Drive", 0, 100), (third, 10, 60), Space=0, Time=100, **ONCE),
                         turns(("Tone", 1, 12), (treble, 12, 60), Space=0, Time=100, **ONCE)],
    "reverb/reverse_reverb": [turns(("Smooth", 0, 100), (crest, -40, -6), Repeat=0, **WET),
                              turns(("Repeat", 0, 80), (level_between(burst(0.1, 1.4), 0.7, 1.3), 6, 300), Time=300, **WET)],
    "modulation/auto_pan": [turns(("Doppler", 0, 100), (wavering, 1, 60), Speed=1, Depth=100, Wave=0)],
    "modulation/barber_phaser": [turns(("Depth", 0, 100), (hollow, 10, 80), Speed=0, **WET),
                                 turns(("Width", 5, 100), (hollow_share, 0.1, 0.8), Speed=0, Depth=100, **WET),
                                 turns(("Low", 60, 400), (octaves_of_notch, 2.4, 3.1), Speed=0, Depth=100, **WET)],
    "modulation/bit_crusher": [turns(("Drive", 0, 30), (third, 30, 150), Bits=16, Rate=48, Sweep=0, Smooth=0, **WET)],
    "modulation/classic_flanger": [turns(("Manual", 0.2, 5), (lateness, 4.5, 5.1), Depth=0, Feedback=0, Damp=0, **WET),
                                   turns(("Damp", 0, 100), (treble, -30, -4), Depth=0, Feedback=92, **WET),
                                   one_or_two("Spread", CHORD, Speed=2, Depth=100, Feedback=0, **WET)],
    "modulation/drift_chorus": [turns(("Rate", 0.5, 6), (turnings, 3, 20), Depth=100, Flutter=0, **WET)],
    # seven steps of 1.55 ms from the first voice to the last
    "modulation/eight_voice_chorus": [turns(("Depth", 0, 100), (depth, 6, 200), **WET),
                                      turns(("Size", 0, 100), (last_voice, 10.4, 11.3), Depth=0, Width=0, Tone=16, **WET)],
    "modulation/four_stage_phaser": [turns(("Warmth", 0, 100), (third, 10, 80), Depth=0, Mix=100)],
    "modulation/frequency_shifter": [turns(("Fine", -10, 10), (cents_from(440), 74, 83), Shift=0, Feedback=0, **WET),
                                     turns(("Opposite", 0, 1), (cents_from(440, side=1), -84, -75), Shift=0, Fine=10, Feedback=0, **WET)],
    "modulation/lamp_phaser": [turns(("Depth", 0, 100), (depth, 3, 60)), turns(("Lamp", 0, 100), (depth, -60, -1), Speed=5),
                               turns(("Drive", 0, 100), (third, 10, 60), Depth=0, **WET)],
    "modulation/optical_tremolo": [turns(("Cell Lag", 5, 150), (climb, -1, -0.3), Shape=100, Speed=4, Depth=100),
                                   turns(("Shape", 0, 100), (squareness, 0.08, 0.4), Speed=1, Depth=100, **{"Cell Lag": 5})],
    "modulation/pattern_tremolo": [turns(("Soft", 1, 60), (steepness(2000), -1, -0.4), Pattern=6, Speed=1, Length=50, Pan=0, Depth=100)],
    "modulation/pitch_vibrato": [turns(("Rise", 100, 2000), (early_wavering, -60, -20), Depth=50, Shape=0)],
    "modulation/ring_modulator": [swept_carrier],
    "modulation/rotary_speaker": [turns(("Slow Rate", 0.5, 2), (pulse_rate, 1.35, 1.65), Rotor=0, Drive=0, **{"Horn Drum": 100}),
                                  turns(("Drive", 0, 100), (third, 10, 80), Rotor=2, **{"Horn Drum": 50})],
    "modulation/scanner_vibrato": [turns(("Drive", 0, 100), (third, 10, 80), Mode=0, **WET),
                                   one_or_two("Spread", CHORD, Mode=4, **WET)],
    "modulation/stage_phaser": [one_or_two("Spread", CHORD, Speed=2, Depth=100, Feedback=0, **WET),
                                turns(("Feedback", 0, 90), (sharpness, 6, 40), Depth=0, Mix=50)],
    "modulation/string_ensemble": [cycle(0.5, **{"Slow Rate": 2, "Fast Depth": 0, "Slow Depth": 100}, **WET),
                                   cycle(1.0, **{"Slow Rate": 1, "Fast Depth": 0, "Slow Depth": 100}, **WET)],
    "modulation/tape_flanger": [turns(("Mix", 0, 100), (wavering, 3, 60), Speed=1, Depth=1, Wow=0),
                                turns(("Wow", 0, 100), (wavering, 1, 30), Depth=0, **WET)],
    "modulation/touch_tremolo": [cycle(0.5, Speed=2, Depth=100, **{"Touch Speed": 0, "Touch Depth": 0}),
                                 cycle(0.25, Speed=4, Depth=100, **{"Touch Speed": 0, "Touch Depth": 0})],
    "modulation/touch_flanger": [turns(("Manual", 0.5, 8), (lateness, 7.2, 7.8), Range=0, Feedback=0, **WET),
                                 turns(("Feedback", 0, 90), (sharpness, 6, 40), Range=0, Manual=1, **WET)],
    "modulation/touch_phaser": [turns(("Rest", 150, 2000), (octaves_of_notch, 3.5, 3.95), Range=0, Feedback=0),
                                turns(("Feedback", 0, 85), (sharpness, 6, 40), Range=0, **WET)],
    "filter/auto_wah": [one_or_two("Spread", CHORD, Speed=4, Depth=100, **WET)],
    "filter/chord_resonator": [turns(("Damp", 0, 100), (treble, -90, -10), **WET)],
    "filter/comb_filter": [turns(("Damp", 0, 100), (treble, -60, -10), Feedback=90, **WET), cycle(0.5, Speed=2, Sweep=3, **WET),
                           cycle(0.25, Speed=4, Sweep=3, **WET)],
    "filter/filter_bank": [cycle(2.0, Speed=4, Pattern=0, Depth=100, **WET), cycle(1.0, Speed=8, Pattern=0, Depth=100, **WET),
                           turns(("Soft", 2, 400), (steepness(500), -1, -0.3), Speed=2, Pattern=2, Depth=100, **WET)],
    "filter/ladder_filter": [cycle(0.5, Speed=2, Sweep=2, Touch=0, **WET), cycle(0.25, Speed=4, Sweep=2, Touch=0, **WET)],
    "filter/pedal_wah": [put(peak, ("Heel", (200, 700)), Pedal=0, Body=0, **WET)],
    "filter/random_filter": [turns(("Resonance", 0, 100), (sharpness, 6, 50), Range=0, Type=1, **WET),
                             turns(("Glide", 2, 300), (steepness(900), -1, -0.2), Speed=3, Range=6, Resonance=80, **WET),
                             turns(("Stereo", 0, 1), (apartness, 40, 300), Range=6, **WET)],
    "filter/step_filter": [turns(("Resonance", 0, 100), (sharpness, 6, 50), Range=0, Low=900, **WET),
                           put(peak, ("Low", (120, 1000)), Range=0, Resonance=100, **WET),
                           turns(("Glide", 2, 300), (steepness(500), -1, -0.2), Speed=1, Range=5, Low=100, Pattern=3, **WET)],
    "filter/tracking_filter": [turns(("Resonance", 0, 100), (sharpness, 6, 50), Touch=0, Type=1, **WET),
                               turns(("Touch", -3, 4), (loud_treble, 10, 80), Harmonic=2, Type=0, Resonance=0, **WET)],
    "filter/twin_filter": [cycle(0.5, Speed=2, Move=2, Motion=0, **WET), cycle(0.25, Speed=4, Move=2, Motion=1, **WET)],
    "filter/vowel_filter": [cycle(0.5, Speed=2, Move=100, Touch=0, **WET), cycle(0.25, Speed=4, Move=100, Touch=0, **WET),
                            turns(("Clarity", 0, 100), (sharpness, 3, 30), Touch=0, **WET)],
    "pitch/analog_octaver": [turns(("Octave 1", 25, 100), (level_of(220), 10.5, 13), Direct=0, Shape=0, **{"Octave 2": 0}),
                             turns(("Octave 2", 25, 100), (level_of(110), 10.5, 13), Direct=0, Shape=0, **{"Octave 1": 0}),
                             turns(("Tone", 150, 3000), (level_of(660), 10, 60), Direct=0, Shape=100, **{"Octave 1": 100, "Octave 2": 0}),
                             turns(("Direct", 25, 100), (level_of(440), 11.5, 12.5), **{"Octave 1": 0, "Octave 2": 0})],
    "pitch/chord_shifter": [turns(("Level 1", 25, 100), (level_of(880), 11, 13), Direct=0, **{"Shift 1": 12, "Level 2": 0}),
                            *(turns((f"Fine {v}", -50, 50), (cents_from(440), 95, 105),
                                    **{"Shift 1": 0, "Shift 2": 0, "Direct": 0, f"Level {v}": 100, f"Level {3 - v}": 0}) for v in (1, 2))],
    # the right copy waits 0.6 of what the left one does
    "pitch/detune": [turns(("Delay", 0, 40), (lateness, 36, 44), Detune=0, **WET)],
    "pitch/dual_shifter": [turns(("Level 1", 25, 100), (level_of(880), 11, 13), Direct=0, **{"Shift 1": 12, "Fine 1": 0, "Level 2": 0}),
                           turns(("Level 2", 25, 100), (level_of(880), 11, 13), Direct=0, **{"Shift 2": 12, "Fine 2": 0, "Level 1": 0}),
                           turns(("Direct", 25, 100), (level_of(440), 11.5, 12.5), **{"Level 1": 0, "Level 2": 0}),
                           turns(("Spread", 0, 100), (left_of(880), 20, 300), Direct=0, **{"Shift 1": 12, "Fine 1": 0, "Level 2": 0}),
                           *(turns((f"Fine {v}", -50, 50), (cents_from(440), 95, 105),
                                   **{f"Shift {v}": 0, "Direct": 0, f"Level {v}": 100, f"Level {3 - v}": 0}) for v in (1, 2))],
    "pitch/feedback_sustainer": [turns(("Feedback", 25, 100), (level_of(880), 11.5, 12.5), Harmonic=2, Rise=50, Direct=0, Vibrato=0, Grit=0)],
    # one pole of Glide ms: a fifth is within 50 cents after 2.6 of them
    "pitch/follow_synth": [turns(("Glide", 2, 400), (sliding(FIFTH, 1, 330), 750, 1350), Octave=0, Detune=0, **WET),
                           turns(("Touch", 0, 6), (loud_treble, 10, 80), Filter=300, **WET)],
    "pitch/octave_stack": [turns(("Direct", 25, 100), (level_of(440), 11.5, 12.5), Up=0, Down=0, **{"Down 2": 0}),
                          turns(("Tone", 0.5, 12), (level_of(880), 5, 60), Up=100, Down=0, Direct=0)],
    # in A minor the third over A is 3 semitones wide, that over C 4
    "pitch/scale_harmony": [turns(("Level 1", 25, 100), (level_of(880), 11, 13), Direct=0, **{"Voice 1": 7, "Level 2": 0}),
                            turns(("Level 2", 25, 100), (level_of(880), 11, 13), Direct=0, Spread=0, **{"Voice 2": 7, "Level 1": 0}),
                            turns(("Direct", 25, 100), (level_of(440), 11.5, 12.5), **{"Level 1": 0, "Level 2": 0}),
                            turns(("Spread", 0, 100), (left_of(880), 20, 300), Direct=0, **{"Voice 1": 7, "Level 2": 0}),
                            turns(("Glide", 1, 200), (sliding(tone([220], 1) + tone([261.63], 2), 1, 329.63), 100, 200), Direct=0,
                                  Spread=0, **{"Voice 1": 2, "Level 2": 0})],
    # from the first step to the octave: 50 cents of 1200 are left after 3.2 times Glide
    "pitch/step_shifter": [turns(("Glide", 1, 200), (sliding(tone([440], 4), 2, 880), 550, 800), Pattern=0, Speed=0.5, **WET)],
    "pitch/twelve_string": [turns(("Octave", 25, 100), (level_of(880), 11, 13), Unison=0, Tuning=0, Split=1000),
                            turns(("Tracking", 0, 1), (added_time, 2, 20), Octave=100, Unison=0, Tuning=0, Strum=0, Split=1000)],
    # a tone at half and twice the border goes from one side to the other
    "utility/band_splitter": [turns(("Split", 220, 880), (left_of(440), 30, 60)), turns(("Join", 0, 1), (apartness, -300, -40)),
                              turns(("Low", -40, 12), (level_of(440), 51, 53), Split=2000)],
    "utility/gain_pan": [turns(("Mute", 0, 1), (level_of(440), -300, -80))],
    "utility/stereo_maker": [turns(("Bass Mono", 30, 800), (between_sides, -14, -9))],  # second order, 440 of 800 Hz: -11
}

if __name__ == "__main__":
    sys.exit(main(TABLE, sys.argv[1:]))
