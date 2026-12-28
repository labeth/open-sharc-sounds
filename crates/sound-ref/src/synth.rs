// ENGMODEL-OWNER-UNIT: FU-SND-REF
//! Polyphonic voice banks (the DSP kernels process two voices per instruction in SIMD):
//!
//! * VA voice: PolyBLEP saw + pulse (V. Välimäki, A. Huovilainen, IEEE Signal Processing
//!   Magazine 24(2), 2007), written branch-free as `blep(t) = b^2 - a^2` with
//!   `a = max(1 - t/dt, 0)`, `b = max(1 + (t - 1)/dt, 0)` (the same polynomial as the
//!   two-branch form), a trapezoidal SVF low-pass (A. Simper, Cytomic 2013) whose cutoff
//!   follows a filter envelope at control rate (once per block, `g = tan(pi f)` by the
//!   [3/2] Padé approximant `x (15 - x^2) / (15 - 6 x^2)`, our choice), and two ADSR envelopes
//!   (amplitude, filter) with gate handling.
//! * Bank: voices summed into stereo with per-voice gains; voices are mixed in two partial
//!   sums (even and odd voices, the two SIMD lanes) added at the end.

use crate::fx::{exp2_dsp, AdsrMs};
use std::f32::consts::PI;

/// ADSR as used inside voices: stage 0 attack (towards 1.2, stops at 1), 1 decay/sustain,
/// 2 release; gate off forces release, gate on in release restarts the attack.
#[derive(Clone, Copy, Debug, Default)]
pub struct VEnv {
    pub v: f32,
    pub stage: f32,
    pub ka: f32,
    pub kd: f32,
    pub kr: f32,
    pub sus: f32,
}

impl VEnv {
    // TRLC-LINKS: REQ-SND-001
    pub fn new(env: AdsrMs, fs: f32) -> VEnv {
        let k = |ms: f32| 1.0 - (-1.0 / (ms * 0.001 * fs)).exp();
        VEnv {
            v: 0.0,
            stage: 2.0,
            ka: k(env.a_ms),
            kd: k(env.d_ms),
            kr: k(env.r_ms),
            sus: env.s,
        }
    }
    // ENGMODEL-LINKS: SM-SND-REF-ENVELOPE, STATE-SND-REF-ENV-ATTACK, STATE-SND-REF-ENV-DECAY, STATE-SND-REF-ENV-RELEASE
    // ENGMODEL-LINKS: TR-SND-REF-ENV-ATTACK, TR-SND-REF-ENV-PEAK, TR-SND-REF-ENV-RELEASE-ATTACK, TR-SND-REF-ENV-RELEASE-DECAY
    // ENGMODEL-LINKS: EVT-SND-REF-GATE-ON, EVT-SND-REF-ENV-PEAK, EVT-SND-REF-GATE-OFF
    // TRLC-LINKS: REQ-SND-120, REQ-SND-121, REQ-SND-122
    pub fn step(&mut self, gate: f32) -> f32 {
        if gate < 0.5 {
            self.stage = 2.0;
        } else if self.stage > 1.5 {
            self.stage = 0.0;
        }
        let (t, k) = if self.stage < 0.5 {
            (1.2, self.ka)
        } else if self.stage < 1.5 {
            (self.sus, self.kd)
        } else {
            (0.0, self.kr)
        };
        self.v += k * (t - self.v);
        if self.stage < 0.5 && self.v >= 1.0 {
            self.v = 1.0;
            self.stage = 1.0;
        }
        self.v
    }
}

/// Branch-free PolyBLEP residual.
// TRLC-LINKS: REQ-SND-001
pub fn blep2(t: f32, idt: f32) -> f32 {
    let a = (1.0 - t * idt).max(0.0);
    let b = (1.0 + (t - 1.0) * idt).max(0.0);
    b * b - a * a
}

/// Padé tan for the SVF: x (15 - x^2) / (15 - 6 x^2), x = pi f, f <= 0.45.
// TRLC-LINKS: REQ-SND-101
pub fn tan_pade(f: f32) -> f32 {
    let x = PI * f;
    let x2 = x * x;
    crate::recip::div(x * (15.0 - x2), 15.0 - 6.0 * x2)
}

