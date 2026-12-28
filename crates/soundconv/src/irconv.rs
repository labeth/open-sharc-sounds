// ENGMODEL-OWNER-UNIT: FU-SND-CONV
//! IR WAV → `OHSI` container: resample to 48 kHz, optional minimum phase, trim, fade,
//! normalise, with a report of what each step changed.

use crate::dsp;
use crate::wav::Wav;
use soundpack::ir::{IrHeader, Normalisation, Phase, SampleType, UNIT_SAMPLE_RATE};
use soundpack::meta::Meta;
use soundpack::{Ir, Provenance};

#[derive(Debug, Clone)]
pub struct IrOptions {
    /// Hard cap on the output length, samples at 48 kHz.
    pub max_length: usize,
    /// Trim the tail once the remaining energy is this many dB below the total (None: off).
    pub tail_db: Option<f64>,
    /// Remove samples before the first one reaching this level relative to the peak, dB.
    pub lead_trim_db: Option<f64>,
    pub fade_length: usize,
    pub minimum_phase: bool,
    pub normalisation: Normalisation,
    /// Extra gain after normalisation, dB.
    pub gain_db: f64,
    /// Mix all channels to one.
    pub mono: bool,
    /// Keep only this channel (0-based).
    pub channel: Option<usize>,
    pub q15: bool,
}

impl Default for IrOptions {
    // TRLC-LINKS: REQ-SND-324
    fn default() -> Self {
        IrOptions {
            max_length: soundpack::ir::MAX_LENGTH as usize,
            tail_db: Some(80.0),
            lead_trim_db: None,
            fade_length: 0,
            minimum_phase: false,
            normalisation: Normalisation::Energy,
            gain_db: 0.0,
            mono: false,
            channel: None,
            q15: false,
        }
    }
}

/// What the conversion did; printed by the CLI.
#[derive(Debug, Clone, PartialEq)]
pub struct IrReport {
    pub source_rate: u32,
    pub source_length: usize,
    pub resampled_length: usize,
    pub leading_trim: usize,
    pub length: usize,
    /// Energy kept after trimming and fading, as a fraction of the resampled IR's energy.
    pub kept_energy: f64,
    /// `10·log10(lost / total)`; `-inf` when nothing was lost.
    pub loss_db: f64,
    pub applied_gain_db: f64,
    pub channels: usize,
}

/// Metadata and provenance of the converted IR.
#[derive(Debug, Clone, Default)]
pub struct Labels {
    pub meta: Meta,
    pub provenance: Provenance,
}

/// All channels mixed to one (mean).
// TRLC-LINKS: REQ-SND-324
fn mix_down(ch: &[Vec<f64>]) -> Vec<f64> {
    let n = ch[0].len();
    let k = ch.len() as f64;
    (0..n)
        .map(|i| ch.iter().map(|c| c[i]).sum::<f64>() / k)
        .collect()
}

/// The channels the options keep: one by `--channel`, a mix by `--mono`, at most two.
// TRLC-LINKS: REQ-SND-324
fn select_channels(wav: &Wav, opt: &IrOptions) -> Result<Vec<Vec<f64>>, String> {
    let mut ch: Vec<Vec<f64>> = wav.channels.clone();
    if let Some(c) = opt.channel {
        let one = ch
            .get(c)
            .ok_or_else(|| format!("channel {c} does not exist ({} channels)", ch.len()))?;
        ch = vec![one.clone()];
    }
    if opt.mono && ch.len() > 1 {
        ch = vec![mix_down(&ch)];
    }
    if ch.len() > 2 {
        return Err(format!(
            "{} channels: use --mono or --channel N (the unit takes mono or stereo IRs)",
            ch.len()
        ));
    }
    Ok(ch)
}

/// Remove the samples before the onset (`--lead-trim-db`); returns how many.
// TRLC-LINKS: REQ-SND-324
fn lead_trim(ch: &mut [Vec<f64>], opt: &IrOptions) -> usize {
    let Some(db) = opt.lead_trim_db else {
        return 0;
    };
    let n = dsp::first_onset(ch, 10f64.powf(-db.abs() / 20.0));
    for c in ch.iter_mut() {
        c.drain(..n);
    }
    n
}

/// Cut the tail (`--tail-db`, `--max-*`) and fade it out; returns the new length.
// TRLC-LINKS: REQ-SND-324
fn trim_and_fade(ch: &mut [Vec<f64>], opt: &IrOptions) -> usize {
    let mut len = ch[0].len();
    if let Some(db) = opt.tail_db {
        len = len.min(dsp::energy_length(ch, 10f64.powf(-db.abs() / 10.0)));
    }
    len = len.min(opt.max_length).max(1);
    for c in ch.iter_mut() {
        c.truncate(len);
        dsp::fade_out(c, opt.fade_length);
    }
    len
}

