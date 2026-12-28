// ENGMODEL-OWNER-UNIT: FU-SND-REF
//! Mirror of the firmware engine's drum voices (open-helixlt-firmware `dsp/blocks/drums.c`
//! `trigger` / `render`, the kernels of `dsp/lib/drm_kern.c` in their C order, `bq_design` of
//! `dsp/lib/filt.c`; GPL-3.0-or-later, same project), so that drum-kit samples
//! can be rendered exactly as the engine's `drums` block plays a hit (block type 50,
//! dsp/proto/blocks.toml). Arithmetic is IEEE 754 binary32 in C evaluation order. The
//! one-shots are the mono voice output before the pan stage. tests/fw_drums.rs compiles the
//! pinned firmware sources (tests/data/fw-drums) as the host build and compares every voice
//! bit for bit, for the default settings and every factory kit.

// The constants are the C source's literals, digit for digit.
#![allow(clippy::excessive_precision)]

use crate::fw::{dm_cos, dm_db2lin, dm_exp, dm_exp2, dm_sin, Biquad, DM_2PI, FS};

pub const V_KICK: usize = 0;
pub const V_SNARE: usize = 1;
pub const V_CHH: usize = 2;
pub const V_OHH: usize = 3;
pub const V_TOML: usize = 4;
pub const V_TOMH: usize = 5;
pub const V_CLAP: usize = 6;
pub const V_PERC: usize = 7;
/// Voice names, in the block's order.
pub const VOICE_NAMES: [&str; 8] = [
    "kick",
    "snare",
    "hat_closed",
    "hat_open",
    "tom_lo",
    "tom_hi",
    "clap",
    "perc",
];

const BASE_HZ: [f32; 8] = [52.0, 185.0, 1.0, 1.0, 98.0, 165.0, 1100.0, 1700.0];
const BASE_TAU: [f32; 8] = [0.32, 0.07, 0.035, 0.30, 0.30, 0.26, 0.12, 0.018];
const METAL: [f32; 6] = [1.0, 1.4827, 1.8003, 2.5463, 2.6304, 3.8971];

/// `bq_design` kinds used by the drums.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum BqKind {
    Hp,
    Bp,
}

/// `bq_design(kind, hz, q, 0 dB, FS)` as in filt.c (normalised by the reciprocal of a0), at
/// the engine rate [`FS`].
// TRLC-LINKS: REQ-SND-103
pub fn bq_design(kind: BqKind, hz: f32, q: f32) -> Biquad {
    let fs = FS;
    let mut hz = hz;
    if hz < 5.0 {
        hz = 5.0;
    }
    if hz > 0.49 * fs {
        hz = 0.49 * fs;
    }
    let q = if q < 0.05 { 0.05 } else { q };
    let w0 = DM_2PI * hz / fs;
    let cw = dm_cos(w0);
    let sw = dm_sin(w0);
    let alpha = sw / (2.0 * q);
    let (b0, b1, b2, a0, a1, a2) = match kind {
        BqKind::Hp => {
            let b1 = -(1.0 + cw);
            let b0 = (1.0 + cw) * 0.5;
            (b0, b1, b0, 1.0 + alpha, -2.0 * cw, 1.0 - alpha)
        }
        BqKind::Bp => (alpha, 0.0, -alpha, 1.0 + alpha, -2.0 * cw, 1.0 - alpha),
    };
    let r = 1.0 / a0;
    Biquad {
        b0: b0 * r,
        b1: b1 * r,
        b2: b2 * r,
        a1: a1 * r,
        a2: a2 * r,
        z1: 0.0,
        z2: 0.0,
    }
}

// TRLC-LINKS: REQ-SND-103
fn fac(tau_s: f32) -> f32 {
    dm_exp(-1.0 / (tau_s * FS))
}