#[derive(Clone, Debug)]
pub struct VaVoice {
    pub t: f32,
    pub dt: f32,
    pub idt: f32,
    pub pw: f32,
    pub saw: f32,
    pub pul: f32,
    /// SVF damping 1/Q.
    pub k: f32,
    /// Cutoff as a fraction of the sample rate.
    pub cut: f32,
    /// Filter envelope amount in octaves.
    pub envamt: f32,
    pub vel: f32,
    pub gate: f32,
    pub gl: f32,
    pub gr: f32,
    pub amp: VEnv,
    pub fenv: VEnv,
    pub ic1: f32,
    pub ic2: f32,
    pub a1: f32,
    pub a2: f32,
    pub a3: f32,
}

impl VaVoice {
    // TRLC-LINKS: REQ-SND-001
    pub fn new(freq: f32, fs: f32) -> VaVoice {
        VaVoice {
            t: 0.0,
            dt: freq / fs,
            idt: fs / freq,
            pw: 0.5,
            saw: 0.6,
            pul: 0.4,
            k: 0.7,
            cut: 800.0 / fs,
            envamt: 2.5,
            vel: 0.8,
            gate: 1.0,
            gl: 0.7,
            gr: 0.7,
            amp: VEnv::new(AdsrMs::new([4.0, 200.0, 0.6, 300.0]), fs),
            fenv: VEnv::new(AdsrMs::new([2.0, 150.0, 0.2, 300.0]), fs),
            ic1: 0.0,
            ic2: 0.0,
            a1: 0.0,
            a2: 0.0,
            a3: 0.0,
        }
    }

    /// Control-rate update at block start.
    // TRLC-LINKS: REQ-SND-001
    pub fn control(&mut self) {
        let f = (self.cut * exp2_dsp(self.envamt * self.fenv.v)).min(0.45);
        let g = tan_pade(f);
        self.a1 = crate::recip::div(1.0, 1.0 + g * (g + self.k));
        self.a2 = g * self.a1;
        self.a3 = g * self.a2;
    }

    // TRLC-LINKS: REQ-SND-001
    pub fn step(&mut self) -> f32 {
        let t = self.t;
        let bl = blep2(t, self.idt);
        let saw = (t + t - 1.0) - bl;
        let mut t2 = t + (1.0 - self.pw);
        if t2 >= 1.0 {
            t2 -= 1.0;
        }
        let sq = if t < self.pw { 1.0 } else { -1.0 };
        let pulse = (sq + bl) - blep2(t2, self.idt);
        let o = self.saw * saw + self.pul * pulse;
        self.t += self.dt;
        if self.t >= 1.0 {
            self.t -= 1.0;
        }
        let v3 = o - self.ic2;
        let v1 = self.a1 * self.ic1 + self.a2 * v3;
        let v2 = self.ic2 + self.a2 * self.ic1 + self.a3 * v3;
        self.ic1 = 2.0 * v1 - self.ic1;
        self.ic2 = 2.0 * v2 - self.ic2;
        let av = self.amp.step(self.gate);
        self.fenv.step(self.gate);
        v2 * av * self.vel
    }
}

/// A bank of voices rendered into stereo.
#[derive(Clone, Debug)]
pub struct VaBank {
    pub v: Vec<VaVoice>,
}

impl VaBank {
    /// One block of `n` samples: (left, right).
    // TRLC-LINKS: REQ-SND-001
    pub fn block(&mut self, n: usize) -> (Vec<f32>, Vec<f32>) {
        let mut l = [vec![0f32; n], vec![0f32; n]];
        let mut r = [vec![0f32; n], vec![0f32; n]];
        for (i, v) in self.v.iter_mut().enumerate() {
            v.control();
            for s in 0..n {
                let y = v.step();
                l[i % 2][s] += v.gl * y;
                r[i % 2][s] += v.gr * y;
            }
        }
        (
            (0..n).map(|s| l[0][s] + l[1][s]).collect(),
            (0..n).map(|s| r[0][s] + r[1][s]).collect(),
        )
    }

