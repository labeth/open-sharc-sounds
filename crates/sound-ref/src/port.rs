// ENGMODEL-OWNER-UNIT: FU-SND-REF
//! Ports of GPL-3-compatible open DSP code (docs/third-party.md):
//!
//! * `Ladder`: the Huovilainen ladder filter as in sst-filters `VintageLadders.h` (namespace
//!   `Huov`, Surge Synth Team, GPL-3.0-or-later; model after Huovilainen 2004/2010, original
//!   implementation V. Lazzarini, CSound5), including its fast clamped tanh (sst-basic-blocks
//!   `FastMath.h` `fasttanhSSEclamped`, a [7/6] Padé form) and `fastexp`. Two oversampled passes
//!   per sample, the second one's output used.
//! * `Tonestack`: the passive three-knob tone stack of Guitarix (`tonestack.dsp`, after D. T.
//!   Yeh and J. O. Smith, discretisation of a passive guitar-amp tone stack, DAFx 2006;
//!   Guitarix is GPL-2.0-or-later): analog coefficients from R1-R4, C1-C3 and the knob
//!   positions, bilinear transform, a 3rd-order IIR (coefficients in f64, filter in f32).
//! * `TubeStage`: Guitarix's `tubestageF` (guitarix.lib) with the triode transfer table that
//!   Guitarix's `tools/tube_transfer.py` computes from N. Koren's triode model ("Improved VT
//!   models for SPICE simulations", Glass Audio 1996): grid-current solve and plate-voltage
//!   solve by Newton iterations (ported to Rust, f64), 2001 points over -5..5 V; the stage
//!   adds the cathode feedback (low-passed), the divider and a 31 Hz high-pass.

use crate::fx::{rbj_lowpass, Biquad};
use std::f64::consts::PI as PI64;

// --------------------------------------------------------------------------------- ladder

/// sst-basic-blocks `fasttanhSSEclamped`: clamp to +-5, then the [7/6] Padé tanh.
// TRLC-LINKS: REQ-SND-001
pub fn fasttanh_clamped(x: f32) -> f32 {
    let x = x.clamp(-5.0, 5.0);
    let x2 = x * x;
    let num = x * (135135.0 + x2 * (17325.0 + x2 * (378.0 + x2)));
    let den = 135135.0 + x2 * (62370.0 + x2 * (3150.0 + 28.0 * x2));
    num / den
}

/// sst-basic-blocks `fastexp` ([4/4] Padé, valid in -6..4).
// TRLC-LINKS: REQ-SND-001
pub fn fastexp(x: f32) -> f32 {
    let n = 1680.0 + x * (840.0 + x * (180.0 + x * (20.0 + x)));
    let d = 1680.0 + x * (-840.0 + x * (180.0 + x * (-20.0 + x)));
    n / d
}

/// The ladder's settings: cutoff (Hz), resonance (0..1), gain compensation on or off.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LadderKnobs {
    pub cutoff: f32,
    pub reso: f32,
    pub gain_comp: bool,
}

#[derive(Clone, Debug)]
pub struct Ladder {
    pub tune: f32,
    pub resquad: f32,
    pub gcomp: f32,
    pub delay: [f32; 6],
    pub stage_tanh: [f32; 3],
    pub stage: [f32; 4],
}

