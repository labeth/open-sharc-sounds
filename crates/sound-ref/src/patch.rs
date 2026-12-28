// ENGMODEL-OWNER-UNIT: FU-SND-REF
//! Reference patches: complete signal chains built from the blocks of this crate, processed
//! block by block in chain order exactly as the firmware engine would call the kernels
//! (architecture: docs/architecture.md; costs: docs/budgets.md "Light amp").

use crate::conv::Upols;
use crate::fx::{rbj_highpass, rbj_lowpass, rbj_peak, BiquadCascade, Block, Gate, ModDelay, Plate};
use crate::port::{Knobs, Tonestack, TubeStage, STACK_TWEED};
use crate::rng::{Rng, SignalSpec};

/// A generated cabinet-like impulse response (ours, not a capture): noise through a
/// low-pass/high-pass pair with an exponential decay and a few early reflections.
// TRLC-LINKS: REQ-SND-104, REQ-SND-108
pub fn cab_ir(n: usize, fs: f32, seed: u64) -> Vec<f32> {
    let mut r = Rng::new(seed);
    let mut f = BiquadCascade::new(vec![
        rbj_lowpass(4500.0, 0.8, fs),
        rbj_lowpass(5500.0, 0.6, fs),
        rbj_highpass(90.0, 0.7, fs),
    ]);
    let x: Vec<f32> = (0..n)
        .map(|k| {
            let t = k as f32 / fs;
            let early = if k == 0 || k == 37 || k == 91 {
                1.0
            } else {
                0.0
            };
            early + 0.6 * r.uniform(1.0) * (-t * 900.0).exp()
        })
        .collect();
    let y = f.process(&x);
    let peak = y.iter().fold(0f32, |m, v| m.max(v.abs()));
    y.iter().map(|v| 0.5 * v / peak).collect()
}

/// The "light amp": gate, two 12AX7 preamp stages, tweed-style tone stack, a power stage, a
/// 1024-tap cab IR, a 3-band EQ, chorus and plate reverb.
pub struct LightAmp {
    pub gate: Gate,
    pub pre1: TubeStage,
    pub pre2: TubeStage,
    pub tone: Tonestack,
    pub power: TubeStage,
    pub cab: Upols,
    pub ir: Vec<f32>,
    pub eq: BiquadCascade,
    pub chorus: ModDelay,
    pub plate: Plate,
}

impl LightAmp {
    // TRLC-LINKS: REQ-SND-108
    pub fn new(fs: f32, block: usize) -> LightAmp {
        let ir = cab_ir(1024, fs, 77);
        let mut plate = Plate::new(fs);
        plate.dry = 1.0;
        plate.wet = 0.25;
        LightAmp {
            gate: Gate::new(fs),
            pre1: TubeStage::new_12ax7(4.0, fs),
            pre2: TubeStage::new_12ax7(1.0, fs),
            tone: Tonestack::new(
                &STACK_TWEED,
                Knobs {
                    bass: 0.55,
                    middle: 0.5,
                    treble: 0.65,
                },
                fs as f64,
            ),
            power: TubeStage::new_12ax7(0.6, fs),
            cab: Upols::new(&ir, block),
            ir,
            eq: BiquadCascade::new(vec![
                rbj_peak((120.0, 0.8, 2.0), fs),
                rbj_peak((800.0, 1.0, -2.0), fs),
                rbj_peak((3200.0, 1.0, 1.5), fs),
            ]),
            chorus: ModDelay::chorus(fs),
            plate,
        }
    }

    /// One block (length = the cab partition size).
    // TRLC-LINKS: REQ-SND-108
    pub fn block(&mut self, x: &[f32]) -> Vec<f32> {
        let y = self.gate.process(x);
        let y = self.pre1.process(&y);
        let y = self.pre2.process(&y);
        let y = self.tone.process(&y);
        let y = self.power.process(&y);
        let y = self.cab.block(&y);
        let y = self.eq.process(&y);
        let y = self.chorus.process(&y);
        self.plate.process(&y)
    }
}

