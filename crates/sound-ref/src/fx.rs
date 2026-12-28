// ENGMODEL-OWNER-UNIT: FU-SND-REF
//! Effect and instrument building blocks (f32, per sample, exactly the operation order of the
//! SHARC kernels in `sound-dsp/asm/`):
//!
//! * biquad cascade, transposed direct form II (RBJ "Audio EQ Cookbook" coefficient design),
//! * state-variable filter, trapezoidal integration (A. Simper, "Linear Trapezoidal Integrated
//!   SVF", Cytomic technical paper, 2013, §"optimised 2"),
//! * modulated delay with linear interpolation and feedback (chorus, flanger, vibrato), the
//!   LFO a quadrature (rotation) oscillator,
//! * phaser: first-order allpass cascade with an LFO-swept coefficient,
//! * feedback delay network reverb, 8 lines, Hadamard feedback matrix, one-pole damping
//!   (Jot and Chaigne 1991; J. O. Smith, "Physical Audio Signal Processing", ch. "FDN reverberation"),
//! * plate reverb, the tank topology of J. Dattorro, "Effect Design Part 1", JAES 45(9), 1997,
//!   §"the plate reverb" (Figure 1 and Table 1 delays, rescaled from 29761 Hz to 48 kHz),
//! * noise gate and compressor with an envelope follower (D. Giannoulis et al., "Digital
//!   dynamic range compressor design - a tutorial and analysis", JAES 60(6), 2012, §2-3),
//! * band-limited oscillators with PolyBLEP (V. Välimäki, A. Huovilainen, "Antialiasing
//!   oscillators in subtractive synthesis", IEEE Signal Processing Magazine 24(2), 2007),
//! * ADSR envelope (exponential segments towards overshoot targets),
//! * drum voices: kick (sine with exponential pitch and amplitude decay plus click), snare
//!   (two decaying sine modes plus band-passed noise), hi-hat (high-passed noise burst).

use std::f32::consts::PI;

/// A mono block processor.
pub trait Block {
    fn process(&mut self, x: &[f32]) -> Vec<f32>;
}

// ------------------------------------------------------------------------------- biquad

/// One section: `[b0, b1, b2, a1, a2]` (a0 = 1).
pub type Biquad = [f32; 5];

/// RBJ cookbook designs (normalised by a0).
// TRLC-LINKS: REQ-SND-001
pub fn rbj_lowpass(f: f32, q: f32, fs: f32) -> Biquad {
    let w = 2.0 * PI * f / fs;
    let (s, c) = w.sin_cos();
    let al = s / (2.0 * q);
    let a0 = 1.0 + al;
    [
        (1.0 - c) / 2.0 / a0,
        (1.0 - c) / a0,
        (1.0 - c) / 2.0 / a0,
        -2.0 * c / a0,
        (1.0 - al) / a0,
    ]
}

/// Peaking EQ of `band` = (centre Hz, Q, gain dB).
// TRLC-LINKS: REQ-SND-001
pub fn rbj_peak(band: (f32, f32, f32), fs: f32) -> Biquad {
    let (f, q, gain_db) = band;
    let a = 10f32.powf(gain_db / 40.0);
    let w = 2.0 * PI * f / fs;
    let (s, c) = w.sin_cos();
    let al = s / (2.0 * q);
    let a0 = 1.0 + al / a;
    [
        (1.0 + al * a) / a0,
        -2.0 * c / a0,
        (1.0 - al * a) / a0,
        -2.0 * c / a0,
        (1.0 - al / a) / a0,
    ]
}

// TRLC-LINKS: REQ-SND-001
pub fn rbj_highpass(f: f32, q: f32, fs: f32) -> Biquad {
    let w = 2.0 * PI * f / fs;
    let (s, c) = w.sin_cos();
    let al = s / (2.0 * q);
    let a0 = 1.0 + al;
    [
        (1.0 + c) / 2.0 / a0,
        -(1.0 + c) / a0,
        (1.0 + c) / 2.0 / a0,
        -2.0 * c / a0,
        (1.0 - al) / a0,
    ]
}

#[derive(Clone)]
pub struct BiquadCascade {
    pub sec: Vec<Biquad>,
    pub z: Vec<[f32; 2]>,
}

impl BiquadCascade {
    // TRLC-LINKS: REQ-SND-001
    pub fn new(sec: Vec<Biquad>) -> Self {
        let n = sec.len();
        BiquadCascade {
            sec,
            z: vec![[0.0; 2]; n],
        }
    }
}

impl Block for BiquadCascade {
    // TRLC-LINKS: REQ-SND-001
    fn process(&mut self, x: &[f32]) -> Vec<f32> {
        x.iter()
            .map(|&v| {
                let mut x = v;
                for (c, z) in self.sec.iter().zip(self.z.iter_mut()) {
                    let y = c[0] * x + z[0];
                    let t = c[1] * x + z[1];
                    z[0] = t - c[3] * y;
                    z[1] = c[2] * x - c[4] * y;
                    x = y;
                }
                x
            })
            .collect()
    }
}

// ---------------------------------------------------------------------------------- SVF

/// Simper SVF; output `m0 v0 + m1 v1 + m2 v2` (lowpass: 0,0,1; bandpass: 0,1,0;
/// highpass: 1,-k,-1; notch: 1,-k,0).
#[derive(Clone)]
pub struct Svf {
    pub a1: f32,
    pub a2: f32,
    pub a3: f32,
    pub m: [f32; 3],
    pub ic1: f32,
    pub ic2: f32,
}

impl Svf {
    /// The filter at `f` Hz, quality `q`, with a zero output mix.
    // TRLC-LINKS: REQ-SND-001
    fn design(f: f32, q: f32, fs: f32) -> Svf {
        let g = (PI * f / fs).tan();
        let k = 1.0 / q;
        let a1 = 1.0 / (1.0 + g * (g + k));
        Svf {
            a1,
            a2: g * a1,
            a3: g * g * a1,
            m: [0.0; 3],
            ic1: 0.0,
            ic2: 0.0,
        }
    }
    // TRLC-LINKS: REQ-SND-001
    pub fn lowpass(f: f32, q: f32, fs: f32) -> Svf {
        Svf {
            m: [0.0, 0.0, 1.0],
            ..Svf::design(f, q, fs)
        }
    }
    // TRLC-LINKS: REQ-SND-001
    pub fn bandpass(f: f32, q: f32, fs: f32) -> Svf {
        Svf {
            m: [0.0, 1.0, 0.0],
            ..Svf::design(f, q, fs)
        }
    }
    // TRLC-LINKS: REQ-SND-001
    pub fn highpass(f: f32, q: f32, fs: f32) -> Svf {
        Svf {
            m: [1.0, -1.0 / q, -1.0],
            ..Svf::design(f, q, fs)
        }
    }
}

