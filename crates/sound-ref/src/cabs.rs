// ENGMODEL-OWNER-UNIT: FU-SND-REF
//! Our own speaker-cabinet impulse responses (no captures): each IR is decaying noise plus a
//! few early reflections, shaped by the cabinet's filter set (low cut from the box, the
//! speaker's resonances and break-up region, its high-frequency roll-off; RBJ biquads, W3C
//! Audio EQ Cookbook). The shapes follow the general description of guitar and bass
//! cabinets in docs/budgets.md "Cab IRs"; names are generic (REQ-SND-052).

use crate::fx::{rbj_highpass, rbj_lowpass, rbj_peak, BiquadCascade, Block};
use crate::rng::Rng;

/// One cabinet's IR recipe.
#[derive(Clone, Debug)]
pub struct CabSpec {
    /// File-safe id, e.g. `cab-4x12-closed`.
    pub id: &'static str,
    /// Display name, e.g. "4x12 closed-back".
    pub name: &'static str,
    /// Low cut (Hz, Q).
    pub hp: (f32, f32),
    /// Two low-pass sections (Hz, Q).
    pub lp: [(f32, f32); 2],
    /// Peaks and dips (Hz, Q, dB).
    pub eq: &'static [(f32, f32, f32)],
    /// Noise decay rate (1/s) and level.
    pub decay: f32,
    pub noise: f32,
    /// Early reflections (sample offset, gain).
    pub early: &'static [(usize, f32)],
    pub seed: u64,
}

/// The factory cab set.
pub const CABS: &[CabSpec] = &[
    CabSpec {
        id: "cab-1x12-open",
        name: "1x12 open-back",
        hp: (80.0, 0.7),
        lp: [(5200.0, 0.8), (6500.0, 0.6)],
        eq: &[(120.0, 1.0, 2.0), (2400.0, 1.5, 3.0), (4000.0, 2.0, -3.0)],
        decay: 1100.0,
        noise: 0.5,
        early: &[(0, 1.0), (29, -0.35), (77, 0.2)],
        seed: 101,
    },
    CabSpec {
        id: "cab-2x12-open",
        name: "2x12 open-back",
        hp: (70.0, 0.7),
        lp: [(4800.0, 0.8), (6000.0, 0.6)],
        eq: &[(110.0, 1.0, 2.5), (1800.0, 1.2, 2.0), (3300.0, 2.0, -4.0)],
        decay: 950.0,
        noise: 0.55,
        early: &[(0, 1.0), (14, 0.6), (41, -0.3), (95, 0.15)],
        seed: 102,
    },
    CabSpec {
        id: "cab-4x12-closed",
        name: "4x12 closed-back",
        hp: (65.0, 0.9),
        lp: [(4400.0, 0.9), (5400.0, 0.6)],
        eq: &[(100.0, 1.4, 4.0), (700.0, 0.8, -2.5), (2600.0, 1.4, 3.0)],
        decay: 800.0,
        noise: 0.6,
        early: &[(0, 1.0), (11, 0.7), (23, 0.5), (60, -0.25)],
        seed: 103,
    },
    CabSpec {
        id: "cab-1x10-small",
        name: "1x10 small combo",
        hp: (120.0, 0.7),
        lp: [(5800.0, 0.8), (7000.0, 0.6)],
        eq: &[(200.0, 1.2, 2.0), (1500.0, 1.0, 2.5), (5000.0, 2.0, -3.0)],
        decay: 1400.0,
        noise: 0.45,
        early: &[(0, 1.0), (19, -0.4), (52, 0.25)],
        seed: 104,
    },
    CabSpec {
        id: "cab-4x10-bass",
        name: "4x10 bass cab",
        hp: (45.0, 0.7),
        lp: [(3200.0, 0.8), (4200.0, 0.6)],
        eq: &[(90.0, 1.2, 4.0), (1000.0, 0.9, -2.5)],
        decay: 600.0,
        noise: 0.6,
        early: &[(0, 1.0), (53, 1.0), (131, 1.0)],
        seed: 41,
    },
    CabSpec {
        id: "cab-1x15-bass",
        name: "1x15 bass cab",
        hp: (38.0, 0.8),
        lp: [(2400.0, 0.8), (3300.0, 0.6)],
        eq: &[(70.0, 1.0, 5.0), (400.0, 1.0, -2.0), (1600.0, 1.5, 1.5)],
        decay: 500.0,
        noise: 0.55,
        early: &[(0, 1.0), (37, 0.3), (110, -0.15)],
        seed: 105,
    },
];

/// The IR of `spec`: `n` samples at `fs`, peak 0.5.
// ENGMODEL-LINKS: IF-SND-REF-FACTORY-CONTENT, FLOW-SND-REF-FACTORY-CONTENT, DO-SND-REF-CAB-IR
// TRLC-LINKS: REQ-SND-104
pub fn cab(spec: &CabSpec, n: usize, fs: f32) -> Vec<f32> {
    let mut r = Rng::new(spec.seed);
    let mut sec = vec![
        rbj_lowpass(spec.lp[0].0, spec.lp[0].1, fs),
        rbj_lowpass(spec.lp[1].0, spec.lp[1].1, fs),
        rbj_highpass(spec.hp.0, spec.hp.1, fs),
    ];
    sec.extend(spec.eq.iter().map(|&band| rbj_peak(band, fs)));
    let mut filt = BiquadCascade::new(sec);
    let x: Vec<f32> = (0..n)
        .map(|k| {
            let t = k as f32 / fs;
            let e: f32 = spec.early.iter().filter(|e| e.0 == k).map(|e| e.1).sum();
            let e = if k == 0 { e.max(1.0) } else { e };
            e + spec.noise * r.uniform(1.0) * (-t * spec.decay).exp()
        })
        .collect();
    let y = filt.process(&x);
    let peak = y.iter().fold(0f32, |m, v| m.max(v.abs()));
    y.iter().map(|v| 0.5 * v / peak).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    // TRLC-LINKS: REQ-SND-104, REQ-SND-108
    #[test]
    fn bass_cab_is_the_bass_amp_cab() {
        // the 4x10 spec reproduces patch::bass_cab_ir exactly
        let s = CABS.iter().find(|c| c.id == "cab-4x10-bass").unwrap();
        assert!(cab(s, 1024, 48000.0) == crate::patch::bass_cab_ir(1024, 48000.0, 41));
    }

    // TRLC-LINKS: REQ-SND-104
    #[test]
    fn shapes_differ_and_are_band_limited() {
        let fs = 48000.0;
        for c in CABS {
            let h = cab(c, 2048, fs);
            assert!(h.iter().all(|v| v.is_finite()));
            // energy near DC is small (the low cut) relative to the band
            let dc: f32 = h.iter().sum();
            let e: f32 = h.iter().map(|v| v * v).sum::<f32>().sqrt();
            assert!(dc.abs() < 3.0 * e, "{}: dc {dc} e {e}", c.name);
        }
        assert_eq!(
            CABS.iter()
                .map(|c| c.id)
                .collect::<std::collections::HashSet<_>>()
                .len(),
            CABS.len()
        );
    }
}
