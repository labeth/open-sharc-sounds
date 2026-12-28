// ENGMODEL-OWNER-UNIT: FU-SND-REF
//! Generated DI ("direct input") performances for training amp models: what a guitar or bass
//! sends into an amp, synthesised by us (no recordings). Strings are Karplus-Strong plucked
//! strings (K. Karplus, A. Strong, "Digital synthesis of plucked-string and drum timbres",
//! Computer Music Journal 7(2), 1983, with the D. Jaffe and J. O. Smith extensions,
//! CMJ 7(2), 1983: fractional delay for tuning and pitch glides, a pluck-position comb and a
//! dynamic-level low-pass on the excitation). The pickup is a position comb plus a resonant
//! low-pass (the pickup's inductance with the cable capacitance) and a level. The sections
//! cover what a capture needs: single notes over the whole range, chords, palm mutes, slides,
//! dynamics from soft to hard (picked, then with the fingers), several pickup tones. See docs/budgets.md "Training material".

use crate::fx::{rbj_lowpass, BiquadCascade, Block};
use crate::rng::Rng;

const FS: f32 = 48000.0;

/// A pickup tone: comb position (fraction of the string), resonance (Hz, Q), output gain.
#[derive(Clone, Copy, Debug)]
pub struct Pickup {
    pub name: &'static str,
    pub position: f32,
    pub res_hz: f32,
    pub res_q: f32,
    pub gain: f32,
}

pub const GUITAR_PICKUPS: [Pickup; 3] = [
    Pickup {
        name: "neck single-coil",
        position: 0.24,
        res_hz: 5200.0,
        res_q: 1.6,
        gain: 0.8,
    },
    Pickup {
        name: "bridge single-coil",
        position: 0.09,
        res_hz: 4300.0,
        res_q: 2.2,
        gain: 0.9,
    },
    Pickup {
        name: "humbucker",
        position: 0.13,
        res_hz: 2600.0,
        res_q: 1.3,
        gain: 1.4,
    },
];

pub const BASS_PICKUPS: [Pickup; 2] = [
    Pickup {
        name: "bass neck",
        position: 0.22,
        res_hz: 3200.0,
        res_q: 1.2,
        gain: 1.0,
    },
    Pickup {
        name: "bass bridge",
        position: 0.11,
        res_hz: 2700.0,
        res_q: 1.8,
        gain: 1.1,
    },
];

/// One plucked string: what [`Player::pluck`] renders into the player's buffer.
struct Pluck {
    /// Fundamental at the start and at the end (slide), Hz; glide time, s.
    f0: f32,
    f1: f32,
    glide: f32,
    /// 0..1 velocity (level and brightness), decay seconds to -60 dB, palm-mute damping.
    vel: f32,
    t60: f32,
    mute: bool,
    len: usize,
}

impl Pluck {
    /// The fundamental `t` seconds after the pluck (exponential glide from `f0` to `f1`).
    // TRLC-LINKS: REQ-SND-109
    fn freq_at(&self, t: f32) -> f32 {
        if self.glide > 0.0 && t < self.glide {
            self.f0 * (self.f1 / self.f0).powf(t / self.glide)
        } else {
            self.f1
        }
    }
}

/// How a string is set in motion.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Exc {
    /// A pick: noise, brighter when harder, scaled by `bright` (bass strings are darker).
    Pick { bright: f32 },
    /// A finger or thumb: a smooth displacement (strong fundamental, few high harmonics).
    Finger,
}

/// The instrument's range and pickups.
struct Style {
    lo: f32,
    pickups: &'static [Pickup],
    semis: f32,
    /// A bass is mostly played low: note positions are weighted towards the bottom.
    low_bias: f32,
    bass: bool,
}

impl Style {
    // TRLC-LINKS: REQ-SND-109
    fn of(inst: Instrument) -> Style {
        let (lo, hi, pickups): (f32, f32, &[Pickup]) = match inst {
            Instrument::Guitar => (82.41, 1318.5, &GUITAR_PICKUPS),
            Instrument::Bass => (41.2, 392.0, &BASS_PICKUPS),
        };
        let bass = inst == Instrument::Bass;
        Style {
            lo,
            pickups,
            semis: 12.0 * (hi / lo).log2(),
            low_bias: if bass { 1.8 } else { 1.0 },
            bass,
        }
    }