    /// A test bank: `n` voices on a chord, alternating gates and pans.
    // TRLC-LINKS: REQ-SND-032
    pub fn demo(n: usize, fs: f32) -> VaBank {
        let base = [110.0f32, 138.6, 164.8, 220.0, 277.2, 329.6, 440.0, 554.4];
        VaBank {
            v: (0..n)
                .map(|i| {
                    let mut v = VaVoice::new(base[i % 8] * (1 + i / 8) as f32, fs);
                    v.pw = 0.3 + 0.05 * (i % 5) as f32;
                    v.gl = 0.3 + 0.05 * i as f32 / n as f32;
                    v.gr = 0.8 - v.gl;
                    v
                })
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // TRLC-LINKS: REQ-SND-001
    #[test]
    fn blep_forms_agree() {
        for i in 0..1000 {
            let t = i as f32 / 1000.0;
            let dt = 0.01;
            assert!((blep2(t, 1.0 / dt) - crate::fx::polyblep(t, dt, 1.0 / dt)).abs() < 1e-5);
        }
        for i in 1..45 {
            let f = i as f32 * 0.01;
            assert!((tan_pade(f) / (PI * f).tan() - 1.0).abs() < 0.05);
        }
    }

    // TRLC-LINKS: REQ-SND-120, REQ-SND-122
    // TRLC-LINKS: REQ-SND-001
    #[test]
    fn bank_runs_and_releases() {
        let mut b = VaBank::demo(16, 48000.0);
        let mut energy = Vec::new();
        for blk in 0..900 {
            if blk == 150 {
                b.v.iter_mut().for_each(|v| v.gate = 0.0);
            }
            let (l, r) = b.block(32);
            assert!(l.iter().chain(&r).all(|x| x.is_finite() && x.abs() < 16.0));
            energy.push(l.iter().map(|x| x * x).sum::<f32>());
        }
        assert!(energy[899] < energy[100] * 0.05);
    }
}

// ------------------------------------------------------------------------------------ FM

/// sin(2 pi x) for any x: round to the nearest integer (the DSP's FIX in round-to-nearest
/// mode), fold |x| <= 0.25 (sin(2 pi x) = sin(2 pi (0.5 - x))), odd polynomial fitted by us
/// (`tools/sin_fit.py`, max error 3.3e-9 before rounding to f32).
// c1 is the fitted value, not 2 pi exactly
#[allow(clippy::approx_constant)]
pub const SIN_C: [f32; 5] = [6.283_185, -41.341_656, 81.601_006, -76.549_8, 39.536_793];

// TRLC-LINKS: REQ-SND-101
pub fn sin2pi(x: f32) -> f32 {
    let r = x.round_ties_even();
    let mut u = x - r;
    if u > 0.25 {
        u = 0.5 - u;
    }
    if u < -0.25 {
        u = -0.5 - u;
    }
    let u2 = u * u;
    let c = &SIN_C;
    let p = (((c[4] * u2 + c[3]) * u2 + c[2]) * u2 + c[1]) * u2 + c[0];
    p * u
}

/// The eight 4-operator algorithms (ours): `m[i][j]` = 1 when operator j modulates operator
/// i (operators 0..3 = "1".."4", evaluated 3, 2, 1, 0), `c[i]` = 1 for carriers. Operator 3
/// has self-feedback in every algorithm.
// TRLC-LINKS: REQ-SND-001
pub fn fm_algorithm(a: usize) -> ([[f32; 4]; 4], [f32; 4]) {
    let (mods, carriers) = FM_ALGORITHMS[a % 8];
    let mut m = [[0f32; 4]; 4];
    for &(i, j) in mods {
        m[i][j] = 1.0;
    }
    (m, carriers)
}

/// An [`fm_algorithm`]: (modulated operator, modulator) pairs and carrier weights.
type FmAlgorithm = (&'static [(usize, usize)], [f32; 4]);

/// [`fm_algorithm`]'s table.
const FM_ALGORITHMS: [FmAlgorithm; 8] = [
    (&[(2, 3), (1, 2), (0, 1)], [1.0, 0.0, 0.0, 0.0]),
    (&[(1, 3), (1, 2), (0, 1)], [1.0, 0.0, 0.0, 0.0]),
    (&[(0, 3), (1, 2), (0, 1)], [1.0, 0.0, 0.0, 0.0]),
    (&[(2, 3), (0, 2), (0, 1)], [1.0, 0.0, 0.0, 0.0]),
    (&[(2, 3), (0, 1)], [1.0, 0.0, 1.0, 0.0]),
    (&[(0, 3), (1, 3), (2, 3)], [1.0, 1.0, 1.0, 0.0]),
    (&[(2, 3)], [1.0, 1.0, 1.0, 0.0]),
    (&[], [1.0; 4]),
];

/// The control clock of the block-rate voices: sample rate and block size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Clock {
    pub fs: f32,
    pub n: usize,
}

/// Control-rate envelope (one pole per stage): at each block start the value moves to its
/// end-of-block value `t + (v - t) kn` (kn = (1 - k)^n for the configured block size n) and
/// the samples ramp linearly from the old to the new value. Stages as in [`VEnv`]; the
/// attack ends (value clamped to 1, decay starts) when a block ends at or above 1.
#[derive(Clone, Copy, Debug, Default)]
pub struct BEnv {
    pub v: f32,
    pub stage: f32,
    pub kan: f32,
    pub kdn: f32,
    pub krn: f32,
    pub sus: f32,
}

impl BEnv {
    // TRLC-LINKS: REQ-SND-001
    pub fn new(env: AdsrMs, clock: Clock) -> BEnv {
        let (fs, n) = (clock.fs, clock.n);
        let kn = |ms: f32| (-(n as f32) / (ms * 0.001 * fs)).exp();
        BEnv {
            v: 0.0,
            stage: 2.0,
            kan: kn(env.a_ms),
            kdn: kn(env.d_ms),
            krn: kn(env.r_ms),
            sus: env.s,
        }
    }
    /// Advances one block; returns (start value, per-sample increment).
    // ENGMODEL-LINKS: SM-SND-REF-ENVELOPE, STATE-SND-REF-ENV-ATTACK, STATE-SND-REF-ENV-DECAY, STATE-SND-REF-ENV-RELEASE
    // ENGMODEL-LINKS: TR-SND-REF-ENV-ATTACK, TR-SND-REF-ENV-PEAK, TR-SND-REF-ENV-RELEASE-ATTACK, TR-SND-REF-ENV-RELEASE-DECAY
    // ENGMODEL-LINKS: EVT-SND-REF-GATE-ON, EVT-SND-REF-ENV-PEAK, EVT-SND-REF-GATE-OFF
    // TRLC-LINKS: REQ-SND-120, REQ-SND-121, REQ-SND-122
    pub fn block(&mut self, gate: f32, inv_n: f32) -> (f32, f32) {
        if gate < 0.5 {
            self.stage = 2.0;
        } else if self.stage > 1.5 {
            self.stage = 0.0;
        }
        let (t, k) = if self.stage < 0.5 {
            (1.2, self.kan)
        } else if self.stage < 1.5 {
            (self.sus, self.kdn)
        } else {
            (0.0, self.krn)
        };
        let v0 = self.v;
        let mut v1 = t + (v0 - t) * k;
        if self.stage < 0.5 && v1 >= 1.0 {
            v1 = 1.0;
            self.stage = 1.0;
        }
        self.v = v1;
        (v0, (v1 - v0) * inv_n)
    }
}

#[derive(Clone, Debug)]
pub struct FmVoice {
    /// Per operator: phase, increment (cycles per sample), output level, velocity
    /// sensitivity, envelope.
    pub ph: [f32; 4],
    pub inc: [f32; 4],
    pub level: [f32; 4],
    pub vsens: [f32; 4],
    pub env: [BEnv; 4],
    pub alg: usize,
    /// Operator 4 feedback (cycles per unit output).
    pub fb: f32,
    pub y4: f32,
    pub vel: f32,
    pub gate: f32,
    pub gl: f32,
    pub gr: f32,
}

/// A 4-operator FM voice's pitch and algorithm: fundamental (Hz), operator frequency
/// ratios, [`fm_algorithm`] number.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FmSpec {
    pub f0: f32,
    pub ratios: [f32; 4],
    pub alg: usize,
}

impl FmVoice {
    // TRLC-LINKS: REQ-SND-001
    pub fn new(spec: FmSpec, clock: Clock) -> FmVoice {
        let (f0, fs) = (spec.f0, clock.fs);
        let env = |e: [f32; 4]| BEnv::new(AdsrMs::new(e), clock);
        FmVoice {
            ph: [0.0; 4],
            inc: spec.ratios.map(|r| r * f0 / fs),
            level: [0.8, 0.5, 0.4, 0.3],
            vsens: [0.5, 0.3, 0.3, 0.2],
            env: [
                env([3.0, 300.0, 0.6, 200.0]),
                env([2.0, 200.0, 0.4, 200.0]),
                env([5.0, 400.0, 0.3, 300.0]),
                env([1.0, 150.0, 0.2, 150.0]),
            ],
            alg: spec.alg,
            fb: 0.15,
            y4: 0.0,
            vel: 0.9,
            gate: 1.0,
            gl: 0.6,
            gr: 0.5,
        }
    }

