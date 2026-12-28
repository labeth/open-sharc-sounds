// ENGMODEL-OWNER-UNIT: FU-SND-CONV
//! Signal processing for IR conversion: band-limited resampling, FFT, minimum phase, trimming.
//!
//! - Resampling evaluates a Kaiser-windowed sinc kernel at every output position (J. O. Smith,
//!   "Digital Audio Resampling", CCRMA; Kaiser window: Oppenheim & Schafer, *Discrete-Time
//!   Signal Processing*, §7.5). Exact for any rate ratio, no polyphase table rounding. IRs are
//!   short, so the direct cost (≈ 260 taps per output sample) does not matter.
//! - Minimum phase uses the folded real cepstrum (Oppenheim & Schafer §13.8, "homomorphic
//!   deconvolution"), computed on an FFT eight times longer than the IR to keep cepstral
//!   aliasing small.

use std::f64::consts::PI;

/// Zero crossings of the sinc on each side of the kernel centre.
pub const ZERO_CROSSINGS: f64 = 64.0;
/// Kaiser β: ≈ 120 dB stopband attenuation for this kernel length.
pub const KAISER_BETA: f64 = 12.0;
/// Passband edge as a fraction of the lower Nyquist frequency.
pub const ROLLOFF: f64 = 0.95;

/// Modified Bessel function of the first kind, order 0 (power series).
// TRLC-LINKS: REQ-SND-324
fn bessel_i0(x: f64) -> f64 {
    let mut sum = 1.0;
    let mut term = 1.0;
    let q = x * x / 4.0;
    for k in 1..200 {
        term *= q / (k as f64 * k as f64);
        sum += term;
        if term < sum * 1e-17 {
            break;
        }
    }
    sum
}

/// The Kaiser-windowed sinc kernel of one resampling ratio.
struct Kernel {
    /// Cutoff in cycles per input sample.
    fc: f64,
    /// Kernel half-width, input samples.
    half: f64,
    /// `I0(β)`, the window's normalisation.
    i0b: f64,
}

impl Kernel {
    /// Sinc and window value at distance `d` (input samples); `None` outside the kernel.
    // TRLC-LINKS: REQ-SND-324
    fn tap(&self, d: f64) -> Option<(f64, f64)> {
        let u = d / self.half;
        if u.abs() > 1.0 {
            return None;
        }
        let w = bessel_i0(KAISER_BETA * (1.0 - u * u).sqrt()) / self.i0b;
        let a = 2.0 * self.fc * d;
        let s = if a.abs() < 1e-12 {
            1.0
        } else {
            (PI * a).sin() / (PI * a)
        };
        Some((s, w))
    }

    /// The band-limited value of `x` at input position `t`.
    // TRLC-LINKS: REQ-SND-324
    fn at(&self, x: &[f64], t: f64) -> f64 {
        let lo = ((t - self.half).ceil().max(0.0)) as usize;
        let hi = ((t + self.half).floor() as isize).min(x.len() as isize - 1);
        let mut acc = 0.0;
        if hi < 0 {
            return acc;
        }
        for (n, &xn) in x.iter().enumerate().take(hi as usize + 1).skip(lo) {
            if let Some((s, w)) = self.tap(t - n as f64) {
                acc += xn * 2.0 * self.fc * s * w;
            }
        }
        acc
    }
}

/// Resample `x` from `fin` to `fout` Hz. Output length is `ceil(len · fout / fin)`.
// TRLC-LINKS: REQ-SND-324
pub fn resample(x: &[f64], fin: f64, fout: f64) -> Vec<f64> {
    if (fin - fout).abs() < 1e-9 {
        return x.to_vec();
    }
    let ratio = fout / fin;
    let fc = 0.5 * ratio.min(1.0) * ROLLOFF;
    let k = Kernel {
        fc,
        half: ZERO_CROSSINGS / (2.0 * fc),
        i0b: bessel_i0(KAISER_BETA),
    };
    let out_len = ((x.len() as f64) * ratio).ceil() as usize;
    // m / ratio: the output sample's position in input samples
    (0..out_len).map(|m| k.at(x, m as f64 / ratio)).collect()
}