    // TRLC-LINKS: REQ-SND-109
    fn note(&self, s: f32) -> f32 {
        self.lo * 2f32.powf(s.floor() / 12.0)
    }

    /// Section 5 is played with the fingers; a bass also elsewhere, half of the notes.
    // TRLC-LINKS: REQ-SND-109
    fn excitation(&self, sec: usize, r: &mut Rng) -> Exc {
        let finger = sec == 5 || (self.bass && r.uniform(1.0) > 0.0);
        if finger {
            Exc::Finger
        } else {
            Exc::Pick {
                bright: if self.bass { 0.45 } else { 1.0 },
            }
        }
    }
}

/// Renders the notes of one section event through one pickup into `buf`.
struct Player<'a> {
    pickup: Pickup,
    ex: Exc,
    r: &'a mut Rng,
    buf: Vec<f32>,
}

impl Player<'_> {
    // TRLC-LINKS: REQ-SND-109
    fn rnd(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * (self.r.uniform(1.0) * 0.5 + 0.5)
    }

    /// The excitation (pick noise or a finger's smooth displacement) of one period, shaped by
    /// the pluck position comb.
    // TRLC-LINKS: REQ-SND-109
    fn excitation(&mut self, p: &Pluck, n0: usize) -> Vec<f32> {
        let r = &mut *self.r;
        let exc: Vec<f32> = match self.ex {
            Exc::Pick { bright } => {
                let b = bright * (0.15 + 0.8 * p.vel);
                let mut lp = 0f32;
                (0..n0)
                    .map(|_| {
                        lp += b * (r.uniform(1.0) - lp);
                        lp
                    })
                    .collect()
            }
            Exc::Finger => (0..n0)
                .map(|i| {
                    let w = (std::f32::consts::PI * i as f32 / n0 as f32).sin();
                    1.5 * w * w * (1.0 + 0.05 * r.uniform(1.0))
                })
                .collect(),
        };
        let m = ((self.pickup.position * n0 as f32) as usize).max(1);
        (0..n0)
            .map(|i| exc[i] - if i >= m { exc[i - m] } else { 0.0 })
            .collect()
    }

    /// One plucked string, rendered into the buffer from sample `t0`.
    // TRLC-LINKS: REQ-SND-109
    fn pluck(&mut self, p: &Pluck, t0: usize) {
        let maxd = (FS / 30.0) as usize;
        let mut line = vec![0f32; maxd + 4];
        let d0 = FS / p.f0;
        let n0 = d0 as usize;
        for (i, e) in self.excitation(p, n0).iter().enumerate() {
            line[i] = e * p.vel;
        }
        // loop gain per period for the decay, extra damping for palm mutes
        let t60 = if p.mute { 0.12 } else { p.t60 };
        let mut w = 0usize; // write index into the ring of length maxd
        let mut y1 = 0f32;
        let damp = if p.mute { 0.35 } else { 0.5 };
        for k in 0..p.len {
            let f = p.freq_at(k as f32 / FS);
            let d = FS / f;
            let g = 10f32.powf(-3.0 / (t60 * f));
            // fractional read d samples back (linear interpolation)
            let rd = w as f32 + maxd as f32 - d;
            let i = rd.floor() as usize;
            let fr = rd - rd.floor();
            let a = line[i % maxd];
            let b = line[(i + 1) % maxd];
            let x = a + fr * (b - a);
            // averaging loss filter (Karplus-Strong), damped further for mutes
            let y = g * ((1.0 - damp) * x + damp * y1);
            y1 = x;
            if k >= n0 {
                line[w] = y;
            } else {
                line[w] += y;
            }
            w = (w + 1) % maxd;
            if t0 + k < self.buf.len() {
                self.buf[t0 + k] += x;
            }
        }
    }

    /// The section's next event; returns the time to the next one (samples).
    // TRLC-LINKS: REQ-SND-109
    fn section(&mut self, st: &Style, sec: usize, ph: f32) -> usize {
        match sec {
            0 => self.single(st),
            1 => self.chord(st),
            2 => self.palm_mute(st),
            3 => self.slide(st),
            _ => self.dynamics(st, ph),
        }
    }

    /// 0: single notes over the whole range.
    // TRLC-LINKS: REQ-SND-109
    fn single(&mut self, st: &Style) -> usize {
        let s = st.semis * self.rnd(0.0, 1.0).powf(st.low_bias);
        let vel = self.rnd(0.3, 1.0);
        let len = (FS * self.rnd(0.4, 1.6)) as usize;
        let p = Pluck {
            f0: st.note(s),
            f1: st.note(s),
            glide: 0.0,
            vel,
            t60: self.rnd(1.5, 4.0),
            mute: false,
            len,
        };
        self.pluck(&p, 0);
        (FS * self.rnd(0.25, 0.9)) as usize
    }

    /// 1: chords (3 to 6 strings, strummed).
    // TRLC-LINKS: REQ-SND-109
    fn chord(&mut self, st: &Style) -> usize {
        let root = self.rnd(0.0, st.semis - 19.0);
        let shape: &[f32] = match (self.rnd(0.0, 3.0)) as u32 {
            0 => &[0.0, 7.0, 12.0, 16.0, 19.0, 24.0],
            1 => &[0.0, 7.0, 12.0, 15.0, 19.0],
            _ => &[0.0, 7.0, 12.0],
        };
        let vel = self.rnd(0.3, 1.0);
        let strum = self.rnd(0.004, 0.025);
        for (k, iv) in shape.iter().enumerate() {
            let f = st.note(root + iv);
            let len = (FS * 2.0) as usize;
            let p = Pluck {
                f0: f,
                f1: f,
                glide: 0.0,
                vel: vel * self.rnd(0.8, 1.0),
                t60: 3.0,
                mute: false,
                len,
            };
            self.pluck(&p, (k as f32 * strum * FS) as usize);
        }
        (FS * self.rnd(0.8, 1.8)) as usize
    }

    /// 2: palm mutes (short damped notes, often repeated).
    // TRLC-LINKS: REQ-SND-109
    fn palm_mute(&mut self, st: &Style) -> usize {
        let s = self.rnd(0.0, (st.semis * 0.5).max(1.0));
        let vel = self.rnd(0.4, 1.0);
        let p = Pluck {
            f0: st.note(s),
            f1: st.note(s),
            glide: 0.0,
            vel,
            t60: 0.2,
            mute: true,
            len: (FS * 0.3) as usize,
        };
        self.pluck(&p, 0);
        (FS * self.rnd(0.12, 0.3)) as usize
    }

    /// 3: slides (pitch glides up or down by up to 7 semitones).
    // TRLC-LINKS: REQ-SND-109
    fn slide(&mut self, st: &Style) -> usize {
        let s = self.rnd(2.0, st.semis - 9.0);
        let by = self.rnd(-7.0, 7.0);
        let vel = self.rnd(0.4, 1.0);
        let p = Pluck {
            f0: st.note(s),
            f1: st.lo * 2f32.powf((s.floor() + by.round()) / 12.0),
            glide: self.rnd(0.1, 0.4),
            vel,
            t60: 3.0,
            mute: false,
            len: (FS * 1.4) as usize,
        };
        self.pluck(&p, 0);
        (FS * self.rnd(0.7, 1.3)) as usize
    }

    /// 4: dynamics: repeated notes from very soft to very hard and back, `ph` the position in
    /// the section (0..1); 5: the same played with the fingers (soft attacks, strong
    /// fundamentals).
    // TRLC-LINKS: REQ-SND-109
    fn dynamics(&mut self, st: &Style, ph: f32) -> usize {
        let s = st.semis * self.rnd(0.0, 1.0).powf(st.low_bias);
        let vel = 0.05 + 0.95 * (std::f32::consts::PI * ph * 3.0).sin().abs();
        let p = Pluck {
            f0: st.note(s),
            f1: st.note(s),
            glide: 0.0,
            vel,
            t60: 2.5,
            mute: false,
            len: (FS * 1.0) as usize,
        };
        self.pluck(&p, 0);
        (FS * self.rnd(0.2, 0.5)) as usize
    }

    /// Adds the buffer through the pickup's filter and level to `out` from sample `t`.
    // TRLC-LINKS: REQ-SND-109
    fn mix_into(&self, out: &mut [f32], t: usize) {
        let mut f = pickup_filter(&self.pickup);
        let y = f.process(&self.buf);
        for (o, v) in out[t..].iter_mut().zip(&y) {
            *o += v * self.pickup.gain * 0.35;
        }
    }
}