    /// One block: mono output (before panning).
    // TRLC-LINKS: REQ-SND-001
    pub fn block(&mut self, n: usize) -> Vec<f32> {
        let (m, c) = fm_algorithm(self.alg);
        let inv_n = 1.0 / n as f32;
        let mut e = [0f32; 4];
        let mut de = [0f32; 4];
        for i in 0..4 {
            // velocity-scaled level folded into the envelope ramp
            let lv = self.level[i] * ((1.0 - self.vsens[i]) + self.vsens[i] * self.vel);
            let (v0, d) = self.env[i].block(self.gate, inv_n);
            e[i] = v0 * lv;
            de[i] = d * lv;
        }
        (0..n)
            .map(|_| {
                let mut y = [0f32; 4];
                for i in 0..4 {
                    e[i] += de[i];
                }
                let x3 = self.ph[3] + self.fb * self.y4;
                y[3] = sin2pi(x3) * e[3];
                self.y4 = y[3];
                let x2 = self.ph[2] + m[2][3] * y[3];
                y[2] = sin2pi(x2) * e[2];
                let x1 = (self.ph[1] + m[1][3] * y[3]) + m[1][2] * y[2];
                y[1] = sin2pi(x1) * e[1];
                let x0 = ((self.ph[0] + m[0][3] * y[3]) + m[0][2] * y[2]) + m[0][1] * y[1];
                y[0] = sin2pi(x0) * e[0];
                for i in 0..4 {
                    self.ph[i] += self.inc[i];
                    if self.ph[i] >= 1.0 {
                        self.ph[i] -= 1.0;
                    }
                }
                ((c[0] * y[0] + c[1] * y[1]) + c[2] * y[2]) + c[3] * y[3]
            })
            .collect()
    }
}

#[derive(Clone, Debug)]
pub struct FmBank {
    pub v: Vec<FmVoice>,
}

impl FmBank {
    // TRLC-LINKS: REQ-SND-001
    pub fn block(&mut self, n: usize) -> (Vec<f32>, Vec<f32>) {
        let mut l = [vec![0f32; n], vec![0f32; n]];
        let mut r = [vec![0f32; n], vec![0f32; n]];
        for (i, v) in self.v.iter_mut().enumerate() {
            let y = v.block(n);
            for s in 0..n {
                l[i % 2][s] += v.gl * y[s];
                r[i % 2][s] += v.gr * y[s];
            }
        }
        (
            (0..n).map(|s| l[0][s] + l[1][s]).collect(),
            (0..n).map(|s| r[0][s] + r[1][s]).collect(),
        )
    }

