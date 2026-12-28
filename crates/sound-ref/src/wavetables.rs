// ENGMODEL-OWNER-UNIT: FU-SND-REF
//! Our own wavetable sets for the engine's wavetable synth, in its table layout
//! (open-helixlt-firmware `dsp/lib/syn_wtk.h`: 8 frames x 6 mip levels x 256 samples, stride
//! 258 with two wrap points). The construction follows `syn_wt_build` (`dsp/lib/syn_wtk.c`):
//! additive synthesis of sine harmonics, level L keeps H = min(127, 128 >> L) harmonics (alias-free
//! up to a fundamental of about 20 kHz / H), and each frame is scaled once from its level-0
//! peak. Each set is a morph over its 8 frames; names are generic (REQ-SND-052). Container:
//! docs/formats.md §9; content table: docs/budgets.md "Wavetable sets and synth presets".

pub const FRAMES: usize = 8;
pub const LEVELS: usize = 6;
pub const LEN: usize = 256;
pub const STRIDE: usize = LEN + 2;

/// One set: a harmonic-amplitude function of (frame 0..7, harmonic 1..127).
pub struct WtSetDef {
    pub id: &'static str,
    pub name: &'static str,
    pub harm: fn(usize, usize) -> f64,
}

// TRLC-LINKS: REQ-SND-106
fn pwm(f: usize, h: usize) -> f64 {
    // pulse width from 50 % down to 8 %
    let w = 0.5 - 0.06 * f as f64;
    (std::f64::consts::PI * h as f64 * w).sin() / h as f64
}

// TRLC-LINKS: REQ-SND-106
fn vowel(f: usize, h: usize) -> f64 {
    // two formants gliding up through the frames
    let (f1, f2) = (2.0 + 0.6 * f as f64, 7.0 + 1.6 * f as f64);
    let hh = h as f64;
    (1.0 / hh) * ((-(hh - f1).powi(2) / 2.0).exp() + 0.7 * (-(hh - f2).powi(2) / 6.0).exp())
        + 0.02 / hh
}

// TRLC-LINKS: REQ-SND-106
fn bright(f: usize, h: usize) -> f64 {
    // a saw darkened by a smooth roll-off that opens frame by frame
    let corner = 1.5 * 2f64.powi(f as i32);
    (1.0 / h as f64) * (-(h as f64) / corner).exp()
}

// TRLC-LINKS: REQ-SND-106
fn odd_even(f: usize, h: usize) -> f64 {
    // square (odd harmonics) morphing into a saw (all harmonics)
    let even = f as f64 / 7.0;
    (if h % 2 == 1 { 1.0 } else { even }) / h as f64
}