#[derive(Clone, Default)]
pub struct Voice {
    pub active: bool,
    pub amp: f32,
    pub adec: f32,
    pub nenv: f32,
    pub ndec: f32,
    pub penv: f32,
    pub pdec: f32,
    pub ph: [f32; 6],
    pub inc: [f32; 6],
    pub bend: f32,
    pub gain: f32,
    pub bq: Biquad,
    pub t: u32,
    pub mode: u32,
}

/// One hit: voice index, velocity, mode (the perc voice: 0 rim, 1 bell).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    pub voice: usize,
    pub vel: f32,
    pub mode: u32,
}

/// The drum engine's voices with the block's per-voice parameters (level dB, tune semitones,
/// decay factor, pan; only tune and decay shape a one-shot).
#[derive(Clone)]
pub struct Drums {
    pub v: Vec<Voice>,
    pub tune: [f32; 8],
    pub decay: [f32; 8],
    pub rng: u32,
}

/// A hit's pitch and decay: base increment `f` (cycles per sample), tune factor, decay factor.
struct Pitch {
    f: f32,
    tune: f32,
    dec: f32,
}

/// `trigger`'s per-voice set-up, in voice order.
const TRIGGER: [fn(&mut Voice, &Pitch); 8] = [
    trigger_kick,
    trigger_snare,
    trigger_hat,
    trigger_hat,
    trigger_tom,
    trigger_tom,
    trigger_clap,
    trigger_perc,
];

/// `render`'s per-voice kernels, in voice order.
const RENDER: [fn(&mut Voice, &mut u32, &mut Bufs); 8] = [
    render_kick,
    render_snare,
    render_hat,
    render_hat,
    render_tom,
    render_tom,
    render_clap,
    render_perc,
];

impl Drums {
    // TRLC-LINKS: REQ-SND-103
    pub fn new(tune: [f32; 8], decay: [f32; 8]) -> Drums {
        Drums {
            v: vec![Voice::default(); 8],
            tune,
            decay,
            rng: 0x2545_F491,
        }
    }

    /// `trigger(d, v, vel, tune_off, mode)`.
    // ENGMODEL-LINKS: SM-SND-REF-DRUM-VOICE, STATE-SND-REF-DRUM-SOUNDING, EVT-SND-REF-DRUM-HIT, EVT-SND-REF-CLAP-HIT
    // ENGMODEL-LINKS: TR-SND-REF-DRUM-HIT, TR-SND-REF-DRUM-CLAP-HIT, TR-SND-REF-DRUM-RETRIGGER, TR-SND-REF-DRUM-CLAP-RETRIGGER
    // TRLC-LINKS: REQ-SND-103, REQ-SND-125
    pub fn trigger(&mut self, hit: Hit, tune_off: f32) {
        let v = hit.voice;
        let tune = dm_exp2((self.tune[v] + tune_off) * 0.083_333_336);
        let dec = self.decay[v];
        let f = BASE_HZ[v] * tune / FS;
        let x = &mut self.v[v];
        x.active = true;
        x.t = 0;
        x.gain = hit.vel;
        x.amp = 1.0;
        x.adec = fac(BASE_TAU[v] * dec);
        x.mode = hit.mode;
        TRIGGER[v](x, &Pitch { f, tune, dec });
        x.bq.z1 = 0.0;
        x.bq.z2 = 0.0;
    }

    /// `render` of voice `v` for `n` samples: the mono voice output (tA) before panning.
    // ENGMODEL-LINKS: SM-SND-REF-DRUM-VOICE, STATE-SND-REF-DRUM-IDLE, TR-SND-REF-DRUM-BLOCK, TR-SND-REF-DRUM-END
    // ENGMODEL-LINKS: EVT-SND-REF-DRUM-BLOCK, EVT-SND-REF-DRUM-DECAYED
    // TRLC-LINKS: REQ-SND-103, REQ-SND-126, REQ-SND-127
    pub fn render(&mut self, v: usize, n: usize) -> Vec<f32> {
        if !self.v[v].active || n == 0 {
            return vec![0f32; n];
        }
        let mut b = Bufs {
            ta: vec![0f32; n],
            tb: vec![0f32; n],
        };
        let x = &mut self.v[v];
        RENDER[v](x, &mut self.rng, &mut b);
        x.t += n as u32;
        if x.amp < 3e-5 && (v != V_CLAP || x.t >= 1296) {
            x.active = false;
        }
        b.ta
    }