impl Block for Svf {
    // TRLC-LINKS: REQ-SND-001
    fn process(&mut self, x: &[f32]) -> Vec<f32> {
        x.iter()
            .map(|&v0| {
                let v3 = v0 - self.ic2;
                let v1 = self.a1 * self.ic1 + self.a2 * v3;
                let v2 = self.ic2 + self.a2 * self.ic1 + self.a3 * v3;
                self.ic1 = 2.0 * v1 - self.ic1;
                self.ic2 = 2.0 * v2 - self.ic2;
                self.m[0] * v0 + self.m[1] * v1 + self.m[2] * v2
            })
            .collect()
    }
}

// ------------------------------------------------------------------------- LFO and delay

/// Quadrature oscillator: (c, s) rotated by w each sample, starting at (1, 0).
#[derive(Clone, Copy)]
pub struct Lfo {
    pub c: f32,
    pub s: f32,
    pub cw: f32,
    pub sw: f32,
}

impl Lfo {
    // TRLC-LINKS: REQ-SND-001
    pub fn new(f: f32, fs: f32) -> Lfo {
        let w = 2.0 * PI * f / fs;
        Lfo {
            c: 1.0,
            s: 0.0,
            cw: w.cos(),
            sw: w.sin(),
        }
    }
    /// Returns the current sine and advances.
    // TRLC-LINKS: REQ-SND-001
    pub fn step(&mut self) -> f32 {
        let s = self.s;
        let c2 = self.c * self.cw - self.s * self.sw;
        let s2 = self.s * self.cw + self.c * self.sw;
        self.c = c2;
        self.s = s2;
        s
    }
}

/// Modulated delay: `d(t) = base + depth * lfo` samples (fractional, linear interpolation),
/// `y = dry x + wet r`, the delay input is `x + fb r` (`r` = delayed signal).
#[derive(Clone)]
pub struct ModDelay {
    pub buf: Vec<f32>,
    pub w: usize,
    pub base: f32,
    pub depth: f32,
    pub lfo: Lfo,
    pub fb: f32,
    pub dry: f32,
    pub wet: f32,
}

/// A [`ModDelay`]'s settings: line length (samples), delay `base +- depth` (samples),
/// feedback, dry and wet gains.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ModDelaySpec {
    pub len: usize,
    pub base: f32,
    pub depth: f32,
    pub fb: f32,
    pub dry: f32,
    pub wet: f32,
}

impl ModDelay {
    // TRLC-LINKS: REQ-SND-001
    pub fn new(s: ModDelaySpec, lfo: Lfo) -> Self {
        assert!(s.base - s.depth >= 1.0 && s.base + s.depth + 2.0 < s.len as f32);
        ModDelay {
            buf: vec![0.0; s.len],
            w: 0,
            base: s.base,
            depth: s.depth,
            lfo,
            fb: s.fb,
            dry: s.dry,
            wet: s.wet,
        }
    }
    // TRLC-LINKS: REQ-SND-001
    pub fn chorus(fs: f32) -> Self {
        let s = ModDelaySpec {
            len: 2048,
            base: 0.012 * fs,
            depth: 0.003 * fs,
            fb: 0.0,
            dry: 0.7,
            wet: 0.7,
        };
        ModDelay::new(s, Lfo::new(0.8, fs))
    }
    // TRLC-LINKS: REQ-SND-001
    pub fn flanger(fs: f32) -> Self {
        let s = ModDelaySpec {
            len: 512,
            base: 0.003 * fs,
            depth: 0.002 * fs,
            fb: 0.6,
            dry: 0.7,
            wet: 0.7,
        };
        ModDelay::new(s, Lfo::new(0.3, fs))
    }
}

impl Block for ModDelay {
    // TRLC-LINKS: REQ-SND-001
    fn process(&mut self, x: &[f32]) -> Vec<f32> {
        let n = self.buf.len();
        x.iter()
            .map(|&v| {
                let d = self.base + self.depth * self.lfo.step();
                let di = d as i32 as usize; // truncation (FIX with TRUNC on the DSP)
                let fr = d - di as f32;
                let i0 = (self.w + n - di) % n;
                let i1 = (self.w + n - di - 1) % n;
                let a = self.buf[i0];
                let b = self.buf[i1];
                let r = a + fr * (b - a);
                self.buf[self.w] = v + self.fb * r;
                self.w = (self.w + 1) % n;
                self.dry * v + self.wet * r
            })
            .collect()
    }
}

// -------------------------------------------------------------------------------- phaser

/// `stages` first-order allpasses `y = a (x - y1) + x1` with `a = center + width * lfo`,
/// feedback from the last stage, output `0.5 (x + ap)`.
#[derive(Clone)]
pub struct Phaser {
    pub x1: Vec<f32>,
    pub y1: Vec<f32>,
    pub center: f32,
    pub width: f32,
    pub fb: f32,
    pub last: f32,
    pub lfo: Lfo,
}

impl Phaser {
    // TRLC-LINKS: REQ-SND-001
    pub fn new(stages: usize, fs: f32) -> Phaser {
        Phaser {
            x1: vec![0.0; stages],
            y1: vec![0.0; stages],
            center: -0.6,
            width: 0.3,
            fb: 0.4,
            last: 0.0,
            lfo: Lfo::new(0.5, fs),
        }
    }
}

impl Block for Phaser {
    // TRLC-LINKS: REQ-SND-001
    fn process(&mut self, x: &[f32]) -> Vec<f32> {
        x.iter()
            .map(|&v| {
                let a = self.center + self.width * self.lfo.step();
                let mut u = v + self.fb * self.last;
                for k in 0..self.x1.len() {
                    let y = a * (u - self.y1[k]) + self.x1[k];
                    self.x1[k] = u;
                    self.y1[k] = y;
                    u = y;
                }
                self.last = u;
                0.5 * (v + u)
            })
            .collect()
    }
}

// ----------------------------------------------------------------------------------- FDN

/// 8-line FDN: lines read `r_i`, damped `d_i = r_i + c (d_i - r_i)` (one-pole lowpass with
/// coefficient c), mixed by the normalised Hadamard matrix and scaled by per-line gains
/// `g_i` (decay), plus the input; output = sum of `d_i` times 1/8 (wet) plus dry.
#[derive(Clone)]
pub struct Fdn {
    pub lines: Vec<Vec<f32>>,
    pub pos: Vec<usize>,
    pub damp: Vec<f32>,
    pub g: [f32; 8],
    pub c: f32,
    pub dry: f32,
    pub wet: f32,
}