    // TRLC-LINKS: REQ-SND-032
    pub fn demo(n: usize, fs: f32, block: usize) -> FmBank {
        let base = [110.0f32, 146.8, 220.0, 293.7, 440.0, 587.3, 880.0, 1174.7];
        FmBank {
            v: (0..n)
                .map(|i| {
                    let spec = FmSpec {
                        f0: base[i % 8],
                        ratios: [1.0, 2.0 + 0.01 * i as f32, 3.0, 0.5],
                        alg: i,
                    };
                    let mut v = FmVoice::new(spec, Clock { fs, n: block });
                    v.gl = 0.4 + 0.02 * i as f32;
                    v.gr = 0.8 - v.gl;
                    v
                })
                .collect(),
        }
    }
}

#[cfg(test)]
mod fm_tests {
    use super::*;

    // TRLC-LINKS: REQ-SND-101
    // TRLC-LINKS: REQ-SND-001
    #[test]
    fn sine_and_fm() {
        for i in -3000..3000 {
            let x = i as f32 * 0.00123;
            assert!((sin2pi(x) - (2.0 * PI * x).sin()).abs() < 2e-6, "x {}", x);
        }
        let mut b = FmBank::demo(8, 48000.0, 32);
        for _ in 0..200 {
            let (l, r) = b.block(32);
            assert!(l.iter().chain(&r).all(|v| v.is_finite() && v.abs() < 8.0));
        }
        // an algorithm-7 voice (additive) with constant envelopes is a sum of sines
        let (m, c) = fm_algorithm(7);
        assert!(m.iter().flatten().all(|v| *v == 0.0) && c == [1.0; 4]);
    }
}

// ----------------------------------------------------------------------------- wavetable

/// Frame length of the wavetables.
pub const WT_LEN: usize = 2048;

/// Band-limited test wavetable (ours): `frames` frames morphing from a sine to a saw with
/// `harmonics` partials (one mip level: the firmware picks the level whose partials stay
/// below Nyquist for the note).
// TRLC-LINKS: REQ-SND-032
pub fn wt_table(frames: usize, harmonics: usize) -> Vec<Vec<f32>> {
    (0..frames)
        .map(|f| {
            let m = f as f32 / (frames.max(2) - 1) as f32;
            (0..WT_LEN)
                .map(|i| {
                    let t = i as f32 / WT_LEN as f32;
                    let mut s = (2.0 * PI * t).sin();
                    for h in 2..=harmonics {
                        s += m * (2.0 * PI * h as f32 * t).sin() / h as f32;
                    }
                    0.5 * s
                })
                .collect()
        })
        .collect()
}

/// Wavetable voice: linear interpolation within a frame and between frame `frame` and
/// `frame + 1` (weight `ff`), control-rate envelope.
#[derive(Clone, Debug)]
pub struct WtVoice {
    pub phase: f32,
    pub inc: f32,
    pub frame: usize,
    pub ff: f32,
    pub env: BEnv,
    pub e: f32,
    pub level: f32,
    pub vsens: f32,
    pub vel: f32,
    pub gate: f32,
    pub gl: f32,
    pub gr: f32,
}

#[derive(Clone, Debug)]
pub struct WtBank {
    pub table: Vec<Vec<f32>>,
    pub v: Vec<WtVoice>,
}

impl WtBank {
    // TRLC-LINKS: REQ-SND-032
    pub fn demo(voices: usize, fs: f32, n: usize) -> WtBank {
        let table = wt_table(4, 24);
        let base = [110.0f32, 164.8, 220.0, 329.6, 440.0, 659.3];
        WtBank {
            v: (0..voices)
                .map(|i| WtVoice {
                    phase: 0.0,
                    inc: base[i % 6] / fs,
                    frame: i % 3,
                    ff: 0.25 * (i % 4) as f32,
                    env: BEnv::new(AdsrMs::new([5.0, 300.0, 0.7, 250.0]), Clock { fs, n }),
                    e: 0.0,
                    level: 0.5,
                    vsens: 0.4,
                    vel: 0.8,
                    gate: 1.0,
                    gl: 0.3 + 0.03 * i as f32,
                    gr: 0.6 - 0.03 * i as f32,
                })
                .collect(),
            table,
        }
    }

