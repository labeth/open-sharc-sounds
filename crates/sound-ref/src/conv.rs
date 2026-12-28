// ENGMODEL-OWNER-UNIT: FU-SND-REF
//! Impulse-response convolution: direct FIR (f64 ground truth) and uniformly partitioned
//! overlap-save convolution in f32 (UPOLS, Wefers 2015 "Partitioned convolution algorithms
//! for real-time auralization"), computed exactly as the DSP kernel does:
//!
//! * frame of 2B real samples `f` (previous block, current block) packed as B complex
//!   `z[n] = f[2n] + j f[2n+1]`,
//! * complex radix-2 decimation-in-frequency FFT of size B, output in bit-reversed order,
//! * real-spectrum split `X[k] = (Z[k] + Z*[B-k])/2 - j W^k (Z[k] - Z*[B-k])/2`, `W = e^(-2 pi j / 2B)`,
//!   done in bit-reversed position order: in each octave block `[2^m, 2^(m+1))` of positions
//!   the partner of a position is its mirror. Spectra have `B + 2` slots: slot 0 = X[0],
//!   slot `B` = X[B] (both real), slot `B+1` = 0;
//! * complex multiply-accumulate with the partition spectra of the IR (same order),
//! * merge back to the conjugated half-size spectrum and a decimation-in-time FFT
//!   (bit-reversed input, natural output), which computes the inverse transform,
//! * the second half of the frame is the output block.

use crate::fx::butterflies;
use std::f64::consts::PI;

/// y[t] = sum_k h[k] x[t-k], f64 accumulation, zero initial state.
// TRLC-LINKS: REQ-SND-003
pub fn fir_direct(h: &[f32], x: &[f32]) -> Vec<f32> {
    (0..x.len())
        .map(|t| {
            let mut s = 0f64;
            for (k, &hk) in h.iter().enumerate() {
                if k > t {
                    break;
                }
                s += hk as f64 * x[t - k] as f64;
            }
            s as f32
        })
        .collect()
}

/// Bit reversal of `i` over `bits` bits.
// TRLC-LINKS: REQ-SND-003
pub fn bitrev(i: usize, bits: u32) -> usize {
    if bits == 0 {
        0
    } else {
        i.reverse_bits() >> (usize::BITS - bits)
    }
}

/// Twiddle tables of a size-`n` complex FFT: `w[k] = e^(-2 pi j k / n)`, k < n/2.
// TRLC-LINKS: REQ-SND-003
pub fn twiddles(n: usize) -> (Vec<f32>, Vec<f32>) {
    (0..n / 2)
        .map(|k| {
            let a = -2.0 * PI * k as f64 / n as f64;
            (a.cos() as f32, a.sin() as f32)
        })
        .unzip()
}

/// In-place radix-2 DIF FFT (forward), natural input, bit-reversed output.
/// Butterfly: `a' = a + b`, `b' = (a - b) w`, with `(dr wr - di wi, dr wi + di wr)`.
// TRLC-LINKS: REQ-SND-003
pub fn fft_dif(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    let (wr, wi) = twiddles(n);
    let mut h = n / 2;
    while h >= 1 {
        let step = n / (2 * h);
        for (g, j) in butterflies(n, h) {
            let (a, b) = (g + j, g + j + h);
            let (cr, ci) = (wr[j * step], wi[j * step]);
            let sr = re[a] + re[b];
            let dr = re[a] - re[b];
            let si = im[a] + im[b];
            let di = im[a] - im[b];
            re[a] = sr;
            im[a] = si;
            re[b] = dr * cr - di * ci;
            im[b] = dr * ci + di * cr;
        }
        h /= 2;
    }
}

/// In-place radix-2 DIT FFT (forward kernel), bit-reversed input, natural output.
/// Butterfly: `t = b w`, `a' = a + t`, `b' = a - t`.
// TRLC-LINKS: REQ-SND-003
pub fn fft_dit(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    let (wr, wi) = twiddles(n);
    let mut h = 1;
    while h < n {
        let step = n / (2 * h);
        for (g, j) in butterflies(n, h) {
            let (a, b) = (g + j, g + j + h);
            let (cr, ci) = (wr[j * step], wi[j * step]);
            let tr = re[b] * cr - im[b] * ci;
            let ti = re[b] * ci + im[b] * cr;
            let (ar, ai) = (re[a], im[a]);
            re[a] = ar + tr;
            im[a] = ai + ti;
            re[b] = ar - tr;
            im[b] = ai - ti;
        }
        h *= 2;
    }
}