/// Real and imaginary parts of the FFT being computed in place.
struct Bins<'a> {
    re: &'a mut [f64],
    im: &'a mut [f64],
}

impl Bins<'_> {
    /// Bit-reversal permutation.
    // TRLC-LINKS: REQ-SND-324
    fn bit_reverse(&mut self) {
        let n = self.re.len();
        let mut j = 0;
        for i in 1..n {
            let mut bit = n >> 1;
            while j & bit != 0 {
                j ^= bit;
                bit >>= 1;
            }
            j |= bit;
            if i < j {
                self.re.swap(i, j);
                self.im.swap(i, j);
            }
        }
    }

    /// One radix-2 stage of butterflies `len` apart, twiddle angle step `ang`.
    // TRLC-LINKS: REQ-SND-324
    fn stage(&mut self, len: usize, ang: f64) {
        let (re, im) = (&mut *self.re, &mut *self.im);
        for start in (0..re.len()).step_by(len) {
            for k in 0..len / 2 {
                let (wr, wi) = ((ang * k as f64).cos(), (ang * k as f64).sin());
                let (a, b) = (start + k, start + k + len / 2);
                let xr = re[b] * wr - im[b] * wi;
                let xi = re[b] * wi + im[b] * wr;
                re[b] = re[a] - xr;
                im[b] = im[a] - xi;
                re[a] += xr;
                im[a] += xi;
            }
        }
    }
}

/// In-place iterative radix-2 FFT; `inverse` includes the 1/N scale. `re.len()` must be a
/// power of two.
// TRLC-LINKS: REQ-SND-324
pub fn fft(re: &mut [f64], im: &mut [f64], inverse: bool) {
    let n = re.len();
    assert!(n.is_power_of_two() && im.len() == n);
    let mut z = Bins { re, im };
    z.bit_reverse();
    let sign = if inverse { 1.0 } else { -1.0 };
    let mut len = 2;
    while len <= n {
        z.stage(len, sign * 2.0 * PI / len as f64);
        len <<= 1;
    }
    if inverse {
        let s = 1.0 / n as f64;
        z.re.iter_mut().for_each(|v| *v *= s);
        z.im.iter_mut().for_each(|v| *v *= s);
    }
}

/// Magnitudes of the `n`-point DFT of `x` (zero padded), bins 0..=n/2.
// TRLC-LINKS: REQ-SND-324
pub fn magnitude(x: &[f64], n: usize) -> Vec<f64> {
    let mut re = vec![0.0; n];
    let mut im = vec![0.0; n];
    re[..x.len().min(n)].copy_from_slice(&x[..x.len().min(n)]);
    fft(&mut re, &mut im, false);
    (0..=n / 2).map(|k| re[k].hypot(im[k])).collect()
}

/// Minimum-phase version of `x` with the same magnitude response, same length.
/// Magnitudes are floored at -200 dB below the peak so the logarithm stays finite.
// TRLC-LINKS: REQ-SND-324
pub fn minimum_phase(x: &[f64]) -> Vec<f64> {
    if x.is_empty() {
        return vec![];
    }
    let n = (x.len() * 8).next_power_of_two().max(64);
    let mut re = vec![0.0; n];
    let mut im = vec![0.0; n];
    re[..x.len()].copy_from_slice(x);
    fft(&mut re, &mut im, false);
    let mags: Vec<f64> = (0..n).map(|k| re[k].hypot(im[k])).collect();
    let peak = mags.iter().cloned().fold(0.0, f64::max);
    if peak == 0.0 {
        return vec![0.0; x.len()];
    }
    let floor = peak * 1e-10;
    for k in 0..n {
        re[k] = mags[k].max(floor).ln();
        im[k] = 0.0;
    }
    // Real cepstrum, then fold: keep c[0] and c[n/2], double the causal part, zero the rest.
    fft(&mut re, &mut im, true);
    re[1..n / 2].iter_mut().for_each(|v| *v *= 2.0);
    re[n / 2 + 1..].iter_mut().for_each(|v| *v = 0.0);
    im.iter_mut().for_each(|v| *v = 0.0);
    fft(&mut re, &mut im, false);
    for k in 0..n {
        let m = re[k].exp();
        let (s, c) = im[k].sin_cos();
        re[k] = m * c;
        im[k] = m * s;
    }
    fft(&mut re, &mut im, true);
    re.truncate(x.len());
    re
}