    // TRLC-LINKS: REQ-SND-001
    pub fn block(&mut self, n: usize) -> (Vec<f32>, Vec<f32>) {
        let mut l = vec![0f32; n];
        let mut r = vec![0f32; n];
        for v in self.v.iter_mut() {
            v.render(&self.table, (&mut l, &mut r));
        }
        (l, r)
    }
}

impl WtVoice {
    /// One block of the voice added into `out` (left, right) with its pan gains.
    // TRLC-LINKS: REQ-SND-001
    fn render(&mut self, table: &[Vec<f32>], out: (&mut [f32], &mut [f32])) {
        let (l, r) = out;
        let n = l.len();
        let inv_n = 1.0 / n as f32;
        let lv = self.level * ((1.0 - self.vsens) + self.vsens * self.vel);
        let (v0, d) = self.env.block(self.gate, inv_n);
        let mut e = v0 * lv;
        let de = d * lv;
        let f0 = &table[self.frame];
        let f1 = &table[(self.frame + 1).min(table.len() - 1)];
        for s in 0..n {
            e += de;
            let pos = self.phase * WT_LEN as f32;
            let i = pos as i32 as usize;
            let fr = pos - i as f32;
            let i1 = (i + 1) & (WT_LEN - 1);
            let s0 = f0[i] + fr * (f0[i1] - f0[i]);
            let s1 = f1[i] + fr * (f1[i1] - f1[i]);
            let y = (s0 + self.ff * (s1 - s0)) * e;
            l[s] += self.gl * y;
            r[s] += self.gr * y;
            self.phase += self.inc;
            if self.phase >= 1.0 {
                self.phase -= 1.0;
            }
        }
        self.e = e;
    }
}

// ----------------------------------------------------------------- N-operator FM (6-op)

/// Eight 6-operator algorithms (ours, not a vendor table): `m[i][j]` (j > i) = 1 when
/// operator j modulates operator i, `c[i]` carrier weights. Operator 6 (index 5) has
/// self-feedback in all of them.
// TRLC-LINKS: REQ-SND-001
pub fn fm6_algorithm(a: usize) -> (Vec<Vec<f32>>, Vec<f32>) {
    let (chains, carriers) = FM6_ALGORITHMS[a % 8];
    let mut m = vec![vec![0f32; 6]; 6];
    let mut c = vec![0f32; 6];
    for ops in chains {
        for w in ops.windows(2) {
            m[w[1]][w[0]] = 1.0;
        }
    }
    for &i in carriers {
        c[i] = 1.0;
    }
    (m, c)
}

/// An [`fm6_algorithm`]: modulation chains (each operator modulates the next) and the
/// carriers.
type Fm6Algorithm = (&'static [&'static [usize]], &'static [usize]);

/// [`fm6_algorithm`]'s table.
const FM6_ALGORITHMS: [Fm6Algorithm; 8] = [
    (&[&[5, 4, 3, 2, 1, 0]], &[0]),
    (&[&[5, 4, 3, 2], &[1, 0]], &[0, 2]),
    (&[&[5, 4, 3], &[2, 1, 0]], &[0, 3]),
    (&[&[5, 4], &[3, 2], &[1, 0]], &[0, 2, 4]),
    (
        &[&[5, 0], &[5, 1], &[5, 2], &[5, 3], &[5, 4]],
        &[0, 1, 2, 3, 4],
    ),
    (&[&[5, 4, 0], &[3, 2, 0], &[1, 0]], &[0]),
    (&[&[5, 4]], &[0, 1, 2, 3, 4]),
    (&[], &[0, 1, 2, 3, 4, 5]),
];

/// FM voice with any number of operators (evaluated from the highest index down; the
/// phase-modulation sum of operator i adds its modulators from the highest index down).
#[derive(Clone, Debug)]
pub struct FmNVoice {
    pub ph: Vec<f32>,
    pub inc: Vec<f32>,
    pub level: Vec<f32>,
    pub vsens: Vec<f32>,
    pub env: Vec<BEnv>,
    pub m: Vec<Vec<f32>>,
    pub c: Vec<f32>,
    pub fb: f32,
    pub yfb: f32,
    pub vel: f32,
    pub gate: f32,
    pub gl: f32,
    pub gr: f32,
}

impl FmNVoice {
    // TRLC-LINKS: REQ-SND-001
    pub fn new6(f0: f32, alg: usize, clock: Clock) -> FmNVoice {
        let fs = clock.fs;
        let (m, c) = fm6_algorithm(alg);
        let ratios = [1.0f32, 2.0, 3.0, 1.0, 0.5, 4.0];
        FmNVoice {
            ph: vec![0.0; 6],
            inc: ratios.iter().map(|r| r * f0 / fs).collect(),
            level: vec![0.7, 0.5, 0.4, 0.35, 0.3, 0.25],
            vsens: vec![0.5, 0.3, 0.3, 0.2, 0.2, 0.1],
            env: (0..6)
                .map(|i| {
                    let e = [1.0 + i as f32, 150.0 + 50.0 * i as f32, 0.5, 200.0];
                    BEnv::new(AdsrMs::new(e), clock)
                })
                .collect(),
            m,
            c,
            fb: 0.1,
            yfb: 0.0,
            vel: 0.85,
            gate: 1.0,
            gl: 0.6,
            gr: 0.5,
        }
    }