// TRLC-LINKS: REQ-SND-109
fn pickup_filter(p: &Pickup) -> BiquadCascade {
    BiquadCascade::new(vec![rbj_lowpass(p.res_hz, p.res_q, FS)])
}

/// Which instrument a DI set is for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Instrument {
    Guitar,
    Bass,
}

const SECTIONS: usize = 6;

/// A generated DI performance of about `seconds` seconds (48 kHz), sections cycling through
/// the instrument's pickups.
// ENGMODEL-LINKS: IF-SND-REF-TRAINING, FLOW-SND-REF-NAM-TRAINING, DO-SND-REF-DI-PERFORMANCE
// TRLC-LINKS: REQ-SND-109
pub fn performance(inst: Instrument, seconds: f32, seed: u64) -> Vec<f32> {
    let n = (seconds * FS) as usize;
    let mut out = vec![0f32; n];
    let mut r = Rng::new(seed);
    let st = Style::of(inst);
    let sec_len = n / SECTIONS;
    let mut t = 0usize;
    let mut sec_index = 0;
    while t < n {
        let sec = (t / sec_len).min(SECTIONS - 1);
        let pickup = st.pickups[(sec_index / 2 + sec) % st.pickups.len()];
        let ex = st.excitation(sec, &mut r);
        let mut pl = Player {
            pickup,
            ex,
            r: &mut r,
            buf: vec![0f32; (FS * 4.0) as usize],
        };
        let ph = (t % sec_len) as f32 / sec_len as f32;
        let advance = pl.section(&st, sec, ph);
        pl.mix_into(&mut out, t);
        t += advance.max(1);
        sec_index += 1;
    }
    normalise(&mut out);
    out
}