    /// One hit, rendered in engine blocks of 32 until the voice ends (or `max` samples);
    /// trailing silence removed.
    // TRLC-LINKS: REQ-SND-103, REQ-SND-105
    pub fn one_shot(&mut self, hit: Hit, max: usize) -> Vec<f32> {
        let v = hit.voice;
        self.trigger(hit, 0.0);
        let mut y = Vec::new();
        while self.v[v].active && y.len() < max {
            y.extend(self.render(v, 32));
        }
        y.truncate(max);
        y
    }
}

// TRLC-LINKS: REQ-SND-103
fn trigger_kick(x: &mut Voice, p: &Pitch) {
    x.ph[0] = 0.25;
    x.inc[0] = p.f;
    x.penv = 1.0;
    x.pdec = fac(0.028);
    x.bend = 3.2;
    x.nenv = 1.0;
    x.ndec = fac(0.0015);
}

// TRLC-LINKS: REQ-SND-103
fn trigger_snare(x: &mut Voice, p: &Pitch) {
    x.ph[0] = 0.25;
    x.ph[1] = 0.25;
    x.inc[0] = p.f;
    x.inc[1] = p.f * 1.78;
    x.nenv = 1.0;
    x.ndec = fac(0.16 * p.dec);
    x.bq = bq_design(BqKind::Hp, 1400.0, 0.7);
}

// TRLC-LINKS: REQ-SND-103
fn trigger_hat(x: &mut Voice, p: &Pitch) {
    for k in 0..6 {
        x.ph[k] = 0.0;
        x.inc[k] = 400.0 * METAL[k] * p.tune / FS;
    }
    x.bq = bq_design(BqKind::Hp, 7000.0, 0.9);
}

// TRLC-LINKS: REQ-SND-103
fn trigger_tom(x: &mut Voice, p: &Pitch) {
    x.ph[0] = 0.25;
    x.inc[0] = p.f;
    x.penv = 1.0;
    x.pdec = fac(0.09);
    x.bend = 0.6;
    x.nenv = 1.0;
    x.ndec = fac(0.004);
}

// TRLC-LINKS: REQ-SND-103
fn trigger_clap(x: &mut Voice, p: &Pitch) {
    x.nenv = 1.0;
    x.ndec = fac(0.004);
    x.bq = bq_design(BqKind::Bp, 1100.0 * p.tune, 1.4);
}

// TRLC-LINKS: REQ-SND-103
fn trigger_perc(x: &mut Voice, p: &Pitch) {
    if x.mode != 0 {
        x.inc[0] = 540.0 * p.tune / FS;
        x.inc[1] = 800.0 * p.tune / FS;
        x.ph[0] = 0.0;
        x.ph[1] = 0.0;
        x.adec = fac(0.14 * p.dec);
        x.nenv = 1.0;
        x.ndec = fac(0.012);
        x.bq = bq_design(BqKind::Bp, 800.0 * p.tune, 2.5);
    } else {
        x.ph[0] = 0.25;
        x.inc[0] = p.f;
        x.nenv = 1.0;
        x.ndec = fac(0.004);
        x.bq = bq_design(BqKind::Bp, 2500.0 * p.tune, 1.0);
    }
    x.bq.z1 = 0.0;
    x.bq.z2 = 0.0;
}

/// The end of the clap burst that sample `t` (< 1296) of the hit is in.
// TRLC-LINKS: REQ-SND-103
fn burst_end(t: u32) -> u32 {
    if t < 432 {
        432
    } else if t < 864 {
        864
    } else {
        1296
    }
}