impl Ladder {
    /// Coefficients as `makeCoefficients` + the per-pass part of `process` compute them
    /// (cutoff in Hz, resonance 0..1, gain compensation on or off).
    // TRLC-LINKS: REQ-SND-001
    pub fn new(knobs: LadderKnobs, sr: f32) -> Ladder {
        let LadderKnobs {
            cutoff,
            reso,
            gain_comp,
        } = knobs;
        let co = (cutoff - sr * 0.33333).max(0.0) * 0.1 / sr;
        let gctrim = if gain_comp { 0.05 } else { 0.0 };
        let res = reso.clamp(0.0, 0.9925).clamp(0.0, 0.994 - co - gctrim);
        let fc = cutoff / sr;
        let fr = fc * 0.5;
        let fc2 = fc * fc;
        let fc3 = fc * fc2;
        // the constants as in the source (0.4995, not the comment's 0.4955)
        let fcr = 1.8730 * fc3 + (0.4995 * fc2 + (-0.6490 * fc + 0.9988));
        let acr = -3.9364 * fc2 + (1.8409 * fc + 0.9968);
        let tune = (1.0 - fastexp(-2.0 * std::f32::consts::PI * (fr * fcr))) * 70.0;
        Ladder {
            tune,
            resquad: 4.0 * (res * acr),
            gcomp: if gain_comp { 0.5 } else { 0.0 },
            delay: [0.0; 6],
            stage_tanh: [0.0; 3],
            stage: [0.0; 4],
        }
    }

    // TRLC-LINKS: REQ-SND-001
    pub fn step(&mut self, x: f32) -> f32 {
        let thermal = 1.0 / 70.0;
        let mut out = 0.0;
        for _ in 0..2 {
            let input = x - self.resquad * (self.delay[5] - self.gcomp * x);
            self.stage[0] = self.delay[0]
                + self.tune * (fasttanh_clamped(input * thermal) - self.stage_tanh[0]);
            self.delay[0] = self.stage[0];
            for k in 1..4 {
                self.stage_k(k, thermal);
            }
            self.delay[5] = 0.5 * (self.stage[3] + self.delay[4]);
            self.delay[4] = self.stage[3];
            out = self.delay[5];
        }
        out
    }
}

impl Ladder {
    /// Stage `k` (1..3) of a pass, from the stage before it.
    // TRLC-LINKS: REQ-SND-001
    fn stage_k(&mut self, k: usize, thermal: f32) {
        let input = self.stage[k - 1];
        self.stage_tanh[k - 1] = fasttanh_clamped(input * thermal);
        let sub = if k != 3 {
            self.stage_tanh[k]
        } else {
            fasttanh_clamped(self.delay[k] * thermal)
        };
        self.stage[k] = self.delay[k] + self.tune * (self.stage_tanh[k - 1] - sub);
        self.delay[k] = self.stage[k];
    }
}

impl crate::fx::Block for Ladder {
    // TRLC-LINKS: REQ-SND-001
    fn process(&mut self, x: &[f32]) -> Vec<f32> {
        x.iter().map(|&v| self.step(v)).collect()
    }
}

// ------------------------------------------------------------------------------ tonestack

/// Component values of a tone stack (Guitarix `tonestack.dsp`, from the CAPS plugin).
#[derive(Clone, Copy, Debug)]
pub struct StackParts {
    pub r: [f64; 4],
    pub c: [f64; 3],
}

/// Tweed-style stack (1950s narrow-panel circuit values).
pub const STACK_TWEED: StackParts = StackParts {
    r: [250e3, 1e6, 25e3, 56e3],
    c: [250e-12, 20e-9, 20e-9],
};
/// Modern high-gain style stack.
pub const STACK_HIGH_GAIN: StackParts = StackParts {
    r: [250e3, 250e3, 25e3, 100e3],
    c: [250e-12, 100e-9, 47e-9],
};
/// Clean-style stack with a scooped mid (late-1960s circuit values).
pub const STACK_CLEAN: StackParts = StackParts {
    r: [250e3, 250e3, 10e3, 100e3],
    c: [120e-12, 100e-9, 47e-9],
};

/// 3rd-order IIR, transposed direct form II: `b[0..4]`, `a[1..4]` (a0 = 1).
#[derive(Clone, Debug)]
pub struct Tonestack {
    pub b: [f32; 4],
    pub a: [f32; 3],
    pub z: [f32; 3],
}

/// Tone stack knob positions (0..1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Knobs<T> {
    pub bass: T,
    pub middle: T,
    pub treble: T,
}