/// Position pairs of the split in bit-reversed order: (p, q) with Z at q being the partner
/// `B - k` of Z at p (k = bitrev(p)); p = q for k = B/2. Position 0 (k = 0) is excluded.
// TRLC-LINKS: REQ-SND-003
pub fn split_pairs(b: usize) -> Vec<(usize, usize)> {
    let mut v = Vec::new();
    let mut m = 1;
    while m < b {
        for i in 0..m.div_ceil(2) {
            v.push((m + i, 2 * m - 1 - i));
        }
        m *= 2;
    }
    v
}

/// Split twiddles per position p (k = bitrev(p)): `0.5 W^k` as (re, im), W = e^(-2 pi j/2B).
// TRLC-LINKS: REQ-SND-003
pub fn split_twiddles(b: usize) -> (Vec<f32>, Vec<f32>) {
    let bits = b.trailing_zeros();
    (0..b)
        .map(|p| {
            let k = bitrev(p, bits);
            let a = -PI * k as f64 / b as f64;
            ((0.5 * a.cos()) as f32, (0.5 * a.sin()) as f32)
        })
        .unzip()
}

/// Real spectrum of the frame (B+2 slots, bit-reversed order) from Z (bit-reversed).
/// For a pair (p, q): with `A = Z[p]`, `C = conj(Z[q])`, `E = (A + C)/2`, `D = (A - C)`,
/// `X[p] = E - j w_p D` where `w_p = W^k/2`; and symmetrically for q.
// TRLC-LINKS: REQ-SND-003
pub fn split(z: (&[f32], &[f32]), x: (&mut [f32], &mut [f32])) {
    let ((zr, zi), (xr, xi)) = (z, x);
    let b = zr.len();
    let (wr, wi) = split_twiddles(b);
    // k = 0 and k = B
    xr[0] = zr[0] + zi[0];
    xi[0] = 0.0;
    xr[b] = zr[0] - zi[0];
    xi[b] = 0.0;
    xr[b + 1] = 0.0;
    xi[b + 1] = 0.0;
    let s = Twiddled {
        re: zr,
        im: zi,
        wr: &wr,
        wi: &wi,
    };
    for (p, q) in split_pairs(b) {
        s.split_at((xr, xi), (p, q));
        if p != q {
            s.split_at((xr, xi), (q, p));
        }
    }
}

/// A spectrum (`re`, `im`) with the split twiddles (`wr`, `wi`).
struct Twiddled<'a> {
    re: &'a [f32],
    im: &'a [f32],
    wr: &'a [f32],
    wi: &'a [f32],
}

impl Twiddled<'_> {
    /// [`split`] at position `u` with partner `v` (Z is `self`).
    // TRLC-LINKS: REQ-SND-003
    fn split_at(&self, x: (&mut [f32], &mut [f32]), (u, v): (usize, usize)) {
        let (xr, xi) = x;
        let (ar, ai) = (self.re[u], self.im[u]);
        let (cr, ci) = (self.re[v], -self.im[v]);
        let er = 0.5 * (ar + cr);
        let ei = 0.5 * (ai + ci);
        let dr = ar - cr;
        let di = ai - ci;
        // -j w D = -j (wr + j wi)(dr + j di) = (wr di + wi dr) + j (wi di - wr dr)
        let (w0, w1) = (self.wr[u], self.wi[u]);
        xr[u] = er + (w0 * di + w1 * dr);
        xi[u] = ei + (w1 * di - w0 * dr);
    }

    /// [`merge`] at position `u` with partner `v` (X is `self`), scaled by `s2`.
    // TRLC-LINKS: REQ-SND-003
    fn merge_at(&self, z: (&mut [f32], &mut [f32]), (u, v): (usize, usize), s2: f32) {
        let (zr, zi) = z;
        let (ar, ai) = (self.re[u], self.im[u]);
        let (cr, ci) = (self.re[v], -self.im[v]);
        let er = ar + cr;
        let ei = ai + ci;
        let dr = ar - cr;
        let di = ai - ci;
        // j conj(2 w) D = j (2wr - 2j wi)(dr + j di) = 2(wi dr - wr di)... scaled by 1/2
        let (w0, w1) = (self.wr[u], self.wi[u]);
        let tr = w1 * dr - w0 * di;
        let ti = w0 * dr + w1 * di;
        zr[u] = s2 * (er + 2.0 * tr);
        zi[u] = -(s2 * (ei + 2.0 * ti));
    }
}

/// Inverse of [`split`] producing conj(Z) scaled by 1/B, ready for the DIT kernel:
/// `Z[k] = (X[k] + X*[B-k]) + j W^-k (X[k] - X*[B-k])`, then conjugate and scale.
// TRLC-LINKS: REQ-SND-003
pub fn merge(x: (&[f32], &[f32]), z: (&mut [f32], &mut [f32])) {
    let ((xr, xi), (zr, zi)) = (x, z);
    let b = zr.len();
    let (wr, wi) = split_twiddles(b);
    let s = 1.0 / b as f32;
    let s2 = 0.5 * s;
    // Z[0] = (X0 + XB)/2 + j (X0 - XB)/2 (only real parts used)
    zr[0] = s2 * (xr[0] + xr[b]);
    zi[0] = -(s2 * (xr[0] - xr[b]));
    let m = Twiddled {
        re: xr,
        im: xi,
        wr: &wr,
        wi: &wi,
    };
    for (p, q) in split_pairs(b) {
        m.merge_at((zr, zi), (p, q), s2);
        if p != q {
            m.merge_at((zr, zi), (q, p), s2);
        }
    }
}