/// Default line lengths (mutually prime, 21-66 ms at 48 kHz).
pub const FDN_LEN: [usize; 8] = [1031, 1327, 1523, 1801, 2053, 2381, 2713, 3169];

impl Fdn {
    // TRLC-LINKS: REQ-SND-001
    pub fn new(t60: f32, fs: f32, c: f32) -> Fdn {
        let mut g = [0f32; 8];
        for i in 0..8 {
            g[i] = 10f32.powf(-3.0 * FDN_LEN[i] as f32 / (t60 * fs));
        }
        Fdn {
            lines: FDN_LEN.iter().map(|&n| vec![0.0; n]).collect(),
            pos: vec![0; 8],
            damp: vec![0.0; 8],
            g,
            c,
            dry: 1.0,
            wet: 0.3,
        }
    }
}

/// The butterflies of a radix-2 stage of span `h` over `n` values, in group order: (group
/// start `i`, offset `j` < `h`); the pair is `i + j`, `i + j + h`.
// TRLC-LINKS: REQ-SND-001
pub(crate) fn butterflies(n: usize, h: usize) -> impl Iterator<Item = (usize, usize)> {
    (0..n)
        .step_by(2 * h)
        .flat_map(move |i| (0..h).map(move |j| (i, j)))
}

/// In-place fast Walsh-Hadamard of 8 values, scaled by 1/sqrt(8) at the end.
// TRLC-LINKS: REQ-SND-001
pub fn hadamard8(v: &mut [f32; 8]) {
    let mut h = 1;
    while h < 8 {
        for (i, j) in butterflies(8, h) {
            let (a, b) = (v[i + j], v[i + j + h]);
            v[i + j] = a + b;
            v[i + j + h] = a - b;
        }
        h *= 2;
    }
    let s = 1.0 / 8f32.sqrt();
    for x in v.iter_mut() {
        *x *= s;
    }
}

impl Block for Fdn {
    // TRLC-LINKS: REQ-SND-001
    fn process(&mut self, x: &[f32]) -> Vec<f32> {
        x.iter()
            .map(|&v| {
                let mut d = [0f32; 8];
                let mut sum = 0f32;
                for i in 0..8 {
                    let r = self.lines[i][self.pos[i]];
                    self.damp[i] = r + self.c * (self.damp[i] - r);
                    d[i] = self.damp[i];
                    sum += d[i];
                }
                hadamard8(&mut d);
                for i in 0..8 {
                    let n = self.lines[i].len();
                    self.lines[i][self.pos[i]] = self.g[i] * d[i] + v;
                    self.pos[i] = (self.pos[i] + 1) % n;
                }
                self.dry * v + self.wet * 0.125 * sum
            })
            .collect()
    }
}

// --------------------------------------------------------------------------------- plate

/// A delay line with an optional allpass coefficient.
#[derive(Clone)]
struct Line {
    buf: Vec<f32>,
    p: usize,
}

impl Line {
    // TRLC-LINKS: REQ-SND-001
    fn new(n: usize) -> Line {
        Line {
            buf: vec![0.0; n],
            p: 0,
        }
    }
    // TRLC-LINKS: REQ-SND-001
    fn read(&self) -> f32 {
        self.buf[self.p]
    }
    /// Read at `k` samples after the oldest (tap).
    // TRLC-LINKS: REQ-SND-001
    fn tap(&self, k: usize) -> f32 {
        let n = self.buf.len();
        self.buf[(self.p + n - 1 - k) % n]
    }
    // TRLC-LINKS: REQ-SND-001
    fn write(&mut self, v: f32) {
        self.buf[self.p] = v;
        self.p = (self.p + 1) % self.buf.len();
    }
    /// Schroeder allpass `y = -g u + d; line <- u + g y` (Dattorro's sign convention).
    // TRLC-LINKS: REQ-SND-001
    fn allpass(&mut self, u: f32, g: f32) -> f32 {
        let d = self.read();
        let w = u - g * d;
        self.write(w);
        d + g * w
    }
}

/// Dattorro plate (mono in, mono out = left output taps), modulation of the tank allpasses
/// omitted (fixed delays), decay `decay`, damping `damp`, bandwidth `bw`.
#[derive(Clone)]
pub struct Plate {
    bw_z: f32,
    ap_in: Vec<Line>,
    tank: [[Line; 4]; 2],
    damp_z: [f32; 2],
    pub decay: f32,
    pub damp: f32,
    pub bw: f32,
    pub dry: f32,
    pub wet: f32,
}

/// The left output taps (tank side, line, samples at 48 kHz before the newest, sign).
const PLATE_TAPS: [(usize, usize, usize, f32); 7] = [
    (1, 1, 266, 1.0),
    (1, 1, 2974, 1.0),
    (1, 2, 1913, -1.0),
    (1, 3, 1996, 1.0),
    (0, 1, 1990, -1.0),
    (0, 2, 187, -1.0),
    (0, 3, 1066, -1.0),
];

/// Dattorro Table 1 delays (samples at 29761 Hz) scaled to `fs`.
// TRLC-LINKS: REQ-SND-001
fn dl(n: usize, fs: f32) -> usize {
    ((n as f32) * fs / 29761.0).round() as usize
}

impl Plate {
    // TRLC-LINKS: REQ-SND-001
    pub fn new(fs: f32) -> Plate {
        let mk = |d: [usize; 4]| d.map(|n| Line::new(dl(n, fs)));
        Plate {
            bw_z: 0.0,
            ap_in: [142, 107, 379, 277]
                .iter()
                .map(|&n| Line::new(dl(n, fs)))
                .collect(),
            tank: [mk([672, 4453, 1800, 3720]), mk([908, 4217, 2656, 3163])],
            damp_z: [0.0; 2],
            decay: 0.5,
            damp: 0.0005f32.max(0.3),
            bw: 0.9995,
            dry: 1.0,
            wet: 0.3,
        }
    }
    /// Words of delay memory.
    // TRLC-LINKS: REQ-SND-001
    pub fn words(&self) -> usize {
        self.ap_in.iter().map(|l| l.buf.len()).sum::<usize>()
            + self
                .tank
                .iter()
                .flatten()
                .map(|l| l.buf.len())
                .sum::<usize>()
    }
}

impl Plate {
    /// Line lengths: input allpasses, then tank side 0 and side 1 (allpass, delay, allpass,
    /// delay).
    // TRLC-LINKS: REQ-SND-001
    pub fn lengths(&self) -> (Vec<usize>, [[usize; 4]; 2]) {
        (
            self.ap_in.iter().map(|l| l.buf.len()).collect(),
            [0, 1].map(|s| [0, 1, 2, 3].map(|i| self.tank[s][i].buf.len())),
        )
    }
    /// Output taps (tank side, line, samples before the newest, sign); the first is added
    /// to zero.
    // TRLC-LINKS: REQ-SND-001
    pub fn taps(&self) -> Vec<(usize, usize, usize, f32)> {
        PLATE_TAPS
            .iter()
            .map(|&(s, l, n, sign)| {
                (
                    s,
                    l,
                    dl(n, 48000.0).min(self.tank[s][l].buf.len() - 1),
                    sign,
                )
            })
            .collect()
    }
}