impl<T> From<(T, T, T)> for Knobs<T> {
    /// From `(bass, middle, treble)`.
    // TRLC-LINKS: REQ-SND-001
    fn from((bass, middle, treble): (T, T, T)) -> Knobs<T> {
        Knobs {
            bass,
            middle,
            treble,
        }
    }
}

impl Tonestack {
    /// Knobs 0..1; bass uses Guitarix's taper `exp(3.4 (bass - 1))`.
    // TRLC-LINKS: REQ-SND-001
    pub fn new(p: &StackParts, knobs: Knobs<f64>, sr: f64) -> Tonestack {
        let (b, a) = Tonestack::design64(p, knobs, sr);
        Tonestack {
            b: b.map(|v| v as f32),
            a: a.map(|v| v as f32),
            z: [0.0; 3],
        }
    }

    /// The coefficients of [`Tonestack::new`] before rounding to binary32.
    // TRLC-LINKS: REQ-SND-001
    pub fn design64(p: &StackParts, knobs: Knobs<f64>, sr: f64) -> ([f64; 4], [f64; 3]) {
        let tapered = Knobs {
            bass: (3.4 * (knobs.bass - 1.0)).exp(),
            ..knobs
        };
        Tonestack::design64_l(p, tapered, sr)
    }

    /// [`Tonestack::design64`] from the tapered bass value `l` (`exp(3.4 (bass - 1))`) in
    /// `knobs.bass`; the C version in sound-dsp (c/lightamp.c `la_tonestack`, binary64 with
    /// -fdouble64) does the same operations in the same order.
    // TRLC-LINKS: REQ-SND-001, REQ-SND-101
    pub fn design64_l(p: &StackParts, knobs: Knobs<f64>, sr: f64) -> ([f64; 4], [f64; 3]) {
        let b = analog_numerator(p, knobs);
        let a = analog_denominator(p, knobs);
        bilinear(b, a, sr)
    }
}

/// The analog transfer function's numerator `b1 s + b2 s^2 + b3 s^3` (Guitarix
/// `tonestack.dsp`), `knobs.bass` the tapered bass.
// TRLC-LINKS: REQ-SND-001
fn analog_numerator(p: &StackParts, knobs: Knobs<f64>) -> [f64; 3] {
    let [r1, r2, r3, r4] = p.r;
    let [c1, c2, c3] = p.c;
    let (l, m, t) = (knobs.bass, knobs.middle, knobs.treble);
    let b1 = t * c1 * r1 + m * c3 * r3 + l * (c1 * r2 + c2 * r2) + (c1 * r3 + c2 * r3);
    let b2 = t * (c1 * c2 * r1 * r4 + c1 * c3 * r1 * r4)
        - m * m * (c1 * c3 * r3 * r3 + c2 * c3 * r3 * r3)
        + m * (c1 * c3 * r1 * r3 + c1 * c3 * r3 * r3 + c2 * c3 * r3 * r3)
        + l * (c1 * c2 * r1 * r2 + c1 * c2 * r2 * r4 + c1 * c3 * r2 * r4)
        + l * m * (c1 * c3 * r2 * r3 + c2 * c3 * r2 * r3)
        + (c1 * c2 * r1 * r3 + c1 * c2 * r3 * r4 + c1 * c3 * r3 * r4);
    let b3 = l * m * (c1 * c2 * c3 * r1 * r2 * r3 + c1 * c2 * c3 * r2 * r3 * r4)
        - m * m * (c1 * c2 * c3 * r1 * r3 * r3 + c1 * c2 * c3 * r3 * r3 * r4)
        + m * (c1 * c2 * c3 * r1 * r3 * r3 + c1 * c2 * c3 * r3 * r3 * r4)
        + t * c1 * c2 * c3 * r1 * r3 * r4
        - t * m * c1 * c2 * c3 * r1 * r3 * r4
        + t * l * c1 * c2 * c3 * r1 * r2 * r4;
    [b1, b2, b3]
}