/// Uniformly partitioned overlap-save convolver, block (= partition) size `b`.
#[derive(Clone)]
pub struct Upols {
    pub b: usize,
    /// Partition spectra of the IR: `[p][B+2]`.
    pub hr: Vec<Vec<f32>>,
    pub hi: Vec<Vec<f32>>,
    /// Frequency-domain delay line, newest first after `push`.
    fdl_r: Vec<Vec<f32>>,
    fdl_i: Vec<Vec<f32>>,
    head: usize,
    prev: Vec<f32>,
}

/// Forward transform of a frame of 2B real samples to the B+2 slot spectrum.
// TRLC-LINKS: REQ-SND-003
pub fn forward(frame: &[f32]) -> (Vec<f32>, Vec<f32>) {
    let b = frame.len() / 2;
    let mut zr: Vec<f32> = (0..b).map(|n| frame[2 * n]).collect();
    let mut zi: Vec<f32> = (0..b).map(|n| frame[2 * n + 1]).collect();
    fft_dif(&mut zr, &mut zi);
    let mut xr = vec![0.0; b + 2];
    let mut xi = vec![0.0; b + 2];
    split((&zr, &zi), (&mut xr, &mut xi));
    (xr, xi)
}

/// Inverse transform of a B+2 slot spectrum to 2B real samples.
// TRLC-LINKS: REQ-SND-003
pub fn inverse(xr: &[f32], xi: &[f32]) -> Vec<f32> {
    let b = xr.len() - 2;
    let mut zr = vec![0.0; b];
    let mut zi = vec![0.0; b];
    merge((xr, xi), (&mut zr, &mut zi));
    fft_dit(&mut zr, &mut zi);
    let mut f = vec![0.0; 2 * b];
    for n in 0..b {
        f[2 * n] = zr[n];
        f[2 * n + 1] = -zi[n];
    }
    f
}

impl Upols {
    // TRLC-LINKS: REQ-SND-003
    pub fn new(h: &[f32], b: usize) -> Upols {
        assert!(b.is_power_of_two() && b >= 4);
        let np = h.len().div_ceil(b).max(1);
        let mut hr = Vec::new();
        let mut hi = Vec::new();
        for p in 0..np {
            let mut frame = vec![0.0; 2 * b];
            let (start, end) = ((p * b).min(h.len()), (p * b + b).min(h.len()));
            frame[..end - start].copy_from_slice(&h[start..end]);
            let (r, i) = forward(&frame);
            hr.push(r);
            hi.push(i);
        }
        Upols {
            b,
            hr,
            hi,
            fdl_r: vec![vec![0.0; b + 2]; np],
            fdl_i: vec![vec![0.0; b + 2]; np],
            head: 0,
            prev: vec![0.0; b],
        }
    }

    // TRLC-LINKS: REQ-SND-003
    pub fn partitions(&self) -> usize {
        self.hr.len()
    }

    /// One block of `b` samples.
    // TRLC-LINKS: REQ-SND-003
    pub fn block(&mut self, x: &[f32]) -> Vec<f32> {
        let b = self.b;
        let np = self.partitions();
        let mut frame = self.prev.clone();
        frame.extend_from_slice(x);
        self.prev.copy_from_slice(x);
        let (xr, xi) = forward(&frame);
        self.head = (self.head + np - 1) % np;
        self.fdl_r[self.head] = xr;
        self.fdl_i[self.head] = xi;
        let mut yr = vec![0.0f32; b + 2];
        let mut yi = vec![0.0f32; b + 2];
        for p in 0..np {
            let s = (self.head + p) % np;
            for k in 0..b + 2 {
                let (ar, ai) = (self.fdl_r[s][k], self.fdl_i[s][k]);
                let (br, bi) = (self.hr[p][k], self.hi[p][k]);
                yr[k] += ar * br - ai * bi;
                yi[k] += ar * bi + ai * br;
            }
        }
        // X[0] and X[B] are real: their imaginary products are zero by construction
        let f = inverse(&yr, &yi);
        f[b..].to_vec()
    }

    // TRLC-LINKS: REQ-SND-003
    pub fn process(&mut self, x: &[f32]) -> Vec<f32> {
        x.chunks(self.b).flat_map(|c| self.block(c)).collect()
    }
}

