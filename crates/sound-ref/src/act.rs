// ENGMODEL-OWNER-UNIT: FU-SND-REF
//! Activation functions of NAM models (sources: NeuralAmpModelerCore v0.2.0 `activations.h`,
//! see docs/third-party.md; the DSP tanh is our own fit, documented in docs/budgets.md) (names as in the NAM model JSON, `activations.h` of
//! NeuralAmpModelerCore v0.2.0) and the rational tanh used on the DSP.

/// Activation by NAM name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    Tanh,
    /// NAM's `fast_tanh` rational approximation.
    FastTanh,
    Hardtanh,
    ReLU,
    /// PyTorch default negative slope 0.01.
    LeakyReLU,
    Sigmoid,
}

impl Act {
    // TRLC-LINKS: REQ-SND-002
    pub fn from_name(s: &str) -> Option<Act> {
        Some(match s {
            "Tanh" => Act::Tanh,
            "Fasttanh" | "FastTanh" => Act::FastTanh,
            "Hardtanh" => Act::Hardtanh,
            "ReLU" => Act::ReLU,
            "LeakyReLU" => Act::LeakyReLU,
            "Sigmoid" => Act::Sigmoid,
            _ => return None,
        })
    }
    // TRLC-LINKS: REQ-SND-002, REQ-SND-111
    pub fn name(self) -> &'static str {
        match self {
            Act::Tanh => "Tanh",
            Act::FastTanh => "Fasttanh",
            Act::Hardtanh => "Hardtanh",
            Act::ReLU => "ReLU",
            Act::LeakyReLU => "LeakyReLU",
            Act::Sigmoid => "Sigmoid",
        }
    }
    /// Exact (libm) evaluation.
    // TRLC-LINKS: REQ-SND-101
    pub fn apply(self, x: f32) -> f32 {
        match self {
            Act::Tanh => x.tanh(),
            Act::FastTanh => fast_tanh(x),
            Act::Hardtanh => x.clamp(-1.0, 1.0),
            Act::ReLU => x.max(0.0),
            Act::LeakyReLU => {
                if x > 0.0 {
                    x
                } else {
                    0.01 * x
                }
            }
            Act::Sigmoid => 1.0 / (1.0 + (-x).exp()),
        }
    }
    /// Evaluation as the WaveNet kernels do it (tanh and sigmoid through [`tanh_wn`]).
    // TRLC-LINKS: REQ-SND-101
    pub fn apply_dsp(self, x: f32) -> f32 {
        match self {
            Act::Tanh | Act::FastTanh => tanh_wn(x),
            Act::Sigmoid => sigmoid_wn(x),
            a => a.apply(x),
        }
    }
}

/// NAM's `fast_tanh` (NeuralAmpModelerCore `activations.h`, MIT).
// TRLC-LINKS: REQ-SND-002
pub fn fast_tanh(x: f32) -> f32 {
    let ax = x.abs();
    let x2 = x * x;
    (x * (2.455_507_5 + 2.455_507_5 * ax + (0.893_229_85 + 0.821_226_7 * ax) * x2))
        / (2.445_066_3 + (2.445_066_3 + x2) * (x + 0.814_642_7 * x * ax).abs())
}

/// Clip bound of the DSP tanh: beyond it the rational function is replaced by +-1.
pub const TANH_CLIP: f32 = TANH_C[0];

/// Coefficients of the DSP tanh: `[clip, p0, p1, p2, p3, q1, q2, q3]`, tanh(x) ~
/// x (p0 + p1 x^2 + p2 x^4 + p3 x^6) / (1 + q1 x^2 + q2 x^4 + q3 x^6) for |x| <= clip.
/// Fitted by us (weighted least squares iterated to near-minimax, scripts in
/// `crates/sound-ref/tools/tanh_fit.py`); max abs error vs tanh over all x is 9.1e-7
/// (test `tanh_dsp_error`).
pub const TANH_C: [f32; 8] = [
    7.0,
    0.999_995_7,
    0.123_020_94,
    0.002_276_894_5,
    3.929_496_5e-6,
    0.456_339_46,
    0.021_071_778,
    0.000_142_339_7,
];

/// The DSP tanh, operation for operation as the kernels evaluate it (division done exactly
/// here; the DSP uses RECIPS plus two Newton steps, which agrees to about one ulp).
// TRLC-LINKS: REQ-SND-101
pub fn tanh_dsp(x: f32) -> f32 {
    let c = &TANH_C;
    let x = x.clamp(-c[0], c[0]);
    let x2 = x * x;
    let p = ((c[4] * x2 + c[3]) * x2 + c[2]) * x2 + c[1];
    let q = ((c[7] * x2 + c[6]) * x2 + c[5]) * x2 + 1.0;
    (p * x) / q
}

/// Sigmoid from the DSP tanh: 0.5 + 0.5 tanh(x/2).
// TRLC-LINKS: REQ-SND-101
pub fn sigmoid_dsp(x: f32) -> f32 {
    0.5 * tanh_dsp(0.5 * x) + 0.5
}

/// Coefficients of the WaveNet tanh: `[clip, p0, p1, p2, q1, q2]`, tanh(x) ~
/// x (p0 + p1 x^2 + p2 x^4) / (1 + q1 x^2 + q2 x^4) for |x| <= clip, +-1 beyond (hard
/// saturation through the clip). Fitted like [`TANH_C`] (`crates/sound-ref/tools/tanh_fit.py`,
/// degrees 2/2); the rational function's max abs error vs tanh over all x is 4.8e-5.
pub const TANH_WN_C: [f32; 6] = [
    5.0,
    0.999_810_06,
    0.101_723_3,
    0.000_654_954_4,
    0.434_504_1,
    0.012_639_262,
];

