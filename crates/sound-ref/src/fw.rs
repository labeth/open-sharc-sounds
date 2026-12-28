// ENGMODEL-OWNER-UNIT: FU-SND-REF
//! Mirrors of the firmware engine's blocks (open-helixlt-firmware `dsp/blocks/octaver.c`,
//! `envfilter.c`, helpers from `dsp/lib/filt.c` and `dmath.c`, GPL-3.0-or-later, same project),
//! operation for operation in C evaluation order, so that the SHARC kernels in sound-dsp can
//! replace the engine's C loops on the same state structures. Parameter semantics are the
//! engine's (dsp/proto/blocks.toml).
//!
//! Semantics follow open-helixlt-firmware dsp/blocks/octaver.c, dsp/blocks/envfilter.c,
//! dsp/lib/filt.c and dsp/lib/dmath.c; arithmetic is IEEE 754 binary32 with
//! round-to-nearest, evaluated in the C source's order (C11 5.1.2.3, no contraction).
//! Algorithms: the RBJ biquad cookbook (W3C Audio EQ Cookbook) for the tone filters, the
//! firmware's own polynomial approximations for dm_exp2 / dm_sin / dm_tan; the costs of the
//! matching kernels are in docs/budgets.md "Firmware engine blocks".

// The constants are the C source's literals, digit for digit.
#![allow(clippy::excessive_precision, clippy::approx_constant)]

pub const DM_PI: f32 = 3.141_592_7;
pub const DM_2PI: f32 = 6.283_185_5;
pub const FS: f32 = 48000.0;

// TRLC-LINKS: REQ-SND-103
pub fn dm_ifloor(x: f32) -> i32 {
    let mut i = x as i32;
    if (i as f32) > x {
        i -= 1;
    }
    i
}

// TRLC-LINKS: REQ-SND-103
pub fn dm_exp2(x: f32) -> f32 {
    if x < -126.0 {
        return 0.0;
    }
    let x = if x > 127.0 { 127.0 } else { x };
    let i = dm_ifloor(x);
    let f = x - i as f32;
    let p = 1.0
        + f * (0.693_147_2
            + f * (0.240_226_5
                + f * (0.055_504_11
                    + f * (0.009_618_129 + f * (0.001_333_355_8 + f * 0.000_154_035_3)))));
    p * f32::from_bits(((i + 127) as u32) << 23)
}

// TRLC-LINKS: REQ-SND-103
pub fn dm_exp(x: f32) -> f32 {
    dm_exp2(x * 1.442_695)
}

// TRLC-LINKS: REQ-SND-103
pub fn dm_db2lin(db: f32) -> f32 {
    dm_exp2(db * 0.166_096_4)
}

// TRLC-LINKS: REQ-SND-103
pub fn dm_sin(x: f32) -> f32 {
    let k = dm_ifloor(x * 0.159_154_94 + 0.5) as f32;
    let mut x = x - k * DM_2PI;
    if x > 1.57079633 {
        x = DM_PI - x;
    } else if x < -1.57079633 {
        x = -DM_PI - x;
    }
    let x2 = x * x;
    x * (1.0
        + x2 * (-0.166_666_67
            + x2 * (0.008_333_334
                + x2 * (-0.000_198_412_7 + x2 * (2.755_731_9e-6 + x2 * -2.505_210_8e-8)))))
}

// TRLC-LINKS: REQ-SND-103
pub fn dm_cos(x: f32) -> f32 {
    dm_sin(x + 1.57079633)
}

// TRLC-LINKS: REQ-SND-103
pub fn dm_tan(x: f32) -> f32 {
    let mut c = dm_cos(x);
    if c.abs() < 1e-9 {
        c = 1e-9;
    }
    crate::recip::div(dm_sin(x), c)
}

