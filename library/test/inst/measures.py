# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
# SPDX-License-Identifier: GPL-3.0-or-later
"""What the instrument tests measure on a signal at 48 kHz."""
import numpy as np
from scipy.signal import butter, detrend, sosfiltfilt

FS = 48000


# TRLC-LINKS: REQ-SND-876
def db(x):
    return 20 * np.log10(np.maximum(np.abs(x), 1e-12))


# TRLC-LINKS: REQ-SND-876
def peak_db(x):
    return float(db(np.max(np.abs(x))))


# TRLC-LINKS: REQ-SND-873
def spectrum(x):
    """Magnitudes (a Blackman-Harris window, sidelobes under -92 dB) and the bin width in Hz."""
    n = len(x)
    t = 2 * np.pi * np.arange(n) / n
    w = 0.35875 - 0.48829 * np.cos(t) + 0.14128 * np.cos(2 * t) - 0.01168 * np.cos(3 * t)
    return np.abs(np.fft.rfft(x * w)), FS / n


# TRLC-LINKS: REQ-SND-870
def partial(x, f):
    """The frequency of the strongest partial within half a semitone of f."""
    s, w = spectrum(x)
    lo, hi = int(f / 1.03 / w), int(f * 1.03 / w) + 2
    k = lo + int(np.argmax(s[lo:hi]))
    a, b, c = np.log(s[k - 1:k + 2] + 1e-30)
    return (k + 0.5 * (a - c) / (a - 2 * b + c)) * w


# TRLC-LINKS: REQ-SND-870
def cents(x, f):
    """How far the strongest harmonic lies from its place over the note f."""
    s, w = spectrum(x)
    first = int(0.9 * f / w)
    k = max(1, round((first + int(np.argmax(s[first:]))) * w / f))
    return float(1200 * np.log2(partial(x, k * f) / (k * f)))


# TRLC-LINKS: REQ-SND-873
def between_harmonics(x, f):
    """Energy off the harmonics of f, in dB against all of it, from 40 Hz to 20 kHz."""
    s, w = spectrum(x)
    at = np.arange(len(s)) * w
    off = np.abs(at / f - np.round(at / f)) * f > 6 * w
    band = (at > 40) & (at < 20000)
    return float(10 * np.log10(np.sum(s[off & band] ** 2) / np.sum(s[band] ** 2) + 1e-20))


# TRLC-LINKS: REQ-SND-873
def aliases(x, f):
    """The same for a sound that may have a voice one or two octaves lower."""
    return min(between_harmonics(x, f / k) for k in (1, 2, 4))


# TRLC-LINKS: REQ-SND-872
def brightness(x):
    """The centre of the amplitude spectrum, in octaves over 1 Hz."""
    s, w = spectrum(x)
    s = np.where(s > 1e-4 * s.max(), s, 0)
    return float(np.log2(np.sum(s * np.arange(len(s))) * w / np.sum(s)))


# TRLC-LINKS: REQ-SND-888
def centre(x):
    """The centre of the power spectrum over 20 Hz, in Hz: of a noise it is its band."""
    power = np.abs(np.fft.rfft(x)) ** 2
    f = np.arange(len(power)) * FS / len(x)
    heard = f > 20
    return float(2 ** (np.sum(power[heard] * np.log2(f[heard])) / np.sum(power[heard])))


# TRLC-LINKS: REQ-SND-871
def treble(x):
    """The signal over 8 kHz, as magnitudes."""
    return np.abs(sosfiltfilt(butter(6, 8000, 'highpass', fs=FS, output='sos'), x))


# TRLC-LINKS: REQ-SND-871
def click(x, at, fresh=0.0):
    """The treble within 4 ms of sample `at`, in dB against the loudest treble of the 60 ms before
    it, or `fresh` (the treble that the new note has when it starts from silence), and not less than
    -24 dB of the signal: a sine cut off at its peak reaches 15 to 20."""
    y = treble(x)
    held = np.max(y[at - 2880:at - 240])
    floor = 10 ** (-24 / 20) * np.max(np.abs(x[at - 2880:at]))
    return float(db(np.max(y[at - 192:at + 192]) / max(held, floor, fresh)))


# TRLC-LINKS: REQ-SND-886
def rms_db(x):
    return float(db(np.sqrt(np.mean(np.square(x, dtype=float)))))


# TRLC-LINKS: REQ-SND-886
def loudness(x, ms=100):
    """The loudest `ms`, in dB: a short sound is not quiet for being short."""
    power = np.convolve(np.mean(np.square(x, dtype=float), 0), np.ones(48 * ms) / (48 * ms), 'same')
    return float(10 * np.log10(power.max() + 1e-20))