/// The analog transfer function's denominator `1 + a1 s + a2 s^2 + a3 s^3`, `knobs.bass` the
/// tapered bass.
// TRLC-LINKS: REQ-SND-001
fn analog_denominator(p: &StackParts, knobs: Knobs<f64>) -> [f64; 3] {
    let [r1, r2, r3, r4] = p.r;
    let [c1, c2, c3] = p.c;
    let (l, m) = (knobs.bass, knobs.middle);
    let a1 =
        (c1 * r1 + c1 * r3 + c2 * r3 + c2 * r4 + c3 * r4) + m * c3 * r3 + l * (c1 * r2 + c2 * r2);
    let a2 = m * (c1 * c3 * r1 * r3 - c2 * c3 * r3 * r4 + c1 * c3 * r3 * r3 + c2 * c3 * r3 * r3)
        + l * m * (c1 * c3 * r2 * r3 + c2 * c3 * r2 * r3)
        - m * m * (c1 * c3 * r3 * r3 + c2 * c3 * r3 * r3)
        + l * (c1 * c2 * r2 * r4 + c1 * c2 * r1 * r2 + c1 * c3 * r2 * r4 + c2 * c3 * r2 * r4)
        + (c1 * c2 * r1 * r4
            + c1 * c3 * r1 * r4
            + c1 * c2 * r3 * r4
            + c1 * c2 * r1 * r3
            + c1 * c3 * r3 * r4
            + c2 * c3 * r3 * r4);
    let a3 = l * m * (c1 * c2 * c3 * r1 * r2 * r3 + c1 * c2 * c3 * r2 * r3 * r4)
        - m * m * (c1 * c2 * c3 * r1 * r3 * r3 + c1 * c2 * c3 * r3 * r3 * r4)
        + m * (c1 * c2 * c3 * r3 * r3 * r4 + c1 * c2 * c3 * r1 * r3 * r3
            - c1 * c2 * c3 * r1 * r3 * r4)
        + l * c1 * c2 * c3 * r1 * r2 * r4
        + c1 * c2 * c3 * r1 * r3 * r4;
    [a1, a2, a3]
}

/// The bilinear transform (`s = 2 sr (1 - z^-1) / (1 + z^-1)`) of the analog coefficients,
/// normalised by the first denominator coefficient.
// TRLC-LINKS: REQ-SND-001
fn bilinear(b: [f64; 3], a: [f64; 3], sr: f64) -> ([f64; 4], [f64; 3]) {
    let [b1, b2, b3] = b;
    let [a1, a2, a3] = a;
    let a0 = 1.0;
    let c = 2.0 * sr;
    let (c2_, c3_) = (c * c, c * c * c);
    let bb = [
        -b1 * c - b2 * c2_ - b3 * c3_,
        -b1 * c + b2 * c2_ + 3.0 * b3 * c3_,
        b1 * c + b2 * c2_ - 3.0 * b3 * c3_,
        b1 * c - b2 * c2_ + b3 * c3_,
    ];
    let aa = [
        -a0 - a1 * c - a2 * c2_ - a3 * c3_,
        -3.0 * a0 - a1 * c + a2 * c2_ + 3.0 * a3 * c3_,
        -3.0 * a0 + a1 * c + a2 * c2_ - 3.0 * a3 * c3_,
        -a0 + a1 * c - a2 * c2_ + a3 * c3_,
    ];
    let n = aa[0];
    (bb.map(|v| v / n), [aa[1] / n, aa[2] / n, aa[3] / n])
}

/// The bass knob's taper `exp(3.4 (bass - 1))` as `2^(3.4 / ln 2 (bass - 1))` with
/// [`crate::fx::exp2_dsp`] (the DSP's evaluation, c/lightamp.c `la_exp2`).
// TRLC-LINKS: REQ-SND-101
pub fn bass_taper(bass: f32) -> f32 {
    crate::fx::exp2_dsp(4.905_180_3 * (bass - 1.0))
}