    // TRLC-LINKS: REQ-SND-001
    pub fn block(&mut self, n: usize) -> Vec<f32> {
        let k = self.ph.len();
        let (mut e, de) = self.envelopes(n);
        (0..n)
            .map(|_| {
                for i in 0..k {
                    e[i] += de[i];
                }
                self.sample(&e)
            })
            .collect()
    }

    /// The operators' envelope ramps of a block of `n`: start values and increments.
    // TRLC-LINKS: REQ-SND-001
    fn envelopes(&mut self, n: usize) -> (Vec<f32>, Vec<f32>) {
        let k = self.ph.len();
        let inv_n = 1.0 / n as f32;
        let mut e = vec![0f32; k];
        let mut de = vec![0f32; k];
        for i in 0..k {
            let lv = self.level[i] * ((1.0 - self.vsens[i]) + self.vsens[i] * self.vel);
            let (v0, d) = self.env[i].block(self.gate, inv_n);
            e[i] = v0 * lv;
            de[i] = d * lv;
        }
        (e, de)
    }

    /// One output sample with operator levels `e`; advances the phases.
    // TRLC-LINKS: REQ-SND-001
    fn sample(&mut self, e: &[f32]) -> f32 {
        let k = self.ph.len();
        let mut y = vec![0f32; k];
        for i in (0..k).rev() {
            y[i] = sin2pi(self.op_phase(i, &y)) * e[i];
        }
        self.yfb = y[k - 1];
        for i in 0..k {
            self.ph[i] += self.inc[i];
            if self.ph[i] >= 1.0 {
                self.ph[i] -= 1.0;
            }
        }
        let mut o = 0f32;
        for i in 0..k {
            o += self.c[i] * y[i];
        }
        o
    }

