// ENGMODEL-OWNER-UNIT: FU-SND-CONV
//! DSP budget estimate.
//!
//! The measured figure comes from `sound-bench` (crates/sound-bench), which runs the real
//! kernel in the simulated SHARC: it is called as a subprocess when found (`SOUND_BENCH` env
//! var or `sound-bench` on `PATH`), so soundconv builds without it. Otherwise an analytic count
//! of multiply-accumulates and memory is printed; the cycle figure derived from it is a rough
//! guide (assumed efficiency below), not a measurement.

use soundpack::model::{Arch, Gru, LayerArray, Lstm};
use soundpack::Model;
use std::path::Path;
use std::process::Command;

/// Assumed DSP clock and sustained MACs per cycle for the analytic guide (ADSP-21469: 450 MHz
/// maximum, two processing elements; sustained rate on these kernels UNVERIFIED).
pub const DSP_HZ: f64 = 450e6;
pub const MACS_PER_CYCLE: f64 = 1.0;
pub const SAMPLE_RATE: f64 = 48_000.0;

#[derive(Debug, Clone, PartialEq)]
pub struct Estimate {
    pub macs_per_sample: f64,
    pub nonlinear_per_sample: f64,
    pub weight_bytes: usize,
    pub state_bytes: usize,
    /// Rough share of one DSP at 48 kHz from the analytic count.
    pub pct_dsp_guess: f64,
}

/// Running analytic totals per sample: multiply-accumulates, nonlinearities, state words.
#[derive(Default)]
struct Count {
    macs: f64,
    nl: f64,
    state: usize,
}

impl Count {
    // TRLC-LINKS: REQ-SND-330
    fn layer_array(&mut self, a: &LayerArray, block: usize) {
        let c = a.channels as f64;
        let g = if a.gated { 2.0 * c } else { c };
        self.macs += c * a.input_size as f64;
        for &d in &a.dilations {
            self.macs += g * c * a.kernel_size as f64 + g * a.condition_size as f64 + c * c;
            self.nl += g;
            self.state += a.channels as usize * ((d * (a.kernel_size - 1)) as usize + block);
        }
        self.macs += a.head_size as f64 * c;
    }

    // TRLC-LINKS: REQ-SND-330
    fn lstm(&mut self, l: &Lstm) {
        let h = l.hidden_size as f64;
        for i in 0..l.num_layers {
            let inp = if i == 0 { l.input_size as f64 } else { h };
            self.macs += 4.0 * h * (inp + h);
            self.nl += 5.0 * h;
        }
        self.macs += h;
        self.state += 2 * l.hidden_size as usize * l.num_layers as usize;
    }

    // TRLC-LINKS: REQ-SND-330
    fn gru(&mut self, g: &Gru) {
        let h = g.hidden_size as f64;
        self.macs += 3.0 * h * (g.input_size as f64 + h) + h;
        self.nl += 3.0 * h;
        self.state += g.hidden_size as usize;
    }

    // TRLC-LINKS: REQ-SND-330
    fn arch(&mut self, arch: &Arch, block: usize) {
        match arch {
            Arch::WaveNet(w) => w.arrays.iter().for_each(|a| self.layer_array(a, block)),
            Arch::Lstm(l) => self.lstm(l),
            Arch::Gru(g) => self.gru(g),
            Arch::Linear(l) => {
                self.macs += l.receptive_field as f64;
                self.state += l.receptive_field as usize + block;
            }
        }
    }
}

/// Analytic count for a block size of `block` samples (state buffers hold the history plus a
/// block).
// TRLC-LINKS: REQ-SND-330
pub fn analytic(m: &Model, block: usize) -> Estimate {
    let mut n = Count::default();
    n.arch(&m.arch, block);
    // A nonlinearity costs about as much as eight MACs with a rational approximation.
    let cycles = (n.macs + 8.0 * n.nl) / MACS_PER_CYCLE;
    Estimate {
        macs_per_sample: n.macs,
        nonlinear_per_sample: n.nl,
        weight_bytes: m.weight_bytes(),
        state_bytes: n.state * 4,
        pct_dsp_guess: 100.0 * cycles * SAMPLE_RATE / DSP_HZ,
    }
}

/// Run `sound-bench model <source> --block N --json`; `None` when it is not installed.
// TRLC-LINKS: REQ-SND-330
// ENGMODEL-LINKS: IF-SND-BENCH-REPORT, DO-SND-BUDGET
pub fn sound_bench(source: &Path, block: usize) -> Option<Result<String, String>> {
    let exe = std::env::var("SOUND_BENCH").unwrap_or_else(|_| "sound-bench".into());
    let out = Command::new(&exe)
        .arg("model")
        .arg(source)
        .arg("--block")
        .arg(block.to_string())
        .arg("--json")
        .output();
    match out {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => Some(Err(format!("{exe}: {e}"))),
        Ok(o) if o.status.success() => {
            Some(Ok(String::from_utf8_lossy(&o.stdout).trim().to_string()))
        }
        Ok(o) => Some(Err(format!(
            "{exe} failed: {}",
            String::from_utf8_lossy(&o.stderr).trim()
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nam::tests::{prov, ramp_wavenet};

    // TRLC-LINKS: REQ-SND-330
    #[test]
    fn counts() {
        let (t, _) = ramp_wavenet(false);
        let m = crate::nam::import(&t, prov()).unwrap().model;
        let e = analytic(&m, 64);
        // Array 0: 3 + 2 × (3·3·2 + 3 + 9) + 2·3 = 69; array 1: 2·3 + (2·2·2 + 2 + 4) + 2 = 22.
        assert_eq!(e.macs_per_sample, 91.0);
        assert_eq!(e.weight_bytes, m.param_count() * 4);
        assert!(e.pct_dsp_guess > 0.0);
    }
}
