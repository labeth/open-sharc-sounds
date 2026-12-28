// ENGMODEL-OWNER-UNIT: FU-SND-REF
//! The envelope filter (`fwenv`) and the VA bank's filter design (`synth::va`) divide by
//! RECIPS plus two Newton steps. The hardware's seed table is not published (the manual
//! promises an 8-bit accurate seed). This test runs both references with the kernels'
//! division at seeds anywhere within that bound (both ends, and a random error per division)
//! and checks that the output stays within the kernels' test tolerance of the exact-division
//! reference (relative max error 1e-4, sound-bench tests/fx.rs and tests/synth.rs). It does,
//! by orders of magnitude, so no third Newton step is needed. The WaveNet tanh, with one
//! Newton step, has its own test (tanh_seed.rs).

use sound_ref::fw::EnvFilter;
use sound_ref::recip::{div_newton2, with_seed_error};
use sound_ref::synth::VaBank;

/// The manual's seed accuracy: relative error at most 2^-8.
const SEED_BOUND: f64 = 1.0 / 256.0;
/// The kernels' test tolerance: max |kernel - reference| / max |reference|.
const TOL: f64 = 1e-4;

fn rel_max(y: &[f32], r: &[f32]) -> f64 {
    let m = r.iter().fold(0f32, |m, v| m.max(v.abs())) as f64;
    y.iter()
        .zip(r)
        .map(|(a, b)| (a - b).abs() as f64)
        .fold(0.0, f64::max)
        / m.max(1e-9)
}

/// Output of every block under each seed error: both ends of the bound and a random error per
/// division, compared with exact division.
fn worst(render: &dyn Fn() -> Vec<f32>) -> f64 {
    let exact = render();
    let mut w = 0f64;
    for e in [SEED_BOUND, -SEED_BOUND] {
        w = w.max(rel_max(&with_seed_error(move || e, render), &exact));
    }
    let mut s = 0x9e37_79b9_7f4a_7c15u64;
    let random = move || {
        s = s
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (2.0 * ((s >> 11) as f64 / (1u64 << 53) as f64) - 1.0) * SEED_BOUND
    };
    w.max(rel_max(&with_seed_error(random, render), &exact))
}

// TRLC-LINKS: REQ-SND-102
// TRLC-LINKS: REQ-SND-001
#[test]
fn two_newton_steps_are_seed_independent() {
    // the division itself: within 3 ulp of 1/b for any seed in the bound
    let mut e = 0f64;
    for i in 0..200_000 {
        let b = (1.0 + i as f64 / 200_000.0) as f32 * [1.0, 3e-3, 48000.0][i % 3];
        for s in [SEED_BOUND, -SEED_BOUND, 0.0] {
            let r = div_newton2(1.0, b, s);
            e = e.max((r as f64 * b as f64 - 1.0).abs());
        }
    }
    eprintln!("RECIPS + 2 Newton: max rel error {e:.2e}");
    assert!(e < 3.0 * f32::EPSILON as f64, "{e:.2e}");
}

// TRLC-LINKS: REQ-SND-102, REQ-SND-103
// TRLC-LINKS: REQ-SND-001
#[test]
fn recips_seed_table_cannot_matter_for_envfilter_and_va() {
    let x = sound_ref::rng::test_signal(sound_ref::rng::SignalSpec {
        n: 4096,
        sr: 48000.0,
        seed: 3,
        amp: 0.8,
    });
    for mode in 0..3 {
        let fe = EnvFilter::new([0.6, 200.0, 4.0, 4.0, mode as f32, 0.0, 5.0, 150.0, 0.8]);
        let w = worst(&|| fe.clone().process(&x));
        eprintln!("envfilter mode {mode}: worst rel change {w:.2e}");
        assert!(w < TOL, "envfilter mode {mode}: {w:.2e}");
    }
    let va = || {
        let mut b = VaBank::demo(16, 48000.0);
        let mut out = Vec::new();
        for _ in 0..40 {
            let (l, r) = b.block(32);
            out.extend(l);
            out.extend(r);
        }
        out
    };
    let w = worst(&va);
    eprintln!("VA bank: worst rel change {w:.2e}");
    assert!(w < TOL, "VA bank: {w:.2e}");
}