/// Gain that brings the peak to 1 (1 when silent).
// TRLC-LINKS: REQ-SND-324
fn peak_gain(ch: &[Vec<f64>]) -> f64 {
    let p = ch.iter().flatten().fold(0.0f64, |a, &v| a.max(v.abs()));
    if p == 0.0 {
        1.0
    } else {
        1.0 / p
    }
}

/// Gain that brings the mean channel energy to 1 (1 when silent).
// TRLC-LINKS: REQ-SND-324
fn energy_gain(ch: &[Vec<f64>]) -> f64 {
    let e = ch.iter().map(|c| dsp::energy(c)).sum::<f64>() / ch.len() as f64;
    if e == 0.0 {
        1.0
    } else {
        1.0 / e.sqrt()
    }
}

// TRLC-LINKS: REQ-SND-324
fn norm_gain(ch: &[Vec<f64>], n: Normalisation) -> f64 {
    match n {
        Normalisation::None => 1.0,
        Normalisation::Peak => peak_gain(ch),
        Normalisation::Energy => energy_gain(ch),
    }
}

/// `10·log10(lost)`, `-inf` when nothing was lost.
// TRLC-LINKS: REQ-SND-324
fn loss_db(lost: f64) -> f64 {
    if lost <= 1e-15 {
        f64::NEG_INFINITY
    } else {
        10.0 * lost.log10()
    }
}

// TRLC-LINKS: REQ-SND-306, REQ-SND-324
fn header(wav: &Wav, opt: &IrOptions, r: &IrReport) -> IrHeader {
    IrHeader {
        sample_rate: UNIT_SAMPLE_RATE,
        phase: if opt.minimum_phase {
            Phase::Minimum
        } else {
            Phase::Original
        },
        normalisation: opt.normalisation,
        applied_gain_db: r.applied_gain_db as f32,
        source_rate: wav.sample_rate,
        source_length: r.source_length as u32,
        source_format: wav.bits as u32 | if wav.float { 0x100 } else { 0 },
        kept_energy: r.kept_energy as f32,
        leading_trim: r.leading_trim as u32,
        fade_length: opt.fade_length.min(r.length) as u32,
        sample_type: if opt.q15 {
            SampleType::Q15
        } else {
            SampleType::F32
        },
    }
}