/// The RECIPS seed as the simulator models it (open-helixlt-sim `sharc::alu::recips`,
/// PGR 11-41): for the input interval [a, b) chosen by the 7 most significant fraction
/// bits, 2 / (a + b) rounded to 23 fraction bits, so |seed q - 1| <= 1/257 < 2^-8 as the manual
/// documents. The real ROM table is not published (open question #recips). For finite normal
/// `q > 0` (the denominator of [`tanh_wn`] is in [1, 20]).
// TRLC-LINKS: REQ-SND-102
pub fn recips_seed(q: f32) -> f32 {
    let b = q.to_bits();
    let exp = ((b >> 23) & 0xff) as i32 - 127;
    let idx = (b >> 16) & 0x7f;
    let lo = 1.0 + f64::from(idx) / 128.0;
    let m = 4.0 / (lo + lo + 1.0 / 128.0); // in (1, 2)
    let f23 = (((m - 1.0) * f64::from(1u32 << 23)).round() as u32).min((1 << 23) - 1);
    // mantissa 1.f23, exponent -exp - 1
    f32::from_bits(((126 - exp) as u32) << 23 | f23)
}

/// The WaveNet tanh, operation for operation as the WaveNet kernels evaluate it
/// (`sound_dsp::kern::tanh_loop_wn`): the clipped [`TANH_WN_C`] rational function with the
/// division as a RECIPS seed ([`recips_seed`]) and one Newton step folded into the result,
/// `(2 - q r0) (num r0)`. Max abs error vs tanh: 5.6e-5 with the simulator's seed (test
/// `tanh_wn_error`); for any seed within the manual's 8-bit accuracy it is at most 6.4e-5.
/// Hardware whose seed differs from the model differs from this function by at most about
/// 3e-5 (the one-step Newton error).
// TRLC-LINKS: REQ-SND-101, REQ-SND-102
pub fn tanh_wn(x: f32) -> f32 {
    tanh_wn_seeded(x, recips_seed)
}

/// [`tanh_wn`] with another RECIPS seed (to bound the effect of the hardware's unpublished
/// seed table: tests/tanh_seed.rs).
// TRLC-LINKS: REQ-SND-102
pub fn tanh_wn_seeded(x: f32, seed: impl FnOnce(f32) -> f32) -> f32 {
    let c = &TANH_WN_C;
    let x = x.clamp(-c[0], c[0]);
    let x2 = x * x;
    let p = (c[3] * x2 + c[2]) * x2 + c[1];
    let q = (c[5] * x2 + c[4]) * x2 + 1.0;
    let num = x * p;
    let r0 = seed(q);
    (2.0 - q * r0) * (num * r0)
}

/// Sigmoid from the WaveNet tanh: 0.5 + 0.5 tanh(x/2).
// TRLC-LINKS: REQ-SND-101
pub fn sigmoid_wn(x: f32) -> f32 {
    0.5 * tanh_wn(0.5 * x) + 0.5
}

#[cfg(test)]
mod tests {
    use super::*;
    // TRLC-LINKS: REQ-SND-101
    // TRLC-LINKS: REQ-SND-001
    #[test]
    fn tanh_dsp_error() {
        let mut e = 0f64;
        for i in -120_000..=120_000 {
            let x = i as f32 * 1e-4;
            e = e.max((tanh_dsp(x) as f64 - (x as f64).tanh()).abs());
        }
        assert!(e < 1.2e-6, "max err {}", e);
        assert!((tanh_dsp(100.0) - 1.0).abs() < 1.2e-6);
        assert!((tanh_dsp(-100.0) + 1.0).abs() < 1.2e-6);
        assert_eq!(tanh_dsp(0.0), 0.0);
    }
    // TRLC-LINKS: REQ-SND-102
    // TRLC-LINKS: REQ-SND-001
    #[test]
    fn tanh_wn_error() {
        let mut e = 0f64;
        for i in -1_200_000..=1_200_000 {
            let x = i as f32 * 1e-5;
            e = e.max((tanh_wn(x) as f64 - (x as f64).tanh()).abs());
        }
        assert!(e < 5.6e-5, "max err {}", e);
        assert!((tanh_wn(100.0) - 1.0).abs() < 5.6e-5);
        assert_eq!(tanh_wn(-3.0), -tanh_wn(3.0));
        assert_eq!(tanh_wn(0.0), 0.0);
    }
    // TRLC-LINKS: REQ-SND-102
    // TRLC-LINKS: REQ-SND-001
    #[test]
    fn recips_seed_accuracy() {
        for i in 0..100_000 {
            let q = 1.0 + i as f32 * 1.9e-4;
            assert!(
                (recips_seed(q) as f64 * q as f64 - 1.0).abs() < 1.0 / 256.0,
                "{q}"
            );
        }
    }
    // TRLC-LINKS: REQ-SND-001
    #[test]
    fn fast_tanh_close() {
        for i in -1000..=1000 {
            let x = i as f32 * 0.01;
            assert!((fast_tanh(x) - x.tanh()).abs() < 1e-3);
        }
    }
}
