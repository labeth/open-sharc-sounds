// ENGMODEL-OWNER-UNIT: FU-SND-REF
//! Deterministic pseudo-random numbers for generated test content: xorshift64* (S. Vigna, "An
//! experimental exploration of Marsaglia's xorshift generators, scrambled", ACM TOMS 2016, §3).

#[derive(Clone, Debug)]
pub struct Rng(u64);

impl Rng {
    // TRLC-LINKS: REQ-SND-032
    pub fn new(seed: u64) -> Rng {
        Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }
    // TRLC-LINKS: REQ-SND-032
    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    /// Uniform in [0, 1).
    // TRLC-LINKS: REQ-SND-032
    pub fn f64(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }
    /// Uniform in [-a, a).
    // TRLC-LINKS: REQ-SND-032
    pub fn uniform(&mut self, a: f32) -> f32 {
        ((self.f64() * 2.0 - 1.0) * a as f64) as f32
    }
    /// Approximately normal (sum of four uniforms), unit variance.
    // TRLC-LINKS: REQ-SND-032
    pub fn normal(&mut self) -> f32 {
        let s: f64 = (0..4).map(|_| self.f64()).sum::<f64>() - 2.0;
        (s * 3f64.sqrt()) as f32
    }
}

/// A generated test signal: length (samples), sample rate, seed, level.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SignalSpec {
    pub n: usize,
    pub sr: f32,
    pub seed: u64,
    pub amp: f32,
}

/// Band-limited-ish guitar-like test signal: decaying plucked partials plus noise, peak ~`amp`.
// TRLC-LINKS: REQ-SND-032
pub fn test_signal(spec: SignalSpec) -> Vec<f32> {
    let SignalSpec { n, sr, seed, amp } = spec;
    let mut r = Rng::new(seed);
    let f0 = [82.4f32, 110.0, 146.8, 196.0];
    (0..n)
        .map(|i| {
            let t = i as f32 / sr;
            let mut s = 0.0;
            for (k, f) in f0.iter().enumerate() {
                let env = (-(t * (2.0 + k as f32))).exp();
                for h in 1..6 {
                    s += env / h as f32 * (2.0 * std::f32::consts::PI * f * h as f32 * t).sin();
                }
            }
            amp * (0.12 * s + 0.02 * r.uniform(1.0))
        })
        .collect()
}