// TRLC-LINKS: REQ-SND-324
// ENGMODEL-LINKS: TR-SND-CONV-CONVERT, TR-SND-CONV-REJECT, STATE-SND-CONV-CONVERTED
pub fn convert(wav: &Wav, opt: &IrOptions, labels: Labels) -> Result<(Ir, IrReport), String> {
    let ch = select_channels(wav, opt)?;
    let source_length = ch[0].len();
    if source_length == 0 {
        return Err("the WAV has no samples".into());
    }
    let fin = wav.sample_rate as f64;
    let fout = UNIT_SAMPLE_RATE as f64;
    // Each sample of a response is weighed by the time it stands for, so that the filter is equally loud at any rate.
    let weigh = |c: &Vec<f64>| {
        dsp::resample(c, fin, fout)
            .iter()
            .map(|v| v * fin / fout)
            .collect()
    };
    let mut ch: Vec<Vec<f64>> = ch.iter().map(weigh).collect();
    let resampled_length = ch[0].len();
    let total: f64 = ch.iter().map(|c| dsp::energy(c)).sum();
    if total == 0.0 {
        return Err("the IR is silent".into());
    }
    let leading_trim = lead_trim(&mut ch, opt);
    if opt.minimum_phase {
        ch = ch.iter().map(|c| dsp::minimum_phase(c)).collect();
    }
    let len = trim_and_fade(&mut ch, opt);
    let kept: f64 = ch.iter().map(|c| dsp::energy(c)).sum::<f64>() / total;
    let kept = kept.min(1.0);
    let gain = norm_gain(&ch, opt.normalisation) * 10f64.powf(opt.gain_db / 20.0);
    let report = IrReport {
        source_rate: wav.sample_rate,
        source_length,
        resampled_length,
        leading_trim,
        length: len,
        kept_energy: kept,
        loss_db: loss_db(1.0 - kept),
        applied_gain_db: 20.0 * gain.log10(),
        channels: ch.len(),
    };
    let channels: Vec<Vec<f32>> = ch
        .iter()
        .map(|c| c.iter().map(|&v| (v * gain) as f32).collect())
        .collect();
    let ir = Ir {
        header: header(wav, opt, &report),
        channels,
        meta: labels.meta,
        provenance: labels.provenance,
    };
    Ok((ir, report))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wav;

    fn labels() -> Labels {
        Labels {
            meta: Meta::new(),
            provenance: prov(),
        }
    }

    fn prov() -> Provenance {
        Provenance {
            spdx: "CC0-1.0".into(),
            redistributable: true,
            ..Default::default()
        }
    }

    /// A self-generated synthetic "cabinet": two-pole resonance with exponential decay.
    pub fn synthetic_ir(fs: f64, n: usize, delay: usize) -> Vec<f64> {
        let mut v = vec![0.0; n];
        for (i, x) in v.iter_mut().enumerate().skip(delay) {
            let t = (i - delay) as f64 / fs;
            *x = (-t * 400.0).exp() * (2.0 * std::f64::consts::PI * 2500.0 * t).sin()
                + 0.3 * (-t * 900.0).exp() * (2.0 * std::f64::consts::PI * 700.0 * t).cos();
        }
        v
    }

    // TRLC-LINKS: REQ-SND-324
    #[test]
    fn full_pipeline_44k1_stereo_24bit() {
        let l = synthetic_ir(44_100.0, 8000, 30);
        let r: Vec<f64> = l.iter().map(|x| 0.5 * x).collect();
        let b = wav::write(
            &wav::WavFormat {
                rate: 44_100,
                bits: 24,
                float: false,
                extensible: false,
            },
            &[l, r],
        );
        let w = wav::parse(&b).unwrap();
        let opt = IrOptions {
            tail_db: Some(60.0),
            lead_trim_db: Some(40.0),
            fade_length: 64,
            ..Default::default()
        };
        let (ir, rep) = convert(&w, &opt, labels()).unwrap();
        assert_eq!(
            rep.resampled_length,
            (8000.0f64 * 48_000.0 / 44_100.0).ceil() as usize
        );
        assert!(
            rep.leading_trim >= 30 && rep.leading_trim <= 36,
            "{}",
            rep.leading_trim
        );
        assert!(rep.length < rep.resampled_length);
        // Tail trim at -60 dB, the fade and the lead trim (which also cuts the resampler's
        // pre-ringing before the onset) together lose a few millionths of the energy.
        assert!(
            rep.loss_db < -45.0 && rep.loss_db > -90.0,
            "{}",
            rep.loss_db
        );
        let e: f64 = ir
            .channels
            .iter()
            .map(|c| c.iter().map(|&v| (v as f64).powi(2)).sum::<f64>())
            .sum::<f64>()
            / 2.0;
        assert!((e - 1.0).abs() < 1e-4, "energy {e}");
        let bytes = ir.to_bytes().unwrap();
        let back = Ir::from_bytes(&bytes).unwrap();
        back.check_for_unit().unwrap();
        assert_eq!(back.header.source_rate, 44_100);
    }

    // TRLC-LINKS: REQ-SND-324
    #[test]
    fn minimum_phase_reduces_trim_loss() {
        // A pre-ringing IR: energy late in time, so min phase allows a shorter IR.
        let fs = 48_000.0;
        let mut x = synthetic_ir(fs, 4000, 0);
        x.reverse();
        let w = Wav {
            sample_rate: 48_000,
            bits: 32,
            float: true,
            channels: vec![x],
        };
        let base = IrOptions {
            tail_db: None,
            max_length: 1000,
            normalisation: Normalisation::None,
            ..Default::default()
        };
        let (_, a) = convert(&w, &base, labels()).unwrap();
        let mp = IrOptions {
            minimum_phase: true,
            ..base
        };
        let (ir, b) = convert(&w, &mp, labels()).unwrap();
        assert!(
            b.kept_energy > 0.99 && a.kept_energy < 0.5,
            "{} {}",
            a.kept_energy,
            b.kept_energy
        );
        assert_eq!(ir.header.phase, Phase::Minimum);
    }

    // TRLC-LINKS: REQ-SND-324
    #[test]
    fn a_filter_is_as_loud_at_any_rate() {
        for rate in [44_100u32, 48_000, 96_000, 192_000] {
            let fs = rate as f64;
            let w = Wav {
                sample_rate: rate,
                bits: 32,
                float: true,
                // a low pass of gain 1 at 0 Hz
                channels: vec![(0..rate / 10)
                    .map(|i| 200.0 / fs * (-200.0 * i as f64 / fs).exp())
                    .collect()],
            };
            let opt = IrOptions {
                normalisation: Normalisation::None,
                max_length: 8192,
                ..Default::default()
            };
            let (ir, _) = convert(&w, &opt, labels()).unwrap();
            let sum: f64 = ir.channels[0].iter().map(|&v| v as f64).sum();
            assert!((sum - 1.0).abs() < 0.02, "{rate}: {sum}");
        }
    }

    // TRLC-LINKS: REQ-SND-324
    #[test]
    fn channel_rules() {
        let w = Wav {
            sample_rate: 48_000,
            bits: 16,
            float: false,
            channels: vec![vec![0.5; 10]; 4],
        };
        assert!(convert(&w, &IrOptions::default(), labels()).is_err());
        let o = IrOptions {
            mono: true,
            ..Default::default()
        };
        assert_eq!(convert(&w, &o, labels()).unwrap().0.channels.len(), 1);
        let o = IrOptions {
            channel: Some(5),
            ..Default::default()
        };
        assert!(convert(&w, &o, labels()).is_err());
        let silent = Wav {
            channels: vec![vec![0.0; 10]],
            ..w
        };
        assert!(convert(&silent, &IrOptions::default(), labels()).is_err());
    }
}