impl LightAmp {
    /// The amp and cab only (gate, preamp, tone stack, power stage, cab), for training
    /// a model of it: the part a NAM capture would cover.
    // ENGMODEL-LINKS: IF-SND-BLOCK-API, FLOW-SND-REF-NAM-TRAINING, DO-SND-BLOCK-IO
    // TRLC-LINKS: REQ-SND-108, REQ-SND-110
    pub fn amp_cab(&mut self, x: &[f32]) -> Vec<f32> {
        let b = self.cab.b;
        x.chunks(b)
            .flat_map(|c| {
                let y = self.gate.process(c);
                let y = self.pre1.process(&y);
                let y = self.pre2.process(&y);
                let y = self.tone.process(&y);
                let y = self.power.process(&y);
                self.cab.block(&y)
            })
            .collect()
    }
}

/// A guitar-like test performance (ours): plucked notes of decaying harmonics at random
/// times (60-250 ms apart), pitches (E2..E5) and velocities, with string noise at the
/// attack; `spec.n` samples at `spec.sr`.
// TRLC-LINKS: REQ-SND-109
pub fn pluck_sequence(spec: SignalSpec) -> Vec<f32> {
    GUITAR_PLUCKS.render(&spec)
}

/// A plucked-string performance style: note range, velocity and decay ranges, note length,
/// partials, attack noise, note spacing.
struct PluckStyle {
    /// Lowest note (Hz) and the range above it (semitones).
    base: f32,
    span: f32,
    /// `vel.0 + vel.1 u` and `decay.0 + decay.1 u` for a uniform `u` in 0..1.
    vel: (f32, f32),
    decay: (f32, f32),
    /// Longest note (s), attack rate (1/s).
    dur: f32,
    attack: f32,
    /// Partials 1..`partials` (exclusive), each decaying `partial_decay` faster per order.
    partials: usize,
    partial_decay: f32,
    /// Attack noise: samples, level.
    noise_len: usize,
    noise: f32,
    /// Time to the next note (s): `gap.0 + gap.1 u`.
    gap: (f32, f32),
}

const GUITAR_PLUCKS: PluckStyle = PluckStyle {
    base: 82.41,
    span: 36.0,
    vel: (0.3, 0.7),
    decay: (2.0, 6.0),
    dur: 1.5,
    attack: 800.0,
    partials: 9,
    partial_decay: 0.3,
    noise_len: 200,
    noise: 0.3,
    gap: (0.06, 0.19),
};

const BASS_PLUCKS: PluckStyle = PluckStyle {
    base: 41.2,
    span: 27.0,
    vel: (0.4, 0.6),
    decay: (1.0, 3.0),
    dur: 2.0,
    attack: 400.0,
    partials: 12,
    partial_decay: 0.25,
    noise_len: 150,
    noise: 0.2,
    gap: (0.12, 0.28),
};

/// One note of a performance: fundamental, velocity, decay rate.
struct PluckNote {
    f: f32,
    vel: f32,
    decay: f32,
}

impl PluckStyle {
    // TRLC-LINKS: REQ-SND-109
    fn render(&self, spec: &SignalSpec) -> Vec<f32> {
        let mut p = Plucker {
            style: self,
            spec,
            r: Rng::new(spec.seed),
            y: vec![0f32; spec.n],
        };
        let mut t0 = 0usize;
        while t0 < spec.n {
            t0 += p.note(t0);
        }
        p.y
    }

    /// The envelope and the partials' sum of `note` at time `t`, sample rate `fs`.
    // TRLC-LINKS: REQ-SND-109
    fn tone(&self, note: &PluckNote, t: f32, fs: f32) -> (f32, f32) {
        let env = (-t * note.decay).exp() * (1.0 - (-t * self.attack).exp());
        let mut s = 0.0;
        for h in 1..self.partials {
            let hf = note.f * h as f32;
            if hf > fs * 0.45 {
                break;
            }
            s += (-t * note.decay * h as f32 * self.partial_decay).exp() / h as f32
                * (2.0 * std::f32::consts::PI * hf * t).sin();
        }
        (env, s)
    }
}

/// A performance being rendered.
struct Plucker<'a> {
    style: &'a PluckStyle,
    spec: &'a SignalSpec,
    r: Rng,
    y: Vec<f32>,
}