/// `render`'s two scratch buffers: the voice output (tA) and the noise / squares (tB).
struct Bufs {
    ta: Vec<f32>,
    tb: Vec<f32>,
}

// TRLC-LINKS: REQ-SND-103
fn render_kick(x: &mut Voice, rng: &mut u32, b: &mut Bufs) {
    x.osc(0, &mut b.ta, 1.0);
    x.nenv = k_noise(rng, &mut b.ta, x.noise_env(0.35));
}

// TRLC-LINKS: REQ-SND-103
fn render_snare(x: &mut Voice, rng: &mut u32, b: &mut Bufs) {
    let a0 = x.amp;
    x.osc(0, &mut b.ta, 0.6);
    x.amp = a0;
    x.osc(1, &mut b.ta, 0.35);
    noise_bq(rng, &mut x.bq, &mut b.tb);
    x.nenv = k_env(&b.tb, &mut b.ta, x.noise_env(0.9));
}

// TRLC-LINKS: REQ-SND-103
fn render_hat(x: &mut Voice, _rng: &mut u32, b: &mut Bufs) {
    x.squares(&mut b.tb, 6, 0.25);
    k_bq(&mut x.bq, &mut b.tb);
    x.amp = k_env(&b.tb, &mut b.ta, x.amp_env(1.0));
}

// TRLC-LINKS: REQ-SND-103
fn render_tom(x: &mut Voice, rng: &mut u32, b: &mut Bufs) {
    x.osc(0, &mut b.ta, 1.0);
    x.nenv = k_noise(rng, &mut b.ta, x.noise_env(0.15));
}

/// Three bursts 9 ms (432 samples) apart, then the tail on the main envelope.
// TRLC-LINKS: REQ-SND-103
fn render_clap(x: &mut Voice, rng: &mut u32, b: &mut Bufs) {
    noise_bq(rng, &mut x.bq, &mut b.tb);
    let n = b.ta.len();
    let mut i = 0;
    while i < n {
        i += clap_segment(x, b, i);
    }
}

/// The clap from sample `i` of the block to the next burst boundary (or the block's end);
/// returns the samples rendered.
// TRLC-LINKS: REQ-SND-103
fn clap_segment(x: &mut Voice, b: &mut Bufs, i: usize) -> usize {
    let t = x.t + i as u32;
    let mut m = (b.ta.len() - i) as u32;
    if t == 432 || t == 864 {
        x.nenv = 1.0;
    }
    if t >= 1296 {
        let e = i + m as usize;
        x.amp = k_env(&b.tb[i..e], &mut b.ta[i..e], x.amp_env(1.6));
        return m as usize;
    }
    m = m.min(burst_end(t) - t);
    let e = i + m as usize;
    x.nenv = k_env(&b.tb[i..e], &mut b.ta[i..e], x.noise_env(1.6));
    if t + m == 1296 {
        x.amp = 1.0;
    }
    m as usize
}

// TRLC-LINKS: REQ-SND-103
fn render_perc(x: &mut Voice, rng: &mut u32, b: &mut Bufs) {
    if x.mode != 0 {
        let mut a0 = x.amp;
        x.squares(&mut b.tb, 2, 0.5);
        k_bq(&mut x.bq, &mut b.tb);
        let adec = x.adec;
        a0 = k_env(
            &b.tb,
            &mut b.ta,
            EnvMix {
                env: a0,
                dec: adec,
                gain: 0.6,
            },
        );
        x.nenv = k_env(&b.tb, &mut b.ta, x.noise_env(0.4));
        x.amp = a0;
    } else {
        x.osc(0, &mut b.ta, 0.7);
        noise_bq(rng, &mut x.bq, &mut b.tb);
        x.nenv = k_env(&b.tb, &mut b.ta, x.noise_env(0.8));
    }
}