/// Cost model of non-uniformly partitioned convolution (Garcia 2002; Wefers 2015 ch. 5): a
/// partition scheme `[(size, count)]` (sizes non-decreasing powers of two, first = block
/// size) and per-size measured costs `(fft_pair_cycles(size), cmac_cycles_per_bin)`.
/// Returns cycles per sample when every segment's transforms are spread evenly over its
/// period (size / block blocks).
// TRLC-LINKS: REQ-SND-003, REQ-SND-114
pub fn nupols_cycles(
    scheme: &[(usize, usize)],
    transform_cycles: &dyn Fn(usize) -> f64,
    cmac_per_bin: f64,
) -> f64 {
    scheme
        .iter()
        .map(|&(p, n)| (transform_cycles(p) + n as f64 * (p + 2) as f64 * cmac_per_bin) / p as f64)
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng::Rng;

    fn dft(re: &[f32], im: &[f32]) -> (Vec<f64>, Vec<f64>) {
        let n = re.len();
        (0..n)
            .map(|k| {
                let mut s = (0f64, 0f64);
                for t in 0..n {
                    let a = -2.0 * PI * (k * t) as f64 / n as f64;
                    s.0 += re[t] as f64 * a.cos() - im[t] as f64 * a.sin();
                    s.1 += re[t] as f64 * a.sin() + im[t] as f64 * a.cos();
                }
                s
            })
            .unzip()
    }

    // TRLC-LINKS: REQ-SND-003
    #[test]
    fn fft_against_dft() {
        let mut r = Rng::new(1);
        for n in [4usize, 8, 32, 128] {
            let re: Vec<f32> = (0..n).map(|_| r.uniform(1.0)).collect();
            let im: Vec<f32> = (0..n).map(|_| r.uniform(1.0)).collect();
            let (wr, wi) = dft(&re, &im);
            let (mut a, mut b) = (re.clone(), im.clone());
            fft_dif(&mut a, &mut b);
            let bits = n.trailing_zeros();
            for p in 0..n {
                let k = bitrev(p, bits);
                assert!((a[p] as f64 - wr[k]).abs() < 1e-4 && (b[p] as f64 - wi[k]).abs() < 1e-4);
            }
            // DIT with bit-reversed input
            let mut a: Vec<f32> = (0..n).map(|p| re[bitrev(p, bits)]).collect();
            let mut b: Vec<f32> = (0..n).map(|p| im[bitrev(p, bits)]).collect();
            fft_dit(&mut a, &mut b);
            for k in 0..n {
                assert!((a[k] as f64 - wr[k]).abs() < 1e-4 && (b[k] as f64 - wi[k]).abs() < 1e-4);
            }
        }
    }

    // TRLC-LINKS: REQ-SND-003
    #[test]
    fn real_transform_round_trip() {
        let mut r = Rng::new(2);
        for b in [4usize, 16, 64] {
            let f: Vec<f32> = (0..2 * b).map(|_| r.uniform(1.0)).collect();
            let (xr, xi) = forward(&f);
            // against a 2B-point DFT of the real frame, bins 0..B in bit-reversed slots
            let (dr, di) = dft(&f, &vec![0.0; 2 * b]);
            let bits = b.trailing_zeros();
            assert!((xr[0] as f64 - dr[0]).abs() < 1e-4);
            assert!((xr[b] as f64 - dr[b]).abs() < 1e-4);
            for p in 1..b {
                let k = bitrev(p, bits);
                assert!(
                    (xr[p] as f64 - dr[k]).abs() < 1e-4,
                    "b={} p={} k={}",
                    b,
                    p,
                    k
                );
                assert!((xi[p] as f64 - di[k]).abs() < 1e-4);
            }
            let g = inverse(&xr, &xi);
            for (u, v) in f.iter().zip(&g) {
                assert!((u - v).abs() < 1e-5, "b={} {} {}", b, u, v);
            }
        }
    }

    // TRLC-LINKS: REQ-SND-003
    #[test]
    fn upols_matches_direct() {
        let mut r = Rng::new(3);
        for (n, b) in [(100usize, 16usize), (1024, 32), (777, 64)] {
            let h: Vec<f32> = (0..n)
                .map(|k| r.uniform(1.0) * (-(k as f32) / n as f32 * 4.0).exp())
                .collect();
            let x: Vec<f32> = (0..b * 40).map(|_| r.uniform(0.5)).collect();
            let want = fir_direct(&h, &x);
            let got = Upols::new(&h, b).process(&x);
            let e = got
                .iter()
                .zip(&want)
                .map(|(a, c)| (a - c).abs())
                .fold(0f32, f32::max);
            assert!(e < 2e-5, "n={} b={} err {}", n, b, e);
        }
    }
}