impl Plucker<'_> {
    // TRLC-LINKS: REQ-SND-109
    fn u(&mut self) -> f32 {
        self.r.uniform(1.0) * 0.5 + 0.5
    }

    /// A note at sample `t0`; returns the samples to the next one.
    // TRLC-LINKS: REQ-SND-109
    fn note(&mut self, t0: usize) -> usize {
        let (st, fs, n) = (self.style, self.spec.sr, self.spec.n);
        let semis = self.u() * st.span;
        let f = st.base * 2f32.powf(semis.floor() / 12.0);
        let vel = st.vel.0 + st.vel.1 * self.u();
        let decay = st.decay.0 + st.decay.1 * self.u();
        let note = PluckNote { f, vel, decay };
        let len = n - t0;
        for i in 0..len.min((fs * st.dur) as usize) {
            let (env, mut s) = st.tone(&note, i as f32 / fs, fs);
            if i < st.noise_len {
                s += st.noise * self.r.uniform(1.0) * (1.0 - i as f32 / st.noise_len as f32);
            }
            self.y[t0 + i] += self.spec.amp * note.vel * env * s * 0.5;
        }
        (fs * (st.gap.0 + st.gap.1 * self.u())) as usize
    }
}

/// The light amp's amp section (gate, two 12AX7 preamp stages, tone stack, power stage) as
/// one engine block's parameters.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LightAmpParams {
    /// Gate opening level in dBFS (it closes 6 dB lower).
    pub gate_db: f32,
    pub pre1: f32,
    pub pre2: f32,
    /// Tone stack model: 0 tweed-style, 1 high-gain style, 2 clean-style.
    pub model: u32,
    pub bass: f32,
    pub mid: f32,
    pub treble: f32,
    pub power: f32,
}

impl LightAmpParams {
    /// Parameter order of the engine block (blocks.toml / OHPR records).
    pub const NAMES: [&'static str; 8] = [
        "gate_db", "pre1", "pre2", "model", "bass", "mid", "treble", "power",
    ];

    // TRLC-LINKS: REQ-SND-108
    pub fn to_vec(&self) -> [f32; 8] {
        [
            self.gate_db,
            self.pre1,
            self.pre2,
            self.model as f32,
            self.bass,
            self.mid,
            self.treble,
            self.power,
        ]
    }
}

/// The light amp's factory presets (ours): name, amp-section parameters, and the cab / EQ /
/// effect settings of the rest of the chain.
// TRLC-LINKS: REQ-SND-108
pub fn presets() -> Vec<(&'static str, LightAmpParams, &'static str)> {
    vec![
        (
            "Light Clean",
            LightAmpParams { gate_db: -60.0, pre1: 1.5, pre2: 0.7, model: 2, bass: 0.45, mid: 0.6, treble: 0.6, power: 0.5 },
            "cab 1024 taps; EQ +2 dB at 120 Hz, -1 dB at 800 Hz, +2 dB at 3.2 kHz; chorus on; plate wet 0.3",
        ),
        (
            "Light Crunch",
            LightAmpParams { gate_db: -34.0, pre1: 4.0, pre2: 1.0, model: 0, bass: 0.55, mid: 0.5, treble: 0.65, power: 0.6 },
            "cab 1024 taps; EQ +2 dB at 120 Hz, -2 dB at 800 Hz, +1.5 dB at 3.2 kHz; chorus off; plate wet 0.2 (the reference patch)",
        ),
        (
            "Light Lead",
            LightAmpParams { gate_db: -50.0, pre1: 8.0, pre2: 3.0, model: 1, bass: 0.6, mid: 0.4, treble: 0.7, power: 0.8 },
            "cab 1024 taps; EQ +1 dB at 120 Hz, -3 dB at 800 Hz, +2 dB at 3.2 kHz; chorus off; plate wet 0.25",
        ),
    ]
}

/// The amp section as the DSP block computes it (`c/lightamp.c`): gate levels from dB by
/// `exp2_dsp`, tone stack by [`crate::port::tonestack_dsp`].
pub struct LightAmpSection {
    pub gate: Gate,
    pub pre1: TubeStage,
    pub pre2: TubeStage,
    pub tone: Tonestack,
    pub power: TubeStage,
}