/// An envelope mixed into a kernel's output: start value, per-sample decay factor, gain.
#[derive(Clone, Copy)]
struct EnvMix {
    env: f32,
    dec: f32,
    gain: f32,
}

impl Voice {
    /// The noise envelope (`nenv`, `ndec`) at `gain`.
    // TRLC-LINKS: REQ-SND-103
    fn noise_env(&self, gain: f32) -> EnvMix {
        EnvMix {
            env: self.nenv,
            dec: self.ndec,
            gain,
        }
    }

    /// The main envelope (`amp`, `adec`) at `gain`.
    // TRLC-LINKS: REQ-SND-103
    fn amp_env(&self, gain: f32) -> EnvMix {
        EnvMix {
            env: self.amp,
            dec: self.adec,
            gain,
        }
    }

    /// `k_osc` / `dk_osc`: oscillator `o` of the voice into `out`.
    // TRLC-LINKS: REQ-SND-103
    fn osc(&mut self, o: usize, out: &mut [f32], gain: f32) {
        let ib = if o == 0 { self.inc[0] * self.bend } else { 0.0 };
        let mut penv = if o == 0 { self.penv } else { 0.0 };
        let (inc, pdec, adec) = (self.inc[o], self.pdec, self.adec);
        let (mut ph, mut amp) = (self.ph[o], self.amp);
        for y in out.iter_mut() {
            let mut f = ib * penv;
            f += inc;
            ph += f;
            if ph >= 1.0 {
                ph -= 1.0;
            }
            penv *= pdec;
            let mut u = ph * 4.0;
            u -= 1.0;
            if u > 1.0 {
                u = 2.0 - u;
            }
            let mut t2 = u * u;
            t2 *= 0.5;
            t2 = 1.5 - t2;
            let mut s = u * t2;
            s *= amp;
            s *= gain;
            *y += s;
            amp *= adec;
        }
        self.ph[o] = ph;
        if o == 0 {
            self.penv = penv;
        }
        self.amp = amp;
    }

    /// `dk_squares`: `k` square oscillators of the voice into `out` (zeroed first by the
    /// caller).
    // TRLC-LINKS: REQ-SND-103
    fn squares(&mut self, out: &mut [f32], k: usize, scale: f32) {
        for o in 0..k {
            self.ph[o] = k_square(out, (self.ph[o], self.inc[o]), scale);
        }
    }
}

/// One square oscillator of `dk_squares` from phase `ph` at increment `inc` added into `out`;
/// returns the phase.
// TRLC-LINKS: REQ-SND-103
fn k_square(out: &mut [f32], (ph, inc): (f32, f32), scale: f32) -> f32 {
    let mut ph = ph;
    for y in out.iter_mut() {
        ph += inc;
        if ph >= 1.0 {
            ph -= 1.0;
        }
        *y += if ph < 0.5 { scale } else { -scale };
    }
    ph
}

/// `dk_noise`: xorshift32 noise, returns the envelope.
// TRLC-LINKS: REQ-SND-103
fn k_noise(rng: &mut u32, out: &mut [f32], e: EnvMix) -> f32 {
    let (mut r, mut env) = (*rng, e.env);
    for y in out.iter_mut() {
        r ^= r << 13;
        r ^= r >> 17;
        r ^= r << 5;
        let mut s = r as i32 as f32;
        s *= 4.65661287e-10;
        s *= env;
        s *= e.gain;
        *y += s;
        env *= e.dec;
    }
    *rng = r;
    env
}

/// `dk_envmix`: out += src * env * gain; returns the envelope.
// TRLC-LINKS: REQ-SND-103
fn k_env(src: &[f32], out: &mut [f32], e: EnvMix) -> f32 {
    let mut env = e.env;
    for (y, &x) in out.iter_mut().zip(src) {
        let mut s = x * env;
        s *= e.gain;
        *y += s;
        env *= e.dec;
    }
    env
}