/// Level: the 99.9th percentile of |x| at 0.5 (hard picking reaches the level of a hot
/// pickup), peaks soft-limited below full scale (0.95 tanh(x / 0.95), nearly linear below 0.5).
// TRLC-LINKS: REQ-SND-109
fn normalise(out: &mut [f32]) {
    let mut a: Vec<f32> = out.iter().map(|v| v.abs()).collect();
    a.sort_by(|p, q| p.total_cmp(q));
    let p999 = a[a.len() * 999 / 1000].max(1e-6);
    let g = 0.5 / p999;
    out.iter_mut()
        .for_each(|v| *v = 0.95 * (*v * g / 0.95).tanh());
}

#[cfg(test)]
mod tests {
    use super::*;

    // TRLC-LINKS: REQ-SND-109
    #[test]
    fn performances_are_long_varied_and_in_range() {
        for inst in [Instrument::Guitar, Instrument::Bass] {
            let x = performance(inst, 60.0, 1);
            assert_eq!(x.len(), 60 * 48000);
            assert!(x.iter().all(|v| v.is_finite() && v.abs() < 0.95));
            // every 10 s window has signal, and the level varies (dynamics)
            let rms: Vec<f32> = x
                .chunks(48000 * 2)
                .map(|c| (c.iter().map(|v| v * v).sum::<f32>() / c.len() as f32).sqrt())
                .collect();
            assert!(
                rms.iter().all(|&r| r > 1e-3),
                "{inst:?}: silent stretch {rms:?}"
            );
            let (mn, mx) = rms
                .iter()
                .fold((f32::MAX, 0f32), |(a, b), &r| (a.min(r), b.max(r)));
            assert!(mx / mn > 2.0, "{inst:?}: little dynamic variation");
        }
    }
}