impl Block for Plate {
    // TRLC-LINKS: REQ-SND-001
    fn process(&mut self, x: &[f32]) -> Vec<f32> {
        let gi = [0.75f32, 0.75, 0.625, 0.625];
        let taps = self.taps();
        x.iter()
            .map(|&v| {
                self.bw_z += self.bw * (v - self.bw_z);
                let mut u = self.bw_z;
                for (k, l) in self.ap_in.iter_mut().enumerate() {
                    u = l.allpass(u, gi[k]);
                }
                // cross-coupled tank: each side starts from the other side's last delay
                let back = [self.tank[1][3].read(), self.tank[0][3].read()];
                for s in 0..2 {
                    let t = &mut self.tank[s];
                    let a = t[0].allpass(u + self.decay * back[s], -0.7);
                    let d1 = t[1].read();
                    t[1].write(a);
                    self.damp_z[s] = d1 + self.damp * (self.damp_z[s] - d1);
                    let b = t[2].allpass(self.decay * self.damp_z[s], 0.5);
                    t[3].write(b);
                }
                // output taps (left, Table 2 subset, scaled)
                let mut y = 0f32;
                for (k, &(side, line, at, sign)) in taps.iter().enumerate() {
                    let t = self.tank[side][line].tap(at);
                    y = if k == 0 {
                        t
                    } else if sign > 0.0 {
                        y + t
                    } else {
                        y - t
                    };
                }
                self.dry * v + self.wet * 0.6 * y
            })
            .collect()
    }
}

// ------------------------------------------------------------------------------ dynamics

/// Peak envelope follower: `e += (|x| > e ? att : rel) (|x| - e)`.
#[derive(Clone, Copy)]
pub struct Env {
    pub e: f32,
    pub att: f32,
    pub rel: f32,
}

impl Env {
    // TRLC-LINKS: REQ-SND-001
    pub fn new(att_ms: f32, rel_ms: f32, fs: f32) -> Env {
        let k = |ms: f32| 1.0 - (-1.0 / (ms * 0.001 * fs)).exp();
        Env {
            e: 0.0,
            att: k(att_ms),
            rel: k(rel_ms),
        }
    }
    // TRLC-LINKS: REQ-SND-001
    pub fn step(&mut self, x: f32) -> f32 {
        let a = x.abs();
        let k = if a > self.e { self.att } else { self.rel };
        self.e += k * (a - self.e);
        self.e
    }
}

/// Noise gate: open while the envelope exceeds `open` (linear), closed below `close`;
/// gain moves towards 1 / 0 with coefficient `k`.
#[derive(Clone)]
pub struct Gate {
    pub env: Env,
    pub open: f32,
    pub close: f32,
    pub k: f32,
    pub g: f32,
    pub on: bool,
}

impl Gate {
    // TRLC-LINKS: REQ-SND-001, REQ-SND-123, REQ-SND-124
    pub fn new(fs: f32) -> Gate {
        Gate {
            env: Env::new(0.5, 50.0, fs),
            open: 0.02,
            close: 0.01,
            k: 1.0 - (-1.0 / (0.002 * fs)).exp(),
            g: 0.0,
            on: false,
        }
    }
}

impl Block for Gate {
    // ENGMODEL-LINKS: SM-SND-REF-NOISE-GATE, STATE-SND-REF-NGATE-CLOSED, STATE-SND-REF-NGATE-OPEN
    // ENGMODEL-LINKS: TR-SND-REF-NGATE-OPEN, TR-SND-REF-NGATE-CLOSE, EVT-SND-REF-NGATE-RISE, EVT-SND-REF-NGATE-FALL
    // TRLC-LINKS: REQ-SND-123, REQ-SND-124
    fn process(&mut self, x: &[f32]) -> Vec<f32> {
        x.iter()
            .map(|&v| {
                let e = self.env.step(v);
                if e > self.open {
                    self.on = true;
                }
                if e < self.close {
                    self.on = false;
                }
                let t = if self.on { 1.0 } else { 0.0 };
                self.g += self.k * (t - self.g);
                self.g * v
            })
            .collect()
    }
}

/// log2 as the DSP computes it: exponent by LOGB plus a degree-4 polynomial of the mantissa
/// m in [1, 2) (fit by us, `tools/log_exp_fit.py`, max error 1.1e-4), so `log2(x) ~ e + p(m - 1)`.
pub const LOG2_P: [f32; 5] = [0.0, 1.438_725_3, -0.677_781_9, 0.321_185_87, -0.082_129_32];

// TRLC-LINKS: REQ-SND-101
pub fn log2_dsp(x: f32) -> f32 {
    if x <= 0.0 {
        return -126.0;
    }
    let b = x.to_bits();
    let e = ((b >> 23) & 0xFF) as i32 - 127;
    let m = f32::from_bits((b & 0x7F_FFFF) | 0x3F80_0000) - 1.0;
    let p = &LOG2_P;
    let poly = (((p[4] * m + p[3]) * m + p[2]) * m + p[1]) * m + p[0];
    e as f32 + poly
}

/// 2^x as the DSP computes it: integer part by FIX (floor), fraction by a degree-4
/// polynomial (fit by us, `tools/log_exp_fit.py`, relative error 5e-6), combined by SCALB.
pub const EXP2_P: [f32; 5] = [1.0, 0.693_003_9, 0.241_549_83, 0.051_744_27, 0.013_701_987];

// TRLC-LINKS: REQ-SND-101
pub fn exp2_dsp(x: f32) -> f32 {
    // floor via truncation of a positive biased value (TRUNC on the DSP)
    let xb = x.clamp(-126.0, 126.0) + 128.0;
    let i = xb as i32;
    let f = xb - i as f32;
    let p = &EXP2_P;
    let poly = (((p[4] * f + p[3]) * f + p[2]) * f + p[1]) * f + p[0];
    poly * 2f32.powi(i - 128)
}

/// Feed-forward compressor in the log domain: level `L = 20 log10(env)` (as 6.0206 log2),
/// gain `G = min(0, (T - L)(1 - 1/R))` dB (hard knee), smoothed linearly, applied with
/// make-up gain.
#[derive(Clone)]
pub struct Compressor {
    pub env: Env,
    pub thresh_db: f32,
    pub ratio: f32,
    pub makeup_db: f32,
}

