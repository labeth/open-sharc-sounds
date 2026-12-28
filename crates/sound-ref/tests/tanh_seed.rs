// ENGMODEL-OWNER-UNIT: FU-SND-REF
//! The WaveNet tanh (`act::tanh_wn`) divides with a RECIPS seed and one Newton step, so its
//! result depends on the seed table, which the hardware does not publish (the manual promises
//! an 8-bit accurate seed). This test runs the trained models with seeds anywhere within that
//! bound and checks that the output moves by an ESR below 1e-6: the real table cannot matter
//! audibly.

use sound_ref::act::{tanh_wn, tanh_wn_seeded, Act};
use sound_ref::di::{performance, Instrument};
use sound_ref::nam::{Arch, Model, WaveNet};

const MODELS: [(&str, Instrument); 6] = [
    ("light-amp-nano", Instrument::Guitar),
    ("bass-amp-nano", Instrument::Bass),
    ("clean-amp-nano", Instrument::Guitar),
    ("high-gain-amp-nano", Instrument::Guitar),
    ("light-amp-feather", Instrument::Guitar),
    ("bass-amp-feather", Instrument::Bass),
];

/// The manual's seed accuracy: relative error at most 2^-8.
const SEED_BOUND: f64 = 1.0 / 256.0;

fn load(name: &str) -> WaveNet {
    let path = format!(
        "{}/../sound-bench/models/{name}.nam",
        env!("CARGO_MANIFEST_DIR")
    );
    let json = std::fs::read_to_string(&path).expect("model file");
    match Model::from_json(&json).expect("model").arch {
        Arch::WaveNet(w) => w,
        _ => panic!("{name}: not a WaveNet"),
    }
}

/// Model output with every tanh evaluated through `tanh`.
fn render(m: &WaveNet, x: &[f32], tanh: &mut dyn FnMut(f32) -> f32) -> Vec<f32> {
    let mut act = |a: Act, v: f32| match a {
        Act::Tanh | Act::FastTanh => tanh(v),
        Act::Sigmoid => 0.5 * tanh(0.5 * v) + 0.5,
        a => a.apply_dsp(v),
    };
    let mut st = m.state();
    for _ in 0..m.receptive_field() {
        m.step_with(&mut st, 0.0, &mut act);
    }
    x.iter()
        .map(|&v| m.step_with(&mut st, v, &mut act))
        .collect()
}

fn esr(a: &[f32], reference: &[f32]) -> f64 {
    let e: f64 = a
        .iter()
        .zip(reference)
        .map(|(&p, &r)| (p as f64 - r as f64).powi(2))
        .sum();
    e / reference.iter().map(|&r| (r as f64).powi(2)).sum::<f64>()
}

// TRLC-LINKS: REQ-SND-102
// TRLC-LINKS: REQ-SND-001
#[test]
fn recips_seed_table_cannot_matter() {
    for (name, inst) in MODELS {
        let m = load(name);
        let x = performance(inst, 0.5, 2);
        let base = render(&m, &x, &mut tanh_wn);
        // a seed with relative error e: (1/q)(1 + e)
        let with = |e: f64| move |q: f32| ((1.0 + e) / q as f64) as f32;
        let mut worst = 0f64;
        for e in [SEED_BOUND, -SEED_BOUND] {
            let y = render(&m, &x, &mut |v| tanh_wn_seeded(v, with(e)));
            worst = worst.max(esr(&y, &base));
        }
        // a different error on every call, uniform in the bound
        let mut s = 0x2545_f491_4f6c_dd1du64;
        let y = render(&m, &x, &mut |v| {
            s = s
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            let u = (s >> 11) as f64 / (1u64 << 53) as f64;
            tanh_wn_seeded(v, with((2.0 * u - 1.0) * SEED_BOUND))
        });
        worst = worst.max(esr(&y, &base));
        eprintln!("{name}: worst ESR change {worst:.2e}");
        assert!(worst < 1e-6, "{name}: ESR change {worst:.2e}");
    }
}