// TRLC-LINKS: REQ-SND-324
pub fn energy(x: &[f64]) -> f64 {
    x.iter().map(|v| v * v).sum()
}

/// Smallest length `n` such that the energy after `n` (summed over channels) is at most
/// `tail_fraction` of the total.
// TRLC-LINKS: REQ-SND-324
pub fn energy_length(ch: &[Vec<f64>], tail_fraction: f64) -> usize {
    let len = ch.iter().map(|c| c.len()).max().unwrap_or(0);
    let total: f64 = ch.iter().map(|c| energy(c)).sum();
    if total == 0.0 {
        return 1;
    }
    let mut tail = 0.0;
    for n in (0..len).rev() {
        let e: f64 = ch.iter().map(|c| c.get(n).map_or(0.0, |v| v * v)).sum();
        if tail + e > tail_fraction * total {
            return n + 1;
        }
        tail += e;
    }
    1
}

/// First index where any channel reaches `threshold` × peak (for pre-delay trimming).
// TRLC-LINKS: REQ-SND-324
pub fn first_onset(ch: &[Vec<f64>], threshold: f64) -> usize {
    let peak = ch.iter().flatten().fold(0.0f64, |a, &v| a.max(v.abs()));
    let len = ch.iter().map(|c| c.len()).max().unwrap_or(0);
    (0..len)
        .find(|&n| {
            ch.iter()
                .any(|c| c.get(n).is_some_and(|v| v.abs() >= threshold * peak))
        })
        .unwrap_or(0)
}