impl Compressor {
    // TRLC-LINKS: REQ-SND-001
    pub fn new(fs: f32) -> Compressor {
        Compressor {
            env: Env::new(5.0, 80.0, fs),
            thresh_db: -20.0,
            ratio: 4.0,
            makeup_db: 6.0,
        }
    }
}

impl Block for Compressor {
    // TRLC-LINKS: REQ-SND-001
    fn process(&mut self, x: &[f32]) -> Vec<f32> {
        let s = 1.0 - 1.0 / self.ratio;
        x.iter()
            .map(|&v| {
                let e = self.env.step(v).max(1e-6);
                let l = 6.0206 * log2_dsp(e);
                let g = ((self.thresh_db - l) * s).min(0.0) + self.makeup_db;
                v * exp2_dsp(g * 0.166_096_4)
            })
            .collect()
    }
}

// --------------------------------------------------------------------------- oscillators

/// PolyBLEP correction for a phase `t` in [0, 1), increment `dt` and its inverse `idt`.
// TRLC-LINKS: REQ-SND-001
pub fn polyblep(t: f32, dt: f32, idt: f32) -> f32 {
    if t < dt {
        let u = t * idt;
        u + u - u * u - 1.0
    } else if t > 1.0 - dt {
        let u = (t - 1.0) * idt;
        u * u + u + u + 1.0
    } else {
        0.0
    }
}

/// Saw (`pulse` false) or 50 % square, amplitude 1, PolyBLEP corrected.
#[derive(Clone)]
pub struct Osc {
    pub phase: f32,
    pub dt: f32,
    pub idt: f32,
    pub pulse: bool,
}

impl Osc {
    // TRLC-LINKS: REQ-SND-001
    pub fn new(f: f32, fs: f32, pulse: bool) -> Osc {
        Osc {
            phase: 0.0,
            dt: f / fs,
            idt: fs / f,
            pulse,
        }
    }
    // TRLC-LINKS: REQ-SND-001
    pub fn step(&mut self) -> f32 {
        let t = self.phase;
        let mut y = if self.pulse {
            (if t < 0.5 { 1.0 } else { -1.0 }) + polyblep(t, self.dt, self.idt) - {
                let t2 = t + 0.5;
                polyblep(if t2 >= 1.0 { t2 - 1.0 } else { t2 }, self.dt, self.idt)
            }
        } else {
            2.0 * t - 1.0 - polyblep(t, self.dt, self.idt)
        };
        if !y.is_finite() {
            y = 0.0;
        }
        self.phase += self.dt;
        if self.phase >= 1.0 {
            self.phase -= 1.0;
        }
        y
    }
}

impl Block for Osc {
    /// Generator: the input only sets the block length; output = oscillator times input
    /// (pass 1.0 for a plain oscillator).
    // TRLC-LINKS: REQ-SND-001
    fn process(&mut self, x: &[f32]) -> Vec<f32> {
        x.iter().map(|&a| a * self.step()).collect()
    }
}

/// ADSR: attack towards 1.2 (stops at 1), decay towards the sustain level, release towards 0;
/// gate on for `gate_len` samples from the start.
#[derive(Clone)]
pub struct Adsr {
    pub ka: f32,
    pub kd: f32,
    pub kr: f32,
    pub sustain: f32,
    pub v: f32,
    pub stage: u8,
    pub t: usize,
    pub gate_len: usize,
}

/// ADSR settings: attack, decay and release times (ms) and the sustain level.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AdsrMs {
    pub a_ms: f32,
    pub d_ms: f32,
    pub s: f32,
    pub r_ms: f32,
}

impl AdsrMs {
    /// From `[attack ms, decay ms, sustain level, release ms]`.
    // TRLC-LINKS: REQ-SND-001
    pub fn new(v: [f32; 4]) -> AdsrMs {
        AdsrMs {
            a_ms: v[0],
            d_ms: v[1],
            s: v[2],
            r_ms: v[3],
        }
    }
}

impl Adsr {
    // ENGMODEL-LINKS: SM-SND-REF-ENVELOPE, TR-SND-REF-ENV-ATTACK, EVT-SND-REF-GATE-ON
    // TRLC-LINKS: REQ-SND-001, REQ-SND-120
    pub fn new(env: AdsrMs, gate_len: usize, fs: f32) -> Adsr {
        let k = |ms: f32| 1.0 - (-1.0 / (ms * 0.001 * fs)).exp();
        Adsr {
            ka: k(env.a_ms),
            kd: k(env.d_ms),
            kr: k(env.r_ms),
            sustain: env.s,
            v: 0.0,
            stage: 0,
            t: 0,
            gate_len,
        }
    }
    // ENGMODEL-LINKS: SM-SND-REF-ENVELOPE, STATE-SND-REF-ENV-ATTACK, STATE-SND-REF-ENV-DECAY, STATE-SND-REF-ENV-RELEASE
    // ENGMODEL-LINKS: TR-SND-REF-ENV-ATTACK, TR-SND-REF-ENV-PEAK, TR-SND-REF-ENV-RELEASE-ATTACK, TR-SND-REF-ENV-RELEASE-DECAY
    // ENGMODEL-LINKS: EVT-SND-REF-GATE-ON, EVT-SND-REF-ENV-PEAK, EVT-SND-REF-GATE-OFF
    // TRLC-LINKS: REQ-SND-120, REQ-SND-121, REQ-SND-122
    pub fn step(&mut self) -> f32 {
        if self.t == self.gate_len {
            self.stage = 2;
        }
        self.t += 1;
        match self.stage {
            0 => {
                self.v += self.ka * (1.2 - self.v);
                if self.v >= 1.0 {
                    self.v = 1.0;
                    self.stage = 1;
                }
            }
            1 => self.v += self.kd * (self.sustain - self.v),
            _ => self.v += self.kr * (0.0 - self.v),
        }
        self.v
    }
}

impl Block for Adsr {
    // TRLC-LINKS: REQ-SND-001
    fn process(&mut self, x: &[f32]) -> Vec<f32> {
        x.iter().map(|&a| a * self.step()).collect()
    }
}

// --------------------------------------------------------------------------------- drums

/// 32-bit Galois LFSR noise in [-1, 1) (taps 0xA3000000).
#[derive(Clone, Copy)]
pub struct Noise(pub u32);

impl Noise {
    // TRLC-LINKS: REQ-SND-001
    pub fn step(&mut self) -> f32 {
        let lsb = self.0 & 1;
        self.0 >>= 1;
        if lsb != 0 {
            self.0 ^= 0xA300_0000;
        }
        (self.0 as i32) as f32 * (1.0 / 2_147_483_648.0)
    }
}