impl LightAmpSection {
    // TRLC-LINKS: REQ-SND-108
    pub fn new(p: &LightAmpParams, fs: f32) -> LightAmpSection {
        let mut gate = Gate::new(fs);
        gate.open = crate::fx::exp2_dsp(p.gate_db * 0.166_096_4);
        gate.close = gate.open * 0.501_187_2;
        let parts = [
            STACK_TWEED,
            crate::port::STACK_HIGH_GAIN,
            crate::port::STACK_CLEAN,
        ][p.model.min(2) as usize];
        LightAmpSection {
            gate,
            pre1: TubeStage::new_12ax7(p.pre1, fs),
            pre2: TubeStage::new_12ax7(p.pre2, fs),
            tone: crate::port::tonestack_dsp(
                &parts,
                Knobs {
                    bass: p.bass,
                    middle: p.mid,
                    treble: p.treble,
                },
                fs,
            ),
            power: TubeStage::new_12ax7(p.power, fs),
        }
    }

    // TRLC-LINKS: REQ-SND-108
    pub fn process(&mut self, x: &[f32]) -> Vec<f32> {
        let y = self.gate.process(x);
        let y = self.pre1.process(&y);
        let y = self.pre2.process(&y);
        let y = self.tone.process(&y);
        self.power.process(&y)
    }
}

/// A generated 4x10-style bass cab impulse response (ours, not a capture): noise with a
/// longer decay than the guitar cab, high-pass 45 Hz, a +4 dB cabinet resonance at 90 Hz, a
/// shallow dip at 1 kHz and an earlier roll-off (3.2 and 4.2 kHz low-passes), normalised to a
/// 0.5 peak.
// TRLC-LINKS: REQ-SND-104, REQ-SND-108
pub fn bass_cab_ir(n: usize, fs: f32, seed: u64) -> Vec<f32> {
    let mut r = Rng::new(seed);
    let mut f = BiquadCascade::new(vec![
        rbj_lowpass(3200.0, 0.8, fs),
        rbj_lowpass(4200.0, 0.6, fs),
        rbj_highpass(45.0, 0.7, fs),
        rbj_peak((90.0, 1.2, 4.0), fs),
        rbj_peak((1000.0, 0.9, -2.5), fs),
    ]);
    let x: Vec<f32> = (0..n)
        .map(|k| {
            let t = k as f32 / fs;
            let early = if k == 0 || k == 53 || k == 131 {
                1.0
            } else {
                0.0
            };
            early + 0.6 * r.uniform(1.0) * (-t * 600.0).exp()
        })
        .collect();
    let y = f.process(&x);
    let peak = y.iter().fold(0f32, |m, v| m.max(v.abs()));
    y.iter().map(|v| 0.5 * v / peak).collect()
}

/// Our tweed-style bass amp (reference for training a bass NAM model): 30 Hz high-pass,
/// compressor, a low-gain 12AX7 stage, the tweed-style tone stack voiced for bass, a 12AX7
/// power stage and the 4x10-style bass cab ([`bass_cab_ir`], 1024 taps).
pub struct BassAmp {
    pub hp: BiquadCascade,
    pub comp: crate::fx::Compressor,
    pub pre: TubeStage,
    pub tone: Tonestack,
    pub power: TubeStage,
    pub cab: Upols,
}

impl BassAmp {
    // TRLC-LINKS: REQ-SND-108
    pub fn new(fs: f32, block: usize) -> BassAmp {
        let mut comp = crate::fx::Compressor::new(fs);
        comp.thresh_db = -24.0;
        comp.ratio = 3.0;
        comp.makeup_db = 4.0;
        BassAmp {
            hp: BiquadCascade::new(vec![rbj_highpass(30.0, 0.7, fs)]),
            comp,
            pre: TubeStage::new_12ax7(2.0, fs),
            tone: Tonestack::new(
                &STACK_TWEED,
                Knobs {
                    bass: 0.75,
                    middle: 0.4,
                    treble: 0.45,
                },
                fs as f64,
            ),
            power: TubeStage::new_12ax7(0.5, fs),
            cab: Upols::new(&bass_cab_ir(1024, fs, 41), block),
        }
    }

