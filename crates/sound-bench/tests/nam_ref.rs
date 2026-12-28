//! Our WaveNet inference (sound_ref::nam, both arithmetic orders) against neural-amp-modeler's
//! own implementation, for every model in models/ (reference outputs: tests/data/nam-ref,
//! sound_bench::namref). Both start from silence over a receptive field (`warm_state`, NAM's
//! `pad_start`). A cold start (all-zero histories) is far off on some models, which is why the
//! warm state exists.
use sound_bench::namref;
use sound_ref::nam::{Arch, Model, WaveNet};

/// Largest allowed difference, relative to the reference's RMS (float32 accumulation order).
const TOL: f64 = 1e-4;
/// The same for the DSP arithmetic, whose tanh is an approximation (`act::tanh_wn`, max abs
/// error 5.6e-5 per activation)...
const TOL_DSP: f64 = 3e-3;
/// ...and the ESR it may add against NAM's output on the 4096-sample clip (measured: at most
/// 1.4e-6; on the 12 s held-out set at most 2.6e-7, docs/nam-models.md).
const ESR_DSP: f64 = 1e-5;

fn rel_max(y: &[f32], r: &[f32]) -> f64 {
    let rms = (r.iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / r.len() as f64).sqrt();
    y.iter()
        .zip(r)
        .map(|(a, b)| ((a - b) as f64).abs())
        .fold(0.0, f64::max)
        / rms
}

/// One model of models/ with NAM's output `r` for the cross-check clip `x`.
struct Case {
    n: String,
    w: WaveNet,
    x: Vec<f32>,
    r: Vec<f32>,
}

impl Case {
    fn load(dir: &std::path::Path, n: &str) -> Case {
        let text = std::fs::read_to_string(dir.join(format!("models/{n}.nam"))).unwrap();
        let Arch::WaveNet(w) = Model::from_json(&text).unwrap().arch else {
            panic!("{n}: not a WaveNet")
        };
        let r: Vec<f32> = std::fs::read(dir.join(format!("tests/data/nam-ref/{n}.f32")))
            .unwrap_or_else(|e| panic!("{n}: no reference ({e}); see tests/data/nam-ref/README.md"))
            .chunks_exact(4)
            .map(|c| f32::from_le_bytes(c.try_into().unwrap()))
            .collect();
        let x = namref::input(namref::instrument(n));
        assert_eq!(r.len(), x.len(), "{n}");
        Case {
            n: n.to_string(),
            w,
            x,
            r,
        }
    }

    /// Our output from the warm state, in float or DSP arithmetic, against NAM's.
    fn check(&self, dsp: bool) {
        let (n, w, x, r) = (&self.n, &self.w, &self.x, &self.r);
        let y = w.process(&mut w.warm_state(dsp), x, dsp);
        let e = rel_max(&y, r);
        let esr = y
            .iter()
            .zip(r)
            .map(|(a, b)| ((a - b) as f64).powi(2))
            .sum::<f64>()
            / r.iter().map(|b| (*b as f64).powi(2)).sum::<f64>();
        eprintln!("{n} (dsp {dsp}): max |ours - NAM| / rms = {e:.2e}, ESR {esr:.1e}");
        let tol = if dsp { TOL_DSP } else { TOL };
        assert!(e < tol, "{n} (dsp {dsp}): {e:.2e} >= {tol:.0e}");
        assert!(!dsp || esr < ESR_DSP, "{n}: ESR {esr:.1e} >= {ESR_DSP:.0e}");
    }

    /// The difference of a cold start (all-zero histories), relative to the reference's RMS.
    fn cold(&self) -> f64 {
        rel_max(
            &self.w.process(&mut self.w.state(), &self.x, false),
            &self.r,
        )
    }
}

// TRLC-LINKS: REQ-SND-010
#[test]
fn every_model_matches_nam() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut names: Vec<String> = std::fs::read_dir(dir.join("models"))
        .unwrap()
        .filter_map(|e| e.unwrap().file_name().into_string().ok())
        .filter_map(|n| n.strip_suffix(".nam").map(str::to_string))
        .collect();
    names.sort();
    assert!(names.len() >= 6, "{names:?}");
    let mut worst_cold = 0f64;
    for n in &names {
        let c = Case::load(dir, n);
        for dsp in [false, true] {
            c.check(dsp);
        }
        worst_cold = worst_cold.max(c.cold());
    }
    eprintln!("cold start (all-zero histories), worst model: {worst_cold:.2e}");
}