/// Kick: sine (quadrature oscillator whose rotation is re-derived from the pitch each
/// sample by a 2nd-order sin/cos approximation) with exponential pitch drop and decay, plus a
/// noise click.
#[derive(Clone)]
pub struct Kick {
    pub c: f32,
    pub s: f32,
    pub w: f32,
    pub w_end: f32,
    pub kw: f32,
    pub amp: f32,
    pub ka: f32,
    pub click: f32,
    pub kc: f32,
    pub noise: Noise,
}

impl Kick {
    // TRLC-LINKS: REQ-SND-001
    pub fn new(fs: f32) -> Kick {
        Kick {
            c: 1.0,
            s: 0.0,
            w: 2.0 * PI * 180.0 / fs,
            w_end: 2.0 * PI * 45.0 / fs,
            kw: 1.0 - (-1.0 / (0.03 * fs)).exp(),
            amp: 1.0,
            ka: (-1.0 / (0.25 * fs)).exp(),
            click: 0.5,
            kc: (-1.0 / (0.002 * fs)).exp(),
            noise: Noise(0x1234_5678),
        }
    }
    // TRLC-LINKS: REQ-SND-001
    pub fn step(&mut self) -> f32 {
        let y = self.amp * self.s + self.click * self.noise.step();
        // rotation by w: cos ~ 1 - w^2/2, sin ~ w - w^3/6 (w < 0.03)
        let w2 = self.w * self.w;
        let cw = 1.0 - 0.5 * w2;
        let sw = self.w - 0.166_666_67 * w2 * self.w;
        let c2 = self.c * cw - self.s * sw;
        let s2 = self.s * cw + self.c * sw;
        self.c = c2;
        self.s = s2;
        self.w += self.kw * (self.w_end - self.w);
        self.amp *= self.ka;
        self.click *= self.kc;
        y
    }
}

impl Block for Kick {
    // TRLC-LINKS: REQ-SND-001
    fn process(&mut self, x: &[f32]) -> Vec<f32> {
        x.iter().map(|&a| a * self.step()).collect()
    }
}

/// Snare: two decaying sine modes (180 Hz, 330 Hz, quadrature oscillators) plus noise
/// through a bandpass SVF, each with its own exponential decay.
#[derive(Clone)]
pub struct Snare {
    pub m: [Lfo; 2],
    pub am: f32,
    pub km: f32,
    pub an: f32,
    pub kn: f32,
    pub bp: Svf,
    pub noise: Noise,
}

impl Snare {
    // TRLC-LINKS: REQ-SND-001
    pub fn new(fs: f32) -> Snare {
        Snare {
            m: [Lfo::new(180.0, fs), Lfo::new(330.0, fs)],
            am: 0.6,
            km: (-1.0 / (0.08 * fs)).exp(),
            an: 0.8,
            kn: (-1.0 / (0.15 * fs)).exp(),
            bp: Svf::bandpass(3000.0, 0.7, fs),
            noise: Noise(0x0BAD_F00D),
        }
    }
}

impl Block for Snare {
    // TRLC-LINKS: REQ-SND-001
    fn process(&mut self, x: &[f32]) -> Vec<f32> {
        x.iter()
            .map(|&a| {
                let t = self.m[0].step() + self.m[1].step();
                let n = self.bp.process(&[self.noise.step()])[0];
                let y = self.am * t + self.an * n;
                self.am *= self.km;
                self.an *= self.kn;
                a * y
            })
            .collect()
    }
}

/// Hi-hat: noise through a highpass SVF (7 kHz) with a short exponential decay.
#[derive(Clone)]
pub struct Hat {
    pub hp: Svf,
    pub amp: f32,
    pub k: f32,
    pub noise: Noise,
}

impl Hat {
    // TRLC-LINKS: REQ-SND-001
    pub fn new(fs: f32) -> Hat {
        let q = 0.8;
        Hat {
            hp: Svf::highpass(7000.0, q, fs),
            amp: 0.7,
            k: (-1.0 / (0.05 * fs)).exp(),
            noise: Noise(0x5EED_1234),
        }
    }
}