// TRLC-LINKS: REQ-SND-103
pub fn dm_tc(ms: f32, rate: f32) -> f32 {
    if ms <= 0.0 {
        return 1.0;
    }
    1.0 - dm_exp(-1000.0 / (ms * rate))
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Biquad {
    pub b0: f32,
    pub b1: f32,
    pub b2: f32,
    pub a1: f32,
    pub a2: f32,
    pub z1: f32,
    pub z2: f32,
}

impl Biquad {
    /// `bq_design(BQ_LP, hz, q, 0, fs)`.
    // TRLC-LINKS: REQ-SND-103
    pub fn lowpass(hz: f32, q: f32, fs: f32) -> Biquad {
        let hz = hz.clamp(5.0, 0.49 * fs);
        let q = q.max(0.05);
        let w0 = DM_2PI * hz / fs;
        let cw = dm_cos(w0);
        let sw = dm_sin(w0);
        let alpha = sw / (2.0 * q);
        let b1 = 1.0 - cw;
        let b0 = b1 * 0.5;
        let a0 = 1.0 + alpha;
        Biquad {
            b0: b0 / a0,
            b1: b1 / a0,
            b2: b0 / a0,
            a1: -2.0 * cw / a0,
            a2: (1.0 - alpha) / a0,
            z1: 0.0,
            z2: 0.0,
        }
    }
    // TRLC-LINKS: REQ-SND-103
    pub fn tick(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Envf {
    pub att: f32,
    pub rel: f32,
    pub y: f32,
}

impl Envf {
    // TRLC-LINKS: REQ-SND-103
    pub fn new(att_ms: f32, rel_ms: f32, fs: f32) -> Envf {
        Envf {
            att: dm_tc(att_ms, fs),
            rel: dm_tc(rel_ms, fs),
            y: 0.0,
        }
    }
    // TRLC-LINKS: REQ-SND-103
    pub fn tick(&mut self, x: f32) -> f32 {
        let a = x.abs();
        self.y += (if a > self.y { self.att } else { self.rel }) * (a - self.y);
        self.y
    }
}

/// The engine's octaver state (`oct_st`, field order as in octaver.c).
#[derive(Clone, Debug, Default)]
pub struct Octaver {
    pub track: Biquad,
    pub tone: Biquad,
    pub env: Envf,
    pub tenv: Envf,
    pub dc_r: f32,
    pub dc_x1: f32,
    pub dc_y1: f32,
    pub hi: u32,
    pub ff1: u32,
    pub ff2: u32,
    pub dry: f32,
    pub sub1: f32,
    pub sub2: f32,
    pub up: f32,
}

impl Octaver {
    /// Parameters as blocks.toml: dry, oct_down, oct_down2, oct_up, tone Hz, track Hz.
    // TRLC-LINKS: REQ-SND-103
    pub fn new(p: [f32; 6]) -> Octaver {
        Octaver {
            track: Biquad::lowpass(p[5], 0.707_1, FS),
            tone: Biquad::lowpass(p[4], 0.707_1, FS),
            env: Envf::new(2.0, 80.0, FS),
            tenv: Envf::new(1.0, 30.0, FS),
            dc_r: 1.0 - DM_2PI * 20.0 / FS,
            dry: p[0],
            sub1: p[1],
            sub2: p[2],
            up: p[3],
            ..Default::default()
        }
    }
    // TRLC-LINKS: REQ-SND-103
    pub fn process(&mut self, x: &[f32]) -> Vec<f32> {
        let out = x.iter().map(|&x| self.tick(x)).collect();
        for z in [
            &mut self.tone.z1,
            &mut self.tone.z2,
            &mut self.track.z1,
            &mut self.track.z2,
        ] {
            if z.abs() < 1e-20 {
                *z = 0.0;
            }
        }
        out
    }

    // TRLC-LINKS: REQ-SND-103
    fn tick(&mut self, x: f32) -> f32 {
        let e = self.env.tick(x);
        let xt = self.track.tick(x);
        let te = self.tenv.tick(xt);
        let hyst = 0.1 * te + 1e-5;
        self.flip(xt, hyst);
        let a = xt.abs();
        let dc = a - self.dc_x1 + self.dc_r * self.dc_y1;
        self.dc_x1 = a;
        self.dc_y1 = dc;
        let s1 = if self.ff1 != 0 { e } else { -e };
        let s2 = if self.ff2 != 0 { e } else { -e };
        let v = self.sub1 * s1 + self.sub2 * s2 + self.up * 2.0 * dc;
        self.dry * x + self.tone.tick(v)
    }

    /// The flip-flops: the first toggles at every rising crossing of `hyst` by the tracked
    /// signal `xt` (re-armed below `-hyst`), the second at every rising edge of the first.
    // TRLC-LINKS: REQ-SND-103
    fn flip(&mut self, xt: f32, hyst: f32) {
        if self.hi == 0 && xt > hyst {
            self.hi = 1;
            self.ff1 ^= 1;
            if self.ff1 != 0 {
                self.ff2 ^= 1;
            }
        } else if self.hi != 0 && xt < -hyst {
            self.hi = 0;
        }
    }
}

/// The engine's envelope filter state (`ef_st`).
#[derive(Clone, Debug, Default)]
pub struct EnvFilter {
    pub g: f32,
    pub k: f32,
    pub a1: f32,
    pub a2: f32,
    pub a3: f32,
    pub ic1: f32,
    pub ic2: f32,
    pub env: Envf,
    pub gain: f32,
    pub base: f32,
    pub range: f32,
    pub q: f32,
    pub mix: f32,
    pub att: f32,
    pub rel: f32,
    pub mode: u32,
    pub down: u32,
    pub last_hz: f32,
}

impl EnvFilter {
    /// Parameters as blocks.toml: sensitivity, base Hz, range octaves, q, mode, direction,
    /// attack ms, release ms, mix.
    // TRLC-LINKS: REQ-SND-103
    pub fn new(p: [f32; 9]) -> EnvFilter {
        EnvFilter {
            env: Envf::new(p[6], p[7], FS),
            gain: dm_db2lin(p[0] * 40.0),
            base: p[1],
            range: p[2],
            q: p[3],
            mode: p[4] as u32,
            down: p[5] as u32,
            att: p[6],
            rel: p[7],
            mix: p[8],
            ..Default::default()
        }
    }
    // TRLC-LINKS: REQ-SND-103
    fn design(&mut self, hz: f32) {
        let hz = hz.clamp(5.0, 0.45 * FS);
        let q = self.q.max(0.5);
        self.g = dm_tan(crate::recip::div(DM_PI * hz, FS));
        self.k = crate::recip::div(1.0, q);
        self.a1 = crate::recip::div(1.0, 1.0 + self.g * (self.g + self.k));
        self.a2 = self.g * self.a1;
        self.a3 = self.g * self.a2;
    }
    // TRLC-LINKS: REQ-SND-103
    pub fn process(&mut self, x: &[f32]) -> Vec<f32> {
        let m = self.mix.clamp(0.0, 1.0);
        let dry = if m < 0.5 { 1.0 } else { 2.0 * (1.0 - m) };
        let wet = if m > 0.5 { 1.0 } else { 2.0 * m };
        let mut out = vec![0f32; x.len()];
        for (xc, oc) in x.chunks(8).zip(out.chunks_mut(8)) {
            self.control(xc);
            self.filter(xc, oc, (dry, wet));
        }
        out
    }

    /// Control rate (every 8 samples): the envelope over `xc`, then the filter's cutoff.
    // TRLC-LINKS: REQ-SND-103
    fn control(&mut self, xc: &[f32]) {
        for &v in xc {
            self.env.tick(v);
        }
        let c = (self.gain * self.env.y).min(1.0);
        let r = if self.down != 0 {
            -self.range
        } else {
            self.range
        };
        let hz = self.base * dm_exp2(r * c);
        self.last_hz = hz;
        self.design(hz);
    }

    /// The SVF over `xc` into `oc`, mixed `(dry, wet)`.
    // TRLC-LINKS: REQ-SND-103
    fn filter(&mut self, xc: &[f32], oc: &mut [f32], (dry, wet): (f32, f32)) {
        for (&v, o) in xc.iter().zip(oc.iter_mut()) {
            let v3 = v - self.ic2;
            let v1 = self.a1 * self.ic1 + self.a2 * v3;
            let v2 = self.ic2 + self.a2 * self.ic1 + self.a3 * v3;
            self.ic1 = 2.0 * v1 - self.ic1;
            self.ic2 = 2.0 * v2 - self.ic2;
            let hp = v - self.k * v1 - v2;
            let y = match self.mode {
                0 => v2,
                1 => v1,
                _ => hp,
            };
            *o = dry * v + wet * y;
        }
    }
}