# TRLC-LINKS: REQ-SND-885
def envelope(x):
    """The level of all channels over 10 ms, a value per millisecond."""
    power = np.convolve(np.mean(np.square(x, dtype=float), 0), np.ones(480) / 480, 'same')
    return np.sqrt(np.maximum(power[::48], 1e-14))


# TRLC-LINKS: REQ-SND-885
def lowest_period(x, f):
    """The period of the wave in periods of f, a power of two; 0 when it has none."""
    for k in (4, 2, 1, 0.5, 0.25):
        if between_harmonics(x, f * k) < -20:
            return 1 / k
    return 0


# TRLC-LINKS: REQ-SND-885
def tone_change(x):
    """Octaves by which the centre of the spectrum moves from 20 ms to 0.6 s."""
    return brightness(x[28800:32896]) - brightness(x[960:5056])


# TRLC-LINKS: REQ-SND-885
def louder_at(x, f, reference):
    """The level of the partial near f against the one near `reference`, in dB."""
    s, w = spectrum(x)
    near = [s[int(0.98 * a / w):int(1.02 * a / w) + 2].max() for a in (f, reference)]
    return float(db(near[0] / near[1]))


# TRLC-LINKS: REQ-SND-886
def mono_loss(x):
    """How many dB the sum of both channels lies under their mean power."""
    return rms_db(x) - rms_db(x.mean(0))


# TRLC-LINKS: REQ-SND-888
def line(x, f):
    """The level of the strongest line within 40 cents of f, in dB: a sine of 1 has 0."""
    s, w = spectrum(x)
    return float(db(s[int(f / 1.0234 / w):int(f * 1.0234 / w) + 2].max() / (0.35875 * len(x) / 2)))


# TRLC-LINKS: REQ-SND-888
def lines(x, f, wide=1.06):
    """The frequencies of the lines within a factor of f that are at most 20 dB below the strongest."""
    s, w = spectrum(x)
    first = int(f / wide / w)
    part = s[first:int(f * wide / w) + 1]
    tops = np.flatnonzero((part[1:-1] > part[:-2]) & (part[1:-1] >= part[2:])) + 1
    return [float((first + k) * w) for k in tops if part[k] > part.max() / 10]


# TRLC-LINKS: REQ-SND-888
def tone_of(x, f, wide=1.12):
    """The complex envelope of what lies within a factor of f, turned back by f."""
    n = len(x)
    s, at = np.fft.fft(x), np.fft.fftfreq(n, 1 / FS)
    width = np.log(np.maximum(at, 1e-9) / f) / np.log(wide)
    window = np.where(np.abs(width) < 1, 0.5 + 0.5 * np.cos(np.pi * np.clip(width, -1, 1)), 0)
    return 2 * np.fft.ifft(s * window) * np.exp(-2j * np.pi * f * np.arange(n) / FS)


# TRLC-LINKS: REQ-SND-888
def pitch_curve(x, f, wide=1.12):
    """Cents from f of the tone near f, for each sample."""
    turned = np.diff(np.unwrap(np.angle(tone_of(x, f, wide)))) * FS / (2 * np.pi)
    return 1200 * np.log2(np.maximum(f + turned, 1) / f)


# TRLC-LINKS: REQ-SND-888
def rate(curve):
    """The speed in Hz at which a curve goes up and down most, a steady rise or fall apart; a value for each sample."""
    n = 8 * len(curve)
    s = np.abs(np.fft.rfft(detrend(curve) * np.hanning(len(curve)), n))
    return float(np.argmax(s) * FS / n)


# TRLC-LINKS: REQ-SND-888
def fall_time(level, by=30):
    """Milliseconds from the loudest moment until the level (a value per ms) stays `by` dB under it."""
    top = int(np.argmax(level))
    return int(np.flatnonzero(level[top:] > level[top] * 10 ** (-by / 20))[-1])


# TRLC-LINKS: REQ-SND-888
def changed(x, y):
    """What is left of y when the best copy of x is taken away, against y, in dB."""
    x, y = x.astype(float), y.astype(float)
    return rms_db(y - x * (x @ y) / (x @ x)) - rms_db(y)


# TRLC-LINKS: REQ-SND-888
def ripple(x, f):
    """How far the level of the tone near f goes up and down beside its even rise or fall, in dB."""
    curve = detrend(db(tone_of(x, f)))[9600:-9600]
    return float(np.ptp(np.percentile(curve, (2, 98))))