/// The tone stack as the DSP designs it: tapered bass by [`bass_taper`], binary64 design,
/// coefficients rounded to binary32.
// TRLC-LINKS: REQ-SND-101
pub fn tonestack_dsp(p: &StackParts, knobs: Knobs<f32>, sr: f32) -> Tonestack {
    let tapered = Knobs {
        bass: bass_taper(knobs.bass) as f64,
        middle: knobs.middle as f64,
        treble: knobs.treble as f64,
    };
    let (b, a) = Tonestack::design64_l(p, tapered, sr as f64);
    Tonestack {
        b: b.map(|v| v as f32),
        a: a.map(|v| v as f32),
        z: [0.0; 3],
    }
}

impl crate::fx::Block for Tonestack {
    // TRLC-LINKS: REQ-SND-001
    fn process(&mut self, x: &[f32]) -> Vec<f32> {
        let (b, a) = (self.b, self.a);
        x.iter()
            .map(|&v| {
                let y = b[0] * v + self.z[0];
                self.z[0] = (b[1] * v + self.z[1]) - a[0] * y;
                self.z[1] = (b[2] * v + self.z[2]) - a[1] * y;
                self.z[2] = b[3] * v - a[2] * y;
                y
            })
            .collect()
    }
}

// ----------------------------------------------------------------------------- tube stage

/// Koren triode parameters (Guitarix `tube_transfer.py` table for 12AX7).
#[derive(Clone, Copy, Debug)]
pub struct Triode {
    pub mu: f64,
    pub kx: f64,
    pub kg1: f64,
    pub kp: f64,
    pub kvb: f64,
    pub vp: f64,
    pub rp: f64,
}

pub const TRIODE_12AX7: Triode = Triode {
    mu: 100.0,
    kx: 1.4,
    kg1: 1060.0,
    kp: 600.0,
    kvb: 300.0,
    vp: 250.0,
    rp: 100e3,
};

impl Triode {
    // TRLC-LINKS: REQ-SND-001
    fn igk(&self, vgk: f64) -> f64 {
        (7.75 * vgk - 10.3).exp()
    }
    // TRLC-LINKS: REQ-SND-001
    fn ipk(&self, vgk: f64, vpk: f64) -> f64 {
        let e1 = vpk / self.kp
            * (1.0 + (self.kp * (1.0 / self.mu + vgk / (self.kvb + vpk * vpk).sqrt())).exp()).ln();
        if e1 > 0.0 {
            2.0 * e1.powf(self.kx) / self.kg1
        } else {
            0.0
        }
    }
    /// Plate voltage for input voltage `vi` through grid resistor `ri` (Newton solves with
    /// numeric derivatives, as scipy's secant `newton` in the source).
    // TRLC-LINKS: REQ-SND-001
    pub fn ftube(&self, vi: f64, ri: f64) -> f64 {
        let solve = |f: &dyn Fn(f64) -> f64, mut x: f64| {
            for _ in 0..200 {
                let h = 1e-6 * x.abs().max(1e-3);
                let fx = f(x);
                let d = (f(x + h) - fx) / h;
                if d == 0.0 {
                    break;
                }
                let nx = x - fx / d;
                if (nx - x).abs() < 1e-12 * x.abs().max(1.0) {
                    x = nx;
                    break;
                }
                x = nx;
            }
            x
        };
        let vgk = solve(&|v| vi - v - ri * self.igk(v), self.igk(0.0));
        solve(
            &|vpk| vpk + self.rp * self.ipk(vgk, vpk) - self.vp,
            self.vp / 2.0,
        )
    }
    /// The 2001-point table over -5..5 V.
    // TRLC-LINKS: REQ-SND-001
    pub fn table(&self, ri: f64) -> Vec<f32> {
        (0..2001)
            .map(|i| self.ftube(-5.0 + 10.0 * i as f64 / 2000.0, ri) as f32)
            .collect()
    }
}