/// `dk_bq` in place.
// TRLC-LINKS: REQ-SND-103
fn k_bq(f: &mut Biquad, x: &mut [f32]) {
    let (mut z1, mut z2) = (f.z1, f.z2);
    for v in x.iter_mut() {
        let xi = *v;
        let mut y = f.b0 * xi;
        y += z1;
        z1 = f.b1 * xi;
        let t = f.a1 * y;
        z1 -= t;
        z1 += z2;
        z2 = f.b2 * xi;
        let t = f.a2 * y;
        z2 -= t;
        *v = y;
    }
    f.z1 = z1;
    f.z2 = z2;
}

/// `noise_bq`: band-limited noise into `tb` (zeroed), gain 1, no envelope.
// TRLC-LINKS: REQ-SND-103
fn noise_bq(rng: &mut u32, bq: &mut Biquad, tb: &mut [f32]) {
    tb.iter_mut().for_each(|v| *v = 0.0);
    k_noise(
        rng,
        tb,
        EnvMix {
            env: 1.0,
            dec: 1.0,
            gain: 1.0,
        },
    );
    k_bq(bq, tb);
}

/// The block's per-voice gain and pan law (`pan_gains`): left / right gains of a voice.
// TRLC-LINKS: REQ-SND-103
pub fn pan_gains(level_db: f32, pan: f32) -> (f32, f32) {
    let a = (pan + 1.0) * 0.25 * crate::fw::DM_PI;
    let g = dm_db2lin(level_db);
    (g * dm_cos(a), g * dm_sin(a))
}

/// A drum kit: the `drums` block's per-voice parameters (level dB, tune semitones, decay
/// factor, pan) and master level. Generic names (REQ-SND-052).
#[derive(Clone, Debug)]
pub struct KitDef {
    pub id: &'static str,
    pub name: &'static str,
    pub level: [f32; 8],
    pub tune: [f32; 8],
    pub decay: [f32; 8],
    pub pan: [f32; 8],
    pub master_db: f32,
    /// The perc voice's mode for this kit (0 rim, 1 bell).
    pub perc_mode: u32,
}

/// The factory kits.
pub const KITS: &[KitDef] = &[
    KitDef {
        id: "kit-acoustic",
        name: "Acoustic-style kit",
        level: [0.0, 0.0, -5.0, -7.0, -2.0, -2.0, -12.0, -6.0],
        tune: [-3.0, -1.0, -2.0, -2.0, -4.0, -1.0, 0.0, 0.0],
        decay: [1.3, 1.5, 0.9, 1.6, 1.5, 1.4, 1.0, 1.0],
        pan: [0.0, 0.05, 0.25, 0.25, -0.35, 0.3, -0.1, 0.15],
        master_db: 0.0,
        perc_mode: 0,
    },
    KitDef {
        id: "kit-electronic",
        name: "Electronic kit",
        level: [0.0, -2.0, -4.0, -6.0, -3.0, -3.0, -1.0, -5.0],
        tune: [-6.0, 2.0, 4.0, 4.0, 0.0, 3.0, 1.0, 2.0],
        decay: [3.0, 0.8, 0.6, 1.4, 2.0, 1.8, 1.3, 1.2],
        pan: [0.0, 0.0, 0.2, 0.2, -0.3, 0.3, -0.05, 0.1],
        master_db: 0.0,
        perc_mode: 1,
    },
];

/// General MIDI drum notes of the voices (perc: rim 37, bell 56).
pub const GM_NOTES: [u32; 8] = [36, 38, 42, 46, 45, 50, 39, 37];
pub const GM_BELL: u32 = 56;