    // ENGMODEL-LINKS: IF-SND-BLOCK-API, FLOW-SND-REF-NAM-TRAINING, DO-SND-BLOCK-IO
    // TRLC-LINKS: REQ-SND-108
    pub fn process(&mut self, x: &[f32]) -> Vec<f32> {
        let b = self.cab.b;
        x.chunks(b)
            .flat_map(|c| {
                let y = self.hp.process(c);
                let y = self.comp.process(&y);
                let y = self.pre.process(&y);
                let y = self.tone.process(&y);
                let y = self.power.process(&y);
                self.cab.block(&y)
            })
            .collect()
    }
}

/// A bass-guitar-like test performance (ours): plucked notes from E1 to G3 (41-196 Hz) with
/// slower decays than [`pluck_sequence`], 120-400 ms apart.
// TRLC-LINKS: REQ-SND-109
pub fn bass_pluck_sequence(spec: SignalSpec) -> Vec<f32> {
    BASS_PLUCKS.render(&spec)
}

/// Our high-headroom clean amp: one low-gain 12AX7 stage, the clean-style tone stack (scooped
/// mid, bright), a lightly driven power stage and the generated 2x12 open-back cab.
pub struct CleanAmp {
    pub pre: TubeStage,
    pub tone: Tonestack,
    pub power: TubeStage,
    pub cab: Upols,
    /// Output level, so that the amp's output sits near the light amp's (rms about 0.15..0.4).
    pub level: f32,
}

impl CleanAmp {
    // TRLC-LINKS: REQ-SND-108
    pub fn new(fs: f32, block: usize) -> CleanAmp {
        let spec = crate::cabs::CABS
            .iter()
            .find(|c| c.id == "cab-2x12-open")
            .expect("cab");
        CleanAmp {
            pre: TubeStage::new_12ax7(1.0, fs),
            tone: Tonestack::new(
                &crate::port::STACK_CLEAN,
                Knobs {
                    bass: 0.5,
                    middle: 0.4,
                    treble: 0.7,
                },
                fs as f64,
            ),
            power: TubeStage::new_12ax7(0.3, fs),
            cab: Upols::new(&crate::cabs::cab(spec, 1024, fs), block),
            level: 8.0,
        }
    }

    // ENGMODEL-LINKS: IF-SND-BLOCK-API, FLOW-SND-REF-NAM-TRAINING, DO-SND-BLOCK-IO
    // TRLC-LINKS: REQ-SND-108
    pub fn process(&mut self, x: &[f32]) -> Vec<f32> {
        let b = self.cab.b;
        x.chunks(b)
            .flat_map(|c| {
                let y = self.pre.process(c);
                let y = self.tone.process(&y);
                let y = self.power.process(&y);
                let mut y = self.cab.block(&y);
                y.iter_mut().for_each(|v| *v *= self.level);
                y
            })
            .collect()
    }
}

/// Our high-gain amp: noise gate, a 120 Hz high-pass for a tight low end, three 12AX7 stages
/// with 100 Hz coupling high-passes between them, the modern high-gain style tone stack, a
/// driven power stage and the generated 4x12 closed-back cab.
pub struct HighGainAmp {
    pub gate: Gate,
    pub tight: BiquadCascade,
    pub stages: Vec<TubeStage>,
    pub couple: Vec<BiquadCascade>,
    pub tone: Tonestack,
    pub power: TubeStage,
    pub cab: Upols,
    /// Output level (see [`CleanAmp::level`]).
    pub level: f32,
}

impl HighGainAmp {
    // TRLC-LINKS: REQ-SND-108
    pub fn new(fs: f32, block: usize) -> HighGainAmp {
        let spec = crate::cabs::CABS
            .iter()
            .find(|c| c.id == "cab-4x12-closed")
            .expect("cab");
        let mut gate = Gate::new(fs);
        gate.open = 0.01;
        gate.close = 0.005;
        HighGainAmp {
            gate,
            tight: BiquadCascade::new(vec![rbj_highpass(120.0, 0.7, fs)]),
            stages: vec![
                TubeStage::new_12ax7(6.0, fs),
                TubeStage::new_12ax7(4.0, fs),
                TubeStage::new_12ax7(2.0, fs),
            ],
            couple: (0..2)
                .map(|_| BiquadCascade::new(vec![rbj_highpass(100.0, 0.7, fs)]))
                .collect(),
            tone: Tonestack::new(
                &crate::port::STACK_HIGH_GAIN,
                Knobs {
                    bass: 0.45,
                    middle: 0.6,
                    treble: 0.7,
                },
                fs as f64,
            ),
            power: TubeStage::new_12ax7(0.8, fs),
            cab: Upols::new(&crate::cabs::cab(spec, 1024, fs), block),
            level: 0.2,
        }
    }