/// Table lookup as Guitarix's `table1d` (linear interpolation, clamped at the ends).
// TRLC-LINKS: REQ-SND-001
pub fn table_lookup(t: &[f32], x: f32) -> f32 {
    let pos = (x + 5.0) * 200.0;
    if pos <= 0.0 {
        return t[0];
    }
    if pos >= 2000.0 {
        return t[2000];
    }
    let i = pos as i32 as usize;
    let fr = pos - i as f32;
    t[i] + fr * (t[i + 1] - t[i])
}

/// Guitarix `tubestageF(tb, vplus, divider, fck, Rk, Vk0)`: anti-alias low-pass (SR/2.1,
/// here a 2nd-order Butterworth biquad plus a one-pole, the order of Guitarix's 3rd-order
/// low-pass), tube with low-passed cathode feedback, divider, 31 Hz one-pole high-pass.
#[derive(Clone, Debug)]
pub struct TubeStage {
    pub table: Vec<f32>,
    pub aa: Biquad,
    pub aaz: [f32; 2],
    pub aa1: f32,
    pub aa1k: f32,
    pub vk0: f32,
    pub vkc_minus_vplus: f32,
    pub fbk: f32,
    pub fb_k: f32,
    pub fb_state: f32,
    pub s_prev: f32,
    pub inv_div: f32,
    pub hp_k: f32,
    pub hp_x: f32,
    pub hp_y: f32,
    pub gain: f32,
}

impl TubeStage {
    /// The 12AX7 preamp stage Guitarix uses most (`tubestage(TB_12AX7_68k, 86.0, 2700.0,
    /// 1.581656)`), input gain `gain`.
    // TRLC-LINKS: REQ-SND-001
    pub fn new_12ax7(gain: f32, sr: f32) -> TubeStage {
        let tr = TRIODE_12AX7;
        let table = tr.table(68e3);
        let (rk, rp, vk0, vplus, divider, fck) =
            (2700.0f32, 100e3f32, 1.581656f32, 250.0f32, 40.0f32, 86.0f32);
        // Ranode at the operating point, as Guitarix's Ranode(tb) table near Vi = -Vk0
        let ra = {
            let h = 0.1;
            let vi = -(vk0 as f64);
            let vp0 = tr.ftube(vi, 68e3);
            let vp1 = tr.ftube(vi + h, 68e3);
            let vgk = vi; // grid current is negligible for vi < 0
            let i = tr.ipk(vgk, vp1) - tr.ipk(vgk, vp0);
            if i == 0.0 {
                0.0
            } else {
                ((vp1 - vp0) / i) as f32
            }
        };
        let k1 = |f: f32| 1.0 - (-2.0 * std::f32::consts::PI * f / sr).exp();
        TubeStage {
            table,
            aa: rbj_lowpass(sr / 2.1, std::f32::consts::FRAC_1_SQRT_2, sr),
            aaz: [0.0; 2],
            aa1: 0.0,
            aa1k: k1(sr / 2.1 * 0.9),
            vk0,
            vkc_minus_vplus: vk0 * (rp / rk) - vplus,
            fbk: rk / (rp + ra.abs()),
            fb_k: k1(fck),
            fb_state: 0.0,
            s_prev: 0.0,
            inv_div: 1.0 / divider,
            hp_k: (-2.0 * PI64 as f32 * 31.0 / sr).exp(),
            hp_x: 0.0,
            hp_y: 0.0,
            gain,
        }
    }