// TRLC-LINKS: REQ-SND-106
fn drawbars(f: usize, h: usize) -> f64 {
    // organ registrations on harmonics 1, 2, 3, 4, 6, 8, 10, 12 (frame = registration)
    const REG: [[f64; 8]; 8] = [
        [1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
        [1.0, 0.8, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
        [1.0, 0.8, 0.6, 0.0, 0.0, 0.0, 0.0, 0.0],
        [1.0, 0.8, 0.6, 0.5, 0.0, 0.0, 0.0, 0.0],
        [1.0, 0.6, 0.6, 0.5, 0.4, 0.0, 0.0, 0.0],
        [1.0, 0.6, 0.5, 0.5, 0.4, 0.35, 0.0, 0.0],
        [0.8, 0.6, 0.6, 0.5, 0.4, 0.35, 0.3, 0.0],
        [0.8, 0.8, 0.6, 0.6, 0.5, 0.4, 0.35, 0.3],
    ];
    const H: [usize; 8] = [1, 2, 3, 4, 6, 8, 10, 12];
    H.iter().position(|&x| x == h).map_or(0.0, |k| REG[f][k])
}

// TRLC-LINKS: REQ-SND-106
fn metallic(f: usize, h: usize) -> f64 {
    // a comb of partials whose spacing pattern changes per frame (bright, bell-like timbres)
    let hh = h as f64;
    ((hh * (0.37 + 0.11 * f as f64)).sin().abs() + 0.05) / hh.sqrt()
}

/// The factory wavetable sets.
pub const SETS: &[WtSetDef] = &[
    WtSetDef {
        id: "wt-pulse-width",
        name: "Pulse-width sweep",
        harm: pwm,
    },
    WtSetDef {
        id: "wt-vowel",
        name: "Vowel sweep",
        harm: vowel,
    },
    WtSetDef {
        id: "wt-brightness",
        name: "Brightness sweep",
        harm: bright,
    },
    WtSetDef {
        id: "wt-odd-even",
        name: "Odd to even",
        harm: odd_even,
    },
    WtSetDef {
        id: "wt-drawbars",
        name: "Drawbar organ",
        harm: drawbars,
    },
    WtSetDef {
        id: "wt-metallic",
        name: "Metallic",
        harm: metallic,
    },
];

/// Harmonics kept at mip level `l`.
// TRLC-LINKS: REQ-SND-106
pub fn harmonics(l: usize) -> usize {
    (128usize >> l).min(127)
}

/// The set's tables, `[frame][level][STRIDE]` flattened (the engine's `s->tabs` layout).
// ENGMODEL-LINKS: IF-SND-REF-FACTORY-CONTENT, FLOW-SND-REF-FACTORY-CONTENT, DO-SND-REF-WAVETABLE-SET
// TRLC-LINKS: REQ-SND-106
pub fn build(set: &WtSetDef) -> Vec<f32> {
    let mut out = vec![0f32; FRAMES * LEVELS * STRIDE];
    for (f, frame) in out.chunks_mut(LEVELS * STRIDE).enumerate() {
        build_frame(set, f, frame);
    }
    out
}

/// Frame `f`'s levels (`[level][STRIDE]`), each scaled by level 0's peak.
// TRLC-LINKS: REQ-SND-106
fn build_frame(set: &WtSetDef, f: usize, out: &mut [f32]) {
    let amp: Vec<f64> = (0..128)
        .map(|h| if h == 0 { 0.0 } else { (set.harm)(f, h) })
        .collect();
    let mut scale = 1.0;
    for (l, o) in out.chunks_mut(STRIDE).enumerate() {
        let t = level_table(&amp, harmonics(l));
        if l == 0 {
            scale = frame_scale(&t);
        }
        for i in 0..LEN {
            o[i] = (t[i] * scale) as f32;
        }
        o[LEN] = o[0];
        o[LEN + 1] = o[1];
    }
}

/// One period of the partials 1..=`nh` of amplitudes `amp`.
// TRLC-LINKS: REQ-SND-106
fn level_table(amp: &[f64], nh: usize) -> Vec<f64> {
    (0..LEN)
        .map(|i| {
            (1..=nh)
                .map(|h| amp[h] * (2.0 * std::f64::consts::PI * (h * i) as f64 / LEN as f64).sin())
                .sum()
        })
        .collect()
}

/// The scale that brings the table's peak to 1 (1 for a silent table).
// TRLC-LINKS: REQ-SND-106
fn frame_scale(t: &[f64]) -> f64 {
    let pk = t.iter().fold(0f64, |m, v| m.max(v.abs()));
    if pk > 0.0 {
        1.0 / pk
    } else {
        1.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Band limit: the table of level L has no energy above harmonic min(127, 128 >> L).
    // TRLC-LINKS: REQ-SND-106
    #[test]
    fn tables_are_band_limited_per_level() {
        for set in SETS {
            let t = build(set);
            assert!(t.iter().all(|v| v.is_finite()));
            for f in 0..FRAMES {
                check_frame(set, &t, f);
            }
        }
    }

    fn check_frame(set: &WtSetDef, t: &[f32], f: usize) {
        // level 0 peaks at 1 (the frame scale), wrap points copy samples 0 and 1
        let o0 = f * LEVELS * STRIDE;
        let pk = t[o0..o0 + LEN].iter().fold(0f32, |m, v| m.max(v.abs()));
        assert!((pk - 1.0).abs() < 1e-6, "{} frame {f} peak {pk}", set.name);
        for l in 0..LEVELS {
            let o = (f * LEVELS + l) * STRIDE;
            assert_eq!(t[o + LEN], t[o]);
            assert_eq!(t[o + LEN + 1], t[o + 1]);
            check_band_limit(set, &t[o..o + LEN], (f, l));
        }
    }

    /// The DFT magnitude above the level's harmonics is numerically zero.
    fn check_band_limit(set: &WtSetDef, tab: &[f32], (f, l): (usize, usize)) {
        let nh = harmonics(l);
        let above = [nh + 1, (nh + 1).min(127) + 1, 127];
        for h in above.into_iter().filter(|&h| h > nh && h < LEN / 2) {
            let m = magnitude(tab, h);
            assert!(
                m < 1e-5,
                "{} frame {f} level {l} harmonic {h}: {m}",
                set.name
            );
        }
    }

    /// |DFT bin h| / LEN of the table.
    fn magnitude(tab: &[f32], h: usize) -> f64 {
        let (mut re, mut im) = (0f64, 0f64);
        for i in 0..LEN {
            let a = 2.0 * std::f64::consts::PI * (h * i) as f64 / LEN as f64;
            re += tab[i] as f64 * a.cos();
            im += tab[i] as f64 * a.sin();
        }
        (re * re + im * im).sqrt() / LEN as f64
    }

    // TRLC-LINKS: REQ-SND-106
    #[test]
    fn sets_are_distinct_morphs() {
        for set in SETS {
            let t = build(set);
            let a = &t[0..LEN];
            let b = &t[7 * LEVELS * STRIDE..7 * LEVELS * STRIDE + LEN];
            let d: f32 = a.iter().zip(b).map(|(x, y)| (x - y).abs()).sum();
            assert!(d > 1.0, "{}: first and last frame are the same", set.name);
        }
    }
}