    // ENGMODEL-LINKS: IF-SND-BLOCK-API, FLOW-SND-REF-NAM-TRAINING, DO-SND-BLOCK-IO
    // TRLC-LINKS: REQ-SND-108
    pub fn process(&mut self, x: &[f32]) -> Vec<f32> {
        let b = self.cab.b;
        x.chunks(b)
            .flat_map(|c| {
                let mut y = self.gate.process(c);
                y = self.tight.process(&y);
                for k in 0..self.stages.len() {
                    y = self.stages[k].process(&y);
                    if k < self.couple.len() {
                        y = self.couple[k].process(&y);
                    }
                }
                let y = self.tone.process(&y);
                let y = self.power.process(&y);
                let mut y = self.cab.block(&y);
                y.iter_mut().for_each(|v| *v *= self.level);
                y
            })
            .collect()
    }
}

// Manual Debug: the cab convolver, filters and gate hold sample state that is not worth printing.
impl std::fmt::Debug for CleanAmp {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CleanAmp")
            .field("tone", &self.tone)
            .field("level", &self.level)
            .finish_non_exhaustive()
    }
}

impl std::fmt::Debug for HighGainAmp {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HighGainAmp")
            .field("stages", &self.stages.len())
            .field("tone", &self.tone)
            .field("level", &self.level)
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod amp_tests {
    use super::*;

    fn sine(hz: f32, amp: f32, n: usize) -> Vec<f32> {
        (0..n)
            .map(|i| amp * (2.0 * std::f32::consts::PI * hz * i as f32 / 48000.0).sin())
            .collect()
    }

    fn rms(y: &[f32]) -> f32 {
        let t = &y[y.len() / 2..];
        (t.iter().map(|v| v * v).sum::<f32>() / t.len() as f32).sqrt()
    }

    /// The clean amp keeps headroom: a hard pick stays nearly linear (little gain compression
    /// between a soft and a hard 440 Hz tone), where the high-gain amp compresses heavily.
    // TRLC-LINKS: REQ-SND-108
    #[test]
    fn clean_has_headroom_high_gain_compresses() {
        let n = 24000;
        let ratio = |f: &dyn Fn(&[f32]) -> Vec<f32>| {
            rms(&f(&sine(440.0, 0.5, n))) / rms(&f(&sine(440.0, 0.05, n)))
        };
        let clean = ratio(&|x| CleanAmp::new(48000.0, 32).process(x));
        let hg = ratio(&|x| HighGainAmp::new(48000.0, 32).process(x));
        // linear would be 10 (20 dB)
        assert!(clean > 6.0, "clean amp compresses: {clean}");
        assert!(hg < 2.0, "high-gain amp barely compresses: {hg}");
    }

    /// Tight low end: relative to 400 Hz, a low-E fundamental (82 Hz) comes out of the
    /// high-gain amp much weaker than out of the clean amp.
    // TRLC-LINKS: REQ-SND-108
    #[test]
    fn high_gain_low_end_is_tight() {
        let n = 24000;
        let rel = |f: &dyn Fn(&[f32]) -> Vec<f32>| {
            rms(&f(&sine(82.0, 0.02, n))) / rms(&f(&sine(400.0, 0.02, n)))
        };
        let clean = rel(&|x| CleanAmp::new(48000.0, 32).process(x));
        let hg = rel(&|x| HighGainAmp::new(48000.0, 32).process(x));
        assert!(hg < 0.5 * clean, "low end: high-gain {hg}, clean {clean}");
    }

    // TRLC-LINKS: REQ-SND-108
    #[test]
    fn output_levels_are_sane() {
        let x = crate::di::performance(crate::di::Instrument::Guitar, 6.0, 3);
        for y in [
            CleanAmp::new(48000.0, 32).process(&x),
            HighGainAmp::new(48000.0, 32).process(&x),
        ] {
            assert!(y.iter().all(|v| v.is_finite()));
            let r = rms(&y);
            assert!((0.05..0.8).contains(&r), "rms {r}");
        }
    }
}