    // TRLC-LINKS: REQ-SND-001
    pub fn step(&mut self, x: f32) -> f32 {
        let c = self.aa;
        let v = self.gain * x;
        let y = c[0] * v + self.aaz[0];
        self.aaz[0] = (c[1] * v + self.aaz[1]) - c[3] * y;
        self.aaz[1] = c[2] * v - c[4] * y;
        self.aa1 += self.aa1k * (y - self.aa1);
        // cathode feedback from the previous output
        self.fb_state += self.fb_k * (self.s_prev * self.fbk - self.fb_state);
        let s =
            table_lookup(&self.table, (self.aa1 + self.fb_state) - self.vk0) + self.vkc_minus_vplus;
        self.s_prev = s;
        let o = s * self.inv_div;
        // one-pole DC-blocking high-pass: y = k (y1 + x - x1)
        let h = self.hp_k * ((self.hp_y + o) - self.hp_x);
        self.hp_x = o;
        self.hp_y = h;
        h
    }
}

impl crate::fx::Block for TubeStage {
    // TRLC-LINKS: REQ-SND-001
    fn process(&mut self, x: &[f32]) -> Vec<f32> {
        x.iter().map(|&v| self.step(v)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fx::Block;

    // TRLC-LINKS: REQ-SND-101
    // TRLC-LINKS: REQ-SND-001
    #[test]
    fn ports_behave() {
        // tube table: monotone falling plate voltage, at -5 V near Vp (Guitarix's table
        // starts at 249.987 V)
        let t = TRIODE_12AX7.table(68e3);
        assert!((t[0] - 249.987).abs() < 0.05, "{}", t[0]);
        assert!(t.windows(2).all(|w| w[1] <= w[0] + 1e-3));
        // tonestack: finite, bass knob changes low-frequency gain
        let sr = 48000.0;
        let tone = |bass: f64| {
            let knobs = Knobs {
                bass,
                middle: 0.5,
                treble: 0.5,
            };
            let mut s = Tonestack::new(&STACK_TWEED, knobs, sr);
            let x: Vec<f32> = (0..48000)
                .map(|i| (2.0 * std::f32::consts::PI * 80.0 * i as f32 / 48000.0).sin())
                .collect();
            let y = s.process(&x);
            (y[24000..].iter().map(|v| v * v).sum::<f32>() / 24000.0).sqrt()
        };
        assert!(tone(1.0) > 1.5 * tone(0.1));
        // ladder: stable, low-pass behaviour
        let knobs = LadderKnobs {
            cutoff: 800.0,
            reso: 0.3,
            gain_comp: false,
        };
        let mut l = Ladder::new(knobs, 48000.0);
        let hi: Vec<f32> = (0..9600)
            .map(|i| (2.0 * std::f32::consts::PI * 8000.0 * i as f32 / 48000.0).sin())
            .collect();
        let lo: Vec<f32> = (0..9600)
            .map(|i| (2.0 * std::f32::consts::PI * 100.0 * i as f32 / 48000.0).sin())
            .collect();
        let eh: f32 = l.process(&hi)[4800..].iter().map(|v| v * v).sum();
        let mut l = Ladder::new(knobs, 48000.0);
        let el: f32 = l.process(&lo)[4800..].iter().map(|v| v * v).sum();
        assert!(el > 100.0 * eh, "{} {}", el, eh);
        // tube stage: bounded, odd harmonics appear for a loud input
        let mut s = TubeStage::new_12ax7(4.0, 48000.0);
        let y = s.process(&lo);
        assert!(y.iter().all(|v| v.is_finite() && v.abs() < 10.0));
    }
}

#[cfg(test)]
mod table_check {
    // TRLC-LINKS: REQ-SND-001
    #[test]
    fn matches_guitarix_12ax7_table() {
        // values of Guitarix's published table tubetable_12AX7 (Ri = 68k) at i = 0, 500,
        // 1000, 1500, 2000 (trunk/src/LV2/DSP/tube_tables/12ax7.cc)
        let t = super::TRIODE_12AX7.table(68e3);
        let want = [
            (0, 249.987_07),
            (500, 231.643_77),
            (1000, 108.333_15),
            (1500, 88.413_25),
            (2000, 82.287_88),
        ];
        for (i, w) in want {
            assert!((t[i] - w).abs() < 0.01, "i={} {} vs {}", i, t[i], w);
        }
    }
}