impl Block for Hat {
    // TRLC-LINKS: REQ-SND-001
    fn process(&mut self, x: &[f32]) -> Vec<f32> {
        x.iter()
            .map(|&a| {
                let n = self.hp.process(&[self.noise.step()])[0];
                let y = self.amp * n;
                self.amp *= self.k;
                a * y
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const FS: f32 = 48000.0;

    fn tone(f: f32, n: usize) -> Vec<f32> {
        (0..n)
            .map(|i| (2.0 * PI * f * i as f32 / FS).sin())
            .collect()
    }
    fn rms(v: &[f32]) -> f32 {
        (v.iter().map(|x| x * x).sum::<f32>() / v.len() as f32).sqrt()
    }

    // TRLC-LINKS: REQ-SND-001
    #[test]
    fn filters_attenuate_as_designed() {
        // lowpass at 1 kHz: -3 dB at fc (Q = 0.707), strong attenuation at 10 kHz
        for mut b in [
            Box::new(BiquadCascade::new(vec![rbj_lowpass(
                1000.0,
                std::f32::consts::FRAC_1_SQRT_2,
                FS,
            )])) as Box<dyn Block>,
            Box::new(Svf::lowpass(1000.0, std::f32::consts::FRAC_1_SQRT_2, FS)),
        ] {
            let g1 = rms(&b.process(&tone(1000.0, 48000))[24000..]) / rms(&tone(1000.0, 24000));
            let g10 =
                rms(&b.process(&tone(10000.0, 48000))[24000..]) / std::f32::consts::FRAC_1_SQRT_2;
            assert!(
                (20.0 * g1.log10() + 3.01).abs() < 0.1,
                "fc gain {}",
                20.0 * g1.log10()
            );
            assert!(20.0 * g10.log10() < -35.0);
        }
        // peak +6 dB at its center
        let mut p = BiquadCascade::new(vec![rbj_peak((2000.0, 1.0, 6.0), FS)]);
        let g = rms(&p.process(&tone(2000.0, 48000))[24000..]) / std::f32::consts::FRAC_1_SQRT_2;
        assert!((20.0 * g.log10() - 6.0).abs() < 0.05);
    }

    // TRLC-LINKS: REQ-SND-001
    #[test]
    fn delay_and_reverb_basics() {
        // a delay with zero depth is an integer delay
        let s = ModDelaySpec {
            len: 64,
            base: 10.0,
            depth: 0.0,
            fb: 0.0,
            dry: 0.0,
            wet: 1.0,
        };
        let mut d = ModDelay::new(s, Lfo::new(1.0, FS));
        let mut x = vec![0.0; 40];
        x[0] = 1.0;
        let y = d.process(&x);
        assert_eq!(y[10], 1.0);
        assert_eq!(y.iter().filter(|v| **v != 0.0).count(), 1);
        // LFO stays on the unit circle
        let mut l = Lfo::new(3.0, FS);
        for _ in 0..48000 {
            l.step();
        }
        assert!((l.c * l.c + l.s * l.s - 1.0).abs() < 1e-3);
        // FDN energy decays (t60 0.5 s: -60 dB after 0.5 s, check < -40 dB after 1 s)
        let mut f = Fdn::new(0.5, FS, 0.2);
        f.dry = 0.0;
        let mut x = vec![0.0; 72000];
        x[0] = 1.0;
        let y = f.process(&x);
        let e1 = rms(&y[2000..6000]);
        let e2 = rms(&y[50000..54000]);
        assert!(e2 < e1 * 0.01, "{} {}", e1, e2);
        // Hadamard is orthogonal
        let mut v = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0];
        let n0: f32 = v.iter().map(|x| x * x).sum();
        hadamard8(&mut v);
        let n1: f32 = v.iter().map(|x| x * x).sum();
        assert!((n0 - n1).abs() < 1e-3);
        let mut p = Plate::new(FS);
        p.dry = 0.0;
        let mut x = vec![0.0; 96000];
        x[0] = 1.0;
        let y = p.process(&x);
        assert!(y.iter().all(|v| v.is_finite()));
        assert!(rms(&y[90000..]) < rms(&y[5000..20000]));
    }

    // TRLC-LINKS: REQ-SND-101, REQ-SND-123, REQ-SND-124
    // TRLC-LINKS: REQ-SND-001
    #[test]
    fn dynamics_and_math() {
        for i in 1..2000 {
            let x = i as f32 * 0.01;
            assert!((log2_dsp(x) - x.log2()).abs() < 2e-4, "log2 {}", x);
        }
        for i in -400..400 {
            let x = i as f32 * 0.05;
            assert!((exp2_dsp(x) / x.exp2() - 1.0).abs() < 2e-4, "exp2 {}", x);
        }
        // compressor: a loud tone is reduced by about (L - T)(1 - 1/R) - makeup
        let mut c = Compressor::new(FS);
        let x: Vec<f32> = tone(500.0, 48000);
        let y = c.process(&x);
        let g = 20.0 * (rms(&y[30000..]) / rms(&x[30000..])).log10();
        // peak level 0 dB: reduction (0 - -20) * 0.75 = 15 dB, + 6 makeup = -9 dB
        assert!((g + 9.0).abs() < 1.0, "gain {}", g);
        // gate closes on silence
        let mut gt = Gate::new(FS);
        let mut x = tone(200.0, 4800);
        x.extend(vec![0.0; 9600]);
        let y = gt.process(&x);
        assert!(rms(&y[2000..4000]) > 0.5);
        assert!(y[14000..].iter().all(|v| *v == 0.0));
    }

    // TRLC-LINKS: REQ-SND-120, REQ-SND-121, REQ-SND-122
    // TRLC-LINKS: REQ-SND-001
    #[test]
    fn oscillators_and_drums() {
        let mut o = Osc::new(440.0, FS, false);
        let y = o.process(&vec![1.0; 4800]);
        assert!(y.iter().all(|v| v.abs() <= 1.05));
        let mean: f32 = y.iter().sum::<f32>() / y.len() as f32;
        assert!(mean.abs() < 0.02);
        let mut sq = Osc::new(1000.0, FS, true);
        let y = sq.process(&vec![1.0; 4800]);
        assert!(y.iter().all(|v| v.abs() <= 1.1));
        let mut e = Adsr::new(AdsrMs::new([5.0, 50.0, 0.5, 100.0]), 9600, FS);
        let y = e.process(&vec![1.0; 48000]);
        assert!(y.iter().cloned().fold(0f32, f32::max) == 1.0);
        assert!((y[9000] - 0.5).abs() < 0.02);
        assert!(y[47999] < 0.01);
        for mut d in [
            Box::new(Kick::new(FS)) as Box<dyn Block>,
            Box::new(Snare::new(FS)),
            Box::new(Hat::new(FS)),
        ] {
            let y = d.process(&vec![1.0; 48000]);
            assert!(y.iter().all(|v| v.is_finite() && v.abs() < 2.0));
            assert!(rms(&y[..2400]) > 10.0 * rms(&y[40000..]));
        }
    }
}

// --------------------------------------------------------------- more drums, sample player

impl Kick {
    /// Tom: the kick voice tuned higher with a gentler pitch drop and a longer decay.
    // TRLC-LINKS: REQ-SND-001
    pub fn tom(freq: f32, fs: f32) -> Kick {
        let mut k = Kick::new(fs);
        k.w = 2.0 * PI * freq * 1.6 / fs;
        k.w_end = 2.0 * PI * freq / fs;
        k.kw = 1.0 - (-1.0 / (0.05 * fs)).exp();
        k.ka = (-1.0 / (0.35 * fs)).exp();
        k.click = 0.15;
        k
    }
}

impl Snare {
    /// Percussion (woodblock / cowbell-like): two inharmonic modes, little noise, short.
    // TRLC-LINKS: REQ-SND-001
    pub fn perc(f1: f32, f2: f32, fs: f32) -> Snare {
        let mut s = Snare::new(fs);
        s.m = [Lfo::new(f1, fs), Lfo::new(f2, fs)];
        s.am = 0.7;
        s.km = (-1.0 / (0.04 * fs)).exp();
        s.an = 0.05;
        s.kn = (-1.0 / (0.01 * fs)).exp();
        s
    }
}

/// Hand clap: LFSR noise through a band-pass SVF; `bursts` retriggers `period` samples apart
/// with a fast decay, then a slow tail.
#[derive(Clone)]
pub struct Clap {
    pub bp: Svf,
    pub noise: Noise,
    pub amp: f32,
    pub kf: f32,
    pub ks: f32,
    pub cnt: i32,
    pub bursts: i32,
    pub period: i32,
}

impl Clap {
    // TRLC-LINKS: REQ-SND-001
    pub fn new(fs: f32) -> Clap {
        Clap {
            bp: Svf::bandpass(1200.0, 1.5, fs),
            noise: Noise(0x0C1A_9001),
            amp: 0.0,
            kf: (-1.0 / (0.004 * fs)).exp(),
            ks: (-1.0 / (0.12 * fs)).exp(),
            cnt: 0,
            bursts: 4,
            period: (0.011 * fs) as i32,
        }
    }
}

impl Block for Clap {
    // TRLC-LINKS: REQ-SND-001
    fn process(&mut self, x: &[f32]) -> Vec<f32> {
        x.iter()
            .map(|&a| {
                if self.bursts > 0 {
                    if self.cnt == 0 {
                        self.amp = 1.0;
                        self.bursts -= 1;
                        self.cnt = self.period;
                    }
                    self.cnt -= 1;
                }
                let n = self.bp.process(&[self.noise.step()])[0];
                let y = self.amp * n;
                self.amp *= if self.bursts > 0 { self.kf } else { self.ks };
                a * y
            })
            .collect()
    }
}

/// One sample-player voice over 16-bit mono data (a guard sample after the end).
#[derive(Clone, Debug)]
pub struct SampleVoice {
    pub pos: f32,
    pub rate: f32,
    /// First sample index of the voice's sample in the shared data.
    pub base: usize,
    pub end: f32,
    /// `end - loop_start` when looping, 0 for one-shot.
    pub loop_len: f32,
    pub gl: f32,
    pub gr: f32,
    pub active: bool,
}

impl SampleVoice {
    /// One block of the voice from `data` added into `out` (left, right) with its pan gains.
    // TRLC-LINKS: REQ-SND-001
    fn render(&mut self, data: &[i16], out: (&mut [f32], &mut [f32])) {
        let (l, r) = out;
        for s in 0..l.len() {
            let act = if self.active { 1.0 } else { 0.0 };
            let i = self.pos as i32 as usize;
            let fr = self.pos - i as f32;
            let a = data[self.base + i] as f32 * (1.0 / 32768.0);
            let b = data[self.base + i + 1] as f32 * (1.0 / 32768.0);
            let y = (a + fr * (b - a)) * act;
            l[s] += self.gl * y;
            r[s] += self.gr * y;
            self.pos += self.rate;
            if self.pos >= self.end {
                self.wrap();
            }
        }
    }

    /// At the end: back by the loop length, or stop (a one-shot).
    // TRLC-LINKS: REQ-SND-001
    fn wrap(&mut self) {
        if self.loop_len > 0.0 {
            self.pos -= self.loop_len;
        } else {
            self.active = false;
            self.rate = 0.0;
            self.pos = self.end - 1.0;
        }
    }
}

#[derive(Clone, Debug)]
pub struct Sampler {
    pub data: Vec<i16>,
    pub v: Vec<SampleVoice>,
}

impl Sampler {
    // TRLC-LINKS: REQ-SND-001
    pub fn block(&mut self, n: usize) -> (Vec<f32>, Vec<f32>) {
        let mut l = vec![0f32; n];
        let mut r = vec![0f32; n];
        for v in self.v.iter_mut() {
            v.render(&self.data, (&mut l, &mut r));
        }
        (l, r)
    }

    /// Test content: a decaying tone sample (ours) played by `voices` voices at different
    /// rates, half of them looping.
    // TRLC-LINKS: REQ-SND-032
    pub fn demo(voices: usize, fs: f32) -> Sampler {
        let len = 6000usize;
        let mut data: Vec<i16> = (0..len)
            .map(|i| {
                let t = i as f32 / fs;
                (20000.0 * (-(t * 8.0)).exp() * (2.0 * PI * 330.0 * t).sin()) as i16
            })
            .collect();
        data.push(data[len - 1]);
        Sampler {
            data,
            v: (0..voices)
                .map(|i| SampleVoice {
                    pos: 0.0,
                    rate: 0.5 + 0.25 * i as f32,
                    base: 0,
                    end: (len - 1) as f32,
                    loop_len: if i % 2 == 0 { 2000.0 } else { 0.0 },
                    gl: 0.5,
                    gr: 0.3 + 0.05 * i as f32,
                    active: true,
                })
                .collect(),
        }
    }
}

// ------------------------------------------------------------------------------- bass

/// Sub-octave (analog-style): a flip-flop toggles at every rising zero crossing of the
/// low-passed input; the input times the flip-flop is low-passed and mixed in.
#[derive(Clone)]
pub struct Octaver {
    pub det: f32,
    pub k1: f32,
    pub prev: f32,
    pub ff: f32,
    pub lp: f32,
    pub k2: f32,
    pub dry: f32,
    pub sub: f32,
}

impl Octaver {
    // TRLC-LINKS: REQ-SND-001
    pub fn new(fs: f32) -> Octaver {
        let k = |f: f32| 1.0 - (-2.0 * PI * f / fs).exp();
        Octaver {
            det: 0.0,
            k1: k(300.0),
            prev: 0.0,
            ff: 1.0,
            lp: 0.0,
            k2: k(800.0),
            dry: 0.7,
            sub: 1.0,
        }
    }
}

impl Block for Octaver {
    // TRLC-LINKS: REQ-SND-001
    fn process(&mut self, x: &[f32]) -> Vec<f32> {
        x.iter()
            .map(|&v| {
                self.det += self.k1 * (v - self.det);
                if self.prev <= 0.0 && self.det > 0.0 {
                    self.ff = -self.ff;
                }
                self.prev = self.det;
                let s = self.ff * v;
                self.lp += self.k2 * (s - self.lp);
                self.dry * v + self.sub * self.lp
            })
            .collect()
    }
}

/// Envelope filter (auto-wah): SVF band-pass whose `g = tan(pi f/fs)` follows the input
/// envelope, `g = clamp(g0 + depth * env, g0, gmax)`, coefficients recomputed per sample.
#[derive(Clone)]
pub struct EnvFilter {
    pub env: Env,
    pub g0: f32,
    pub depth: f32,
    pub gmax: f32,
    pub k: f32,
    pub gain: f32,
    pub ic1: f32,
    pub ic2: f32,
}

impl EnvFilter {
    // TRLC-LINKS: REQ-SND-001
    pub fn new(fs: f32) -> EnvFilter {
        EnvFilter {
            env: Env::new(2.0, 120.0, fs),
            g0: (PI * 200.0 / fs).tan(),
            depth: 0.6,
            gmax: (PI * 3000.0 / fs).tan(),
            k: 0.4,
            gain: 1.5,
            ic1: 0.0,
            ic2: 0.0,
        }
    }
}

impl Block for EnvFilter {
    // TRLC-LINKS: REQ-SND-001
    fn process(&mut self, x: &[f32]) -> Vec<f32> {
        x.iter()
            .map(|&v0| {
                let e = self.env.step(v0);
                let g = (self.g0 + self.depth * e).min(self.gmax);
                let a1 = 1.0 / (1.0 + g * (g + self.k));
                let a2 = g * a1;
                let a3 = g * a2;
                let v3 = v0 - self.ic2;
                let v1 = a1 * self.ic1 + a2 * v3;
                let v2 = self.ic2 + a2 * self.ic1 + a3 * v3;
                self.ic1 = 2.0 * v1 - self.ic1;
                self.ic2 = 2.0 * v2 - self.ic2;
                self.gain * v1
            })
            .collect()
    }
}