/// Raised-cosine fade over the last `n` samples.
// TRLC-LINKS: REQ-SND-324
pub fn fade_out(x: &mut [f64], n: usize) {
    let n = n.min(x.len());
    let start = x.len() - n;
    for i in 0..n {
        let g = 0.5 * (1.0 + (PI * (i as f64 + 1.0) / (n as f64 + 1.0)).cos());
        x[start + i] *= g;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sine(f: f64, fs: f64, n: usize) -> Vec<f64> {
        (0..n)
            .map(|i| (2.0 * PI * f * i as f64 / fs).sin())
            .collect()
    }

    fn rms(x: &[f64]) -> f64 {
        (energy(x) / x.len() as f64).sqrt()
    }

    // TRLC-LINKS: REQ-SND-324
    #[test]
    fn fft_matches_dft() {
        let x: Vec<f64> = (0..16).map(|i| ((i * 7 % 5) as f64) - 2.0).collect();
        let mut re = x.clone();
        let mut im = vec![0.0; 16];
        fft(&mut re, &mut im, false);
        for k in 0..16 {
            let (mut r, mut i) = (0.0, 0.0);
            for (n, &v) in x.iter().enumerate() {
                let a = -2.0 * PI * (k * n) as f64 / 16.0;
                r += v * a.cos();
                i += v * a.sin();
            }
            assert!((re[k] - r).abs() < 1e-9 && (im[k] - i).abs() < 1e-9);
        }
        fft(&mut re, &mut im, true);
        for (a, b) in re.iter().zip(&x) {
            assert!((a - b).abs() < 1e-12);
        }
    }

    // TRLC-LINKS: REQ-SND-324
    #[test]
    fn resample_preserves_passband_sines() {
        for (fin, fout) in [
            (44_100.0, 48_000.0),
            (96_000.0, 48_000.0),
            (88_200.0, 48_000.0),
            (32_000.0, 48_000.0),
        ] {
            let n = 8192;
            let x = sine(1000.0, fin, n);
            let y = resample(&x, fin, fout);
            assert_eq!(y.len(), ((n as f64) * fout / fin).ceil() as usize);
            let want = sine(1000.0, fout, y.len());
            // Compare away from the edges, where the kernel sees zero padding.
            let m = y.len();
            let err: Vec<f64> = (500..m - 500).map(|i| y[i] - want[i]).collect();
            let db = 20.0 * (rms(&err) / rms(&want[500..m - 500])).log10();
            assert!(db < -100.0, "{fin}->{fout}: {db:.1} dB");
        }
    }

    // TRLC-LINKS: REQ-SND-324
    #[test]
    fn resample_rejects_aliases() {
        // 30 kHz at 96 kHz lies above the 24 kHz output Nyquist: it must vanish.
        let x = sine(30_000.0, 96_000.0, 16384);
        let y = resample(&x, 96_000.0, 48_000.0);
        let mid = &y[1000..y.len() - 1000];
        let db = 20.0 * (rms(mid) / rms(&x)).log10();
        assert!(db < -100.0, "alias at {db:.1} dB");
    }

    // TRLC-LINKS: REQ-SND-324
    #[test]
    fn minimum_phase_keeps_magnitude_and_front_loads_energy() {
        // A delayed, two-sided pulse train: clearly not minimum phase.
        let mut x = vec![0.0; 256];
        for (i, v) in x.iter_mut().enumerate() {
            let t = i as f64 - 40.0;
            *v = (-(t * t) / 50.0).exp() * (0.7 * t).cos();
        }
        let y = minimum_phase(&x);
        let mx = magnitude(&x, 4096);
        let my = magnitude(&y, 4096);
        let peak = mx.iter().cloned().fold(0.0, f64::max);
        for (a, b) in mx.iter().zip(&my) {
            if *a > peak * 1e-3 {
                assert!((20.0 * (b / a).log10()).abs() < 0.05, "{a} {b}");
            }
        }
        // Partial energy of a minimum-phase signal dominates any other with that magnitude.
        let (mut ex, mut ey) = (0.0, 0.0);
        for i in 0..x.len() {
            ex += x[i] * x[i];
            ey += y[i] * y[i];
            assert!(ey >= ex - 1e-6 * energy(&x));
        }
        // Already minimum phase: unchanged.
        let z: Vec<f64> = (0..256).map(|i| 0.8f64.powi(i)).collect();
        let zm = minimum_phase(&z);
        for (a, b) in z.iter().zip(&zm) {
            assert!((a - b).abs() < 1e-6);
        }
    }

    // TRLC-LINKS: REQ-SND-324
    #[test]
    fn trimming_helpers() {
        let ch = vec![(0..1000).map(|i| 0.99f64.powi(i)).collect::<Vec<_>>()];
        let n = energy_length(&ch, 1e-6);
        // Tail energy of r^(2n) geometric series: r^(2n) = 1e-6 -> n = ln(1e-6)/(2 ln 0.99).
        let expect = (1e-6f64.ln() / (2.0 * 0.99f64.ln())).ceil() as usize;
        assert!((n as isize - expect as isize).abs() <= 1, "{n} vs {expect}");
        let mut d = vec![0.0; 10];
        d.extend_from_slice(&[0.5, 1.0]);
        assert_eq!(first_onset(&[d], 0.1), 10);
        let mut f = vec![1.0; 10];
        fade_out(&mut f, 4);
        assert!(f[5] == 1.0 && f[6] < 1.0 && f[9] > 0.0 && f[9] < f[8]);
    }
}