    /// Operator `i`'s phase plus its feedback and the modulation by the operators above it
    /// (outputs `y`).
    // TRLC-LINKS: REQ-SND-001
    fn op_phase(&self, i: usize, y: &[f32]) -> f32 {
        let k = self.ph.len();
        let mut x = self.ph[i];
        if i == k - 1 {
            x += self.fb * self.yfb;
        }
        for j in (i + 1..k).rev() {
            x += self.m[i][j] * y[j];
        }
        x
    }
}

#[derive(Clone, Debug)]
pub struct FmNBank {
    pub v: Vec<FmNVoice>,
}

impl FmNBank {
    // TRLC-LINKS: REQ-SND-001
    pub fn block(&mut self, n: usize) -> (Vec<f32>, Vec<f32>) {
        let mut l = [vec![0f32; n], vec![0f32; n]];
        let mut r = [vec![0f32; n], vec![0f32; n]];
        for (i, v) in self.v.iter_mut().enumerate() {
            let y = v.block(n);
            for s in 0..n {
                l[i % 2][s] += v.gl * y[s];
                r[i % 2][s] += v.gr * y[s];
            }
        }
        (
            (0..n).map(|s| l[0][s] + l[1][s]).collect(),
            (0..n).map(|s| r[0][s] + r[1][s]).collect(),
        )
    }
    // TRLC-LINKS: REQ-SND-032
    pub fn demo6(voices: usize, fs: f32, n: usize) -> FmNBank {
        let base = [110.0f32, 146.8, 220.0, 293.7, 440.0, 587.3, 880.0, 1174.7];
        FmNBank {
            v: (0..voices)
                .map(|i| {
                    let mut v = FmNVoice::new6(base[i % 8], i, Clock { fs, n });
                    v.gl = 0.4 + 0.02 * i as f32;
                    v.gr = 0.8 - v.gl;
                    v
                })
                .collect(),
        }
    }
}