impl KitDef {
    /// The `drums` block's 35 parameters in its order (blocks.toml type 50): per voice level,
    /// tune, decay, pan; then master dB, pattern 0, sequencer on.
    // ENGMODEL-LINKS: IF-SND-REF-FACTORY-CONTENT, FLOW-SND-REF-FACTORY-CONTENT, DO-SND-REF-DRUM-KIT
    // TRLC-LINKS: REQ-SND-105
    pub fn params(&self) -> Vec<f32> {
        let mut p = Vec::with_capacity(35);
        for v in 0..8 {
            p.extend([self.level[v], self.tune[v], self.decay[v], self.pan[v]]);
        }
        p.extend([self.master_db, 0.0, 1.0]);
        p
    }

    /// The kit's one-shots: (voice name, MIDI note, voice, mode, samples at the voice's
    /// level), each rendered as the block plays a full-velocity hit.
    // ENGMODEL-LINKS: IF-SND-REF-FACTORY-CONTENT, FLOW-SND-REF-FACTORY-CONTENT, DO-SND-REF-DRUM-KIT
    // TRLC-LINKS: REQ-SND-105
    pub fn one_shots(&self) -> Vec<(String, u32, u32, u32, Vec<f32>)> {
        let mut out = Vec::new();
        for v in 0..8 {
            let modes: &[u32] = if v == V_PERC { &[0, 1] } else { &[0] };
            out.extend(modes.iter().map(|&mode| self.one_shot(v, mode)));
        }
        out
    }

    /// The one-shot of voice `v` in `mode` (see [`KitDef::one_shots`]).
    // TRLC-LINKS: REQ-SND-103, REQ-SND-105
    fn one_shot(&self, v: usize, mode: u32) -> (String, u32, u32, u32, Vec<f32>) {
        let mut d = Drums::new(self.tune, self.decay);
        let g = dm_db2lin(self.level[v]);
        let hit = Hit {
            voice: v,
            vel: 1.0,
            mode,
        };
        let y: Vec<f32> = d.one_shot(hit, 48000 * 4).iter().map(|x| x * g).collect();
        let (name, note) = match (v, mode) {
            (V_PERC, 0) => ("rim".to_string(), GM_NOTES[v]),
            (V_PERC, _) => ("bell".to_string(), GM_BELL),
            _ => (VOICE_NAMES[v].to_string(), GM_NOTES[v]),
        };
        (name, note, v as u32, mode, y)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The kits' presets lie in the block's parameter ranges (blocks.toml type 50).
    // TRLC-LINKS: REQ-SND-105
    #[test]
    fn kit_presets_in_block_ranges() {
        for k in KITS {
            let p = k.params();
            assert_eq!(p.len(), 35);
            for v in 0..8 {
                let (l, t, d, pn) = (p[4 * v], p[4 * v + 1], p[4 * v + 2], p[4 * v + 3]);
                assert!((-60.0..=6.0).contains(&l) && (-12.0..=12.0).contains(&t));
                assert!(
                    (0.25..=4.0).contains(&d) && (-1.0..=1.0).contains(&pn),
                    "{} voice {v}",
                    k.name
                );
            }
            assert_eq!(k.one_shots().len(), 9);
        }
    }

    // TRLC-LINKS: REQ-SND-105, REQ-SND-125, REQ-SND-126, REQ-SND-127
    #[test]
    fn every_voice_sounds_and_ends() {
        for v in 0..8 {
            let mut d = Drums::new([0.0; 8], [1.0; 8]);
            let hit = Hit {
                voice: v,
                vel: 1.0,
                mode: 0,
            };
            let y = d.one_shot(hit, 48000 * 4);
            let peak = y.iter().fold(0f32, |m, a| m.max(a.abs()));
            assert!(peak > 0.05, "{} peak {peak}", VOICE_NAMES[v]);
            assert!(y.len() < 48000 * 4, "{} did not end", VOICE_NAMES[v]);
            assert!(y.iter().all(|a| a.is_finite()));
        }
        let mut d = Drums::new([0.0; 8], [1.0; 8]);
        let bell = Hit {
            voice: V_PERC,
            vel: 1.0,
            mode: 1,
        };
        assert!(!d.one_shot(bell, 48000).is_empty());
    }
}
