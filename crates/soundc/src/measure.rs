// ENGMODEL-OWNER-UNIT: FU-SND-SOUNDC
//! The most cycles a module takes for a block: at its default settings, then with random
//! settings that all change at once, with all voices sounding.

use crate::sim::{Runner, BLOCK};
use crate::{Diagnostic, Progress, Severity};
use soundpack::dspx::Image;
use soundpack::limits;
use soundpack::module::{Module, MAX_IR_SAMPLES, PF_INT, PF_IR, PF_MODEL, PF_SMOOTH, PF_TEMPO};

/// EV_NOTE_ON and EV_NOTE_OFF of block.h, and the bit of notes in a module's events.
const NOTE_ON: u32 = 1;
const NOTE_OFF: u32 = 2;
const NOTES: u32 = 1 << NOTE_ON;

/// Notes struck in one block (as many as an instrument has voices at most), and the blocks in
/// which that happens, one range of keys after the other: a drum kit has keys in all of them.
const CHORD: u32 = 16;
const CHORDS: usize = 5;
const LOWEST: u32 = 24;

/// What [`enter`] found.
#[derive(Debug, Clone, Default)]
pub struct Report {
    /// Most cycles of a block with everything the engine calls for it.
    pub cycles_max: u32,
    /// Mean at the default settings.
    pub cycles_mean: u32,
    /// Cycles with an impulse response, and what the unit counts, if that is less.
    pub over_item: Option<[u32; 2]>,
    /// Most cycles of a call of idle.
    pub idle_max: u32,
    pub state_ext: u32,
    /// Largest output sample at the default settings.
    pub peak: f32,
    pub diagnostics: Vec<Diagnostic>,
}

/// A deterministic generator (xorshift).
struct Rng(u32);

impl Rng {
    // TRLC-LINKS: REQ-SND-620
    fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0
    }
    /// 0..1
    // TRLC-LINKS: REQ-SND-620
    fn unit(&mut self) -> f32 {
        (self.next() >> 8) as f32 / (1 << 24) as f32
    }
}

/// A plucked string of 110 Hz with noise, amplitude about 0.5; the same on every channel.
// TRLC-LINKS: REQ-SND-620
pub fn test_signal_n(blocks: usize, block_size: usize) -> Vec<Vec<f32>> {
    let mut rng = Rng(0x1234_5678);
    (0..blocks)
        .map(|b| {
            (0..block_size)
                .map(|i| {
                    let n = b * block_size + i;
                    let t = (n % 24000) as f32 / 48000.0;
                    let phase = 2.0 * std::f32::consts::PI * 110.0 * t;
                    let string: f32 = (1..8)
                        .map(|h| (phase * h as f32).sin() / h as f32 * (-t * h as f32 * 3.0).exp())
                        .sum();
                    0.3 * string + 0.02 * (rng.unit() - 0.5)
                })
                .collect()
        })
        .collect()
}

/// A plucked string of 110 Hz with noise, amplitude about 0.5; the same on every channel.
// TRLC-LINKS: REQ-SND-620
pub fn test_signal(blocks: usize) -> Vec<[f32; BLOCK]> {
    test_signal_n(blocks, BLOCK)
        .into_iter()
        .map(|v| {
            let mut a = [0.0; BLOCK];
            a.copy_from_slice(&v);
            a
        })
        .collect()
}

/// Runs of a measurement: blocks at the default settings, random settings, blocks of each.
const DEFAULT_BLOCKS: usize = 250;
const SETTINGS: usize = 40;
const SETTING_BLOCKS: usize = 32;
/// Blocks of a smoothed parameter's ramp, as in the engine (20 ms).
const RAMP_BLOCKS: usize = 30;
/// Blocks at the default settings with an impulse response: a room reads one of 3 s in 1125 blocks.
const RESPONSE_BLOCKS: usize = 1500;

/// Tells who asked for the measurement how far it is.
struct Steps {
    /// Blocks run, and blocks to run.
    done: usize,
    all: usize,
    on: Progress,
}

impl Steps {
    // TRLC-LINKS: REQ-SND-730
    fn next(&mut self) {
        self.done += 1;
        (self.on)(self.done, self.all);
    }
}

struct Measure<'a> {
    m: &'a Module,
    /// The one of its images that runs.
    image: &'a Image,
    r: Runner,
    rng: Rng,
    /// Where the parameters are, and where their ramps end.
    values: Vec<f32>,
    targets: Vec<f32>,
    steps: &'a mut Steps,
}

impl Measure<'_> {
    /// The notes of block `k` of a run: a chord in each of the first blocks, which are released
    /// in as many blocks from the middle of the run (`length` blocks).
    // TRLC-LINKS: REQ-SND-620
    fn play(&mut self, k: usize, length: usize) -> Result<(), String> {
        if self.image.events & NOTES == 0 {
            return Ok(());
        }
        let (kind, chord) = match k.checked_sub(length / 2) {
            Some(c) => (NOTE_OFF, c),
            None => (NOTE_ON, k),
        };
        if chord >= CHORDS {
            return Ok(());
        }
        let first = LOWEST + chord as u32 * CHORD;
        for note in first..first + CHORD {
            let velocity = 0.6 + 0.4 * self.rng.unit();
            self.r.event(kind, &[note, velocity.to_bits()])?;
        }
        Ok(())
    }

    /// A random value; the ends of the range come often.
    // TRLC-LINKS: REQ-SND-620
    fn random(&mut self, k: usize) -> f32 {
        let p = &self.m.params[k];
        let x = match self.rng.next() % 6 {
            0 => 0.0,
            1 => 1.0,
            _ => self.rng.unit(),
        };
        let v = p.min + (p.max - p.min) * x;
        if p.flags & PF_INT != 0 {
            v.round()
        } else {
            v.clamp(p.min, p.max)
        }
    }

    /// New settings at block `k` of a run: ramps of the smoothed parameters, as in the engine.
    // TRLC-LINKS: REQ-SND-620
    fn change(&mut self, k: usize) -> Result<(), String> {
        let written = PF_TEMPO | PF_IR | PF_MODEL;
        for p in 0..self.m.params.len() {
            let flags = self.m.params[p].flags;
            if flags & written != 0 {
                continue;
            }
            if k == 0 {
                self.targets[p] = self.random(p);
            }
            let left = match flags & PF_SMOOTH {
                0 => 1,
                _ => RAMP_BLOCKS.saturating_sub(k).max(1),
            };
            // (exact at the end of the ramp)
            let rest = (self.targets[p] - self.values[p]) * (left - 1) as f32 / left as f32;
            self.values[p] = self.targets[p] - rest;
            self.r.param(p, self.values[p])?;
        }
        Ok(())
    }

    /// One block: its cycles with the calls before it, and its peak.
    // TRLC-LINKS: REQ-SND-620
    fn block(&mut self, input: &[f32]) -> Result<(u32, f32), String> {
        let out = self.r.process_n(&[input; 4])?;
        let cycles = u32::try_from(self.r.take_cycles()).unwrap_or(u32::MAX);
        self.steps.next();
        let samples = out.iter().flatten();
        if samples.clone().all(|x| x.is_finite()) {
            return Ok((cycles, samples.fold(0.0, |a, x| a.max(x.abs()))));
        }
        let label = |k: usize| {
            let l = self.m.labels().into_iter().find(|(_, p)| *p == k);
            l.map_or(format!("parameter {k}"), |(l, _)| l)
        };
        let v = self.values.iter().enumerate();
        let v: Vec<String> = v.map(|(k, x)| format!("{}={x}", label(k))).collect();
        Err(format!("the output is not a number with {}", v.join(", ")))
    }

    /// The runs again with the longest response the module plays in each of its `params` that take
    /// one; the largest output sample.
    // TRLC-LINKS: REQ-SND-071
    fn loaded(
        &mut self,
        signal: &[Vec<f32>],
        params: &[usize],
        rep: &mut Report,
    ) -> Result<f32, String> {
        self.r.load_response(match self.m.ir_samples {
            0 => MAX_IR_SAMPLES,
            samples => samples,
        });
        for p in params {
            self.r.param(*p, 1.0)?;
        }
        for s in signal.iter().cycle().take(RESPONSE_BLOCKS) {
            rep.cycles_max = rep.cycles_max.max(self.block(s)?.0);
        }
        self.at_random(signal, rep)
    }

    // TRLC-LINKS: REQ-SND-620
    fn at_defaults(&mut self, signal: &[Vec<f32>]) -> Result<Report, String> {
        let mut rep = Report::default();
        let mut sum = 0u64;
        for (k, s) in signal.iter().enumerate() {
            self.play(k % (DEFAULT_BLOCKS / 2), DEFAULT_BLOCKS / 2)?;
            let (c, p) = self.block(s)?;
            rep.cycles_max = rep.cycles_max.max(c);
            rep.peak = rep.peak.max(p);
            sum += u64::from(c);
        }
        rep.cycles_mean = (sum / signal.len() as u64) as u32;
        Ok(rep)
    }

    /// Enters the cycles of random settings into the report; the largest output sample.
    // TRLC-LINKS: REQ-SND-620
    fn at_random(&mut self, signal: &[Vec<f32>], rep: &mut Report) -> Result<f32, String> {
        let mut loudest = 0.0f32;
        for (k, s) in signal
            .iter()
            .cycle()
            .take(SETTINGS * SETTING_BLOCKS)
            .enumerate()
        {
            self.change(k % SETTING_BLOCKS)?;
            self.play(k % SETTING_BLOCKS, SETTING_BLOCKS)?;
            let (c, p) = self.block(s)?;
            rep.cycles_max = rep.cycles_max.max(c);
            loudest = loudest.max(p);
        }
        Ok(loudest)
    }
}

/// The parameters that take an impulse response.
// TRLC-LINKS: REQ-SND-071
fn responses(m: &Module) -> Vec<usize> {
    let takes = |k: &usize| m.params[*k].flags & PF_IR != 0;
    (0..m.params.len()).filter(takes).collect()
}

/// Blocks that the measurement of one image takes.
// TRLC-LINKS: REQ-SND-730
fn blocks(m: &Module) -> usize {
    let random = SETTINGS * SETTING_BLOCKS;
    match responses(m).len() {
        0 => DEFAULT_BLOCKS + random,
        _ => DEFAULT_BLOCKS + random + RESPONSE_BLOCKS + random,
    }
}

/// Measures a module, on both DSPs if it has both, and enters the figures into it; the report of the
/// part that takes more cycles, with the notes of both. Tells `on` of each block.
// TRLC-LINKS: REQ-SND-620, REQ-SND-076
pub fn enter(m: &mut Module, on: Progress) -> Result<Report, String> {
    let mut steps = Steps {
        done: 0,
        all: m.parts().count() * blocks(m),
        on,
    };
    let reports = m.parts().map(|i| part(m, i, &mut steps));
    let reports = reports.collect::<Result<Vec<_>, _>>()?;
    let images = std::iter::once(&mut m.image).chain(&mut m.second);
    for (image, r) in images.zip(&reports) {
        image.state_ext = image.state_ext.max(r.state_ext);
    }
    let most = reports.into_iter().reduce(both).unwrap_or_default();
    m.cycles = most.cycles_max;
    Ok(most)
}

/// The report of the part with more cycles; its notes are those of both, each with its DSP.
// TRLC-LINKS: REQ-SND-076
fn both(first: Report, second: Report) -> Report {
    let of = |dsp: u32, r: &Report| {
        let mut notes = r.diagnostics.clone();
        notes
            .iter_mut()
            .for_each(|d| d.message = format!("DSP {dsp}: {}", d.message));
        notes
    };
    let diagnostics = [of(1, &first), of(2, &second)].concat();
    let over_item = first.over_item.or(second.over_item);
    let idle_max = first.idle_max.max(second.idle_max);
    let most = match first.cycles_max > second.cycles_max {
        true => first,
        false => second,
    };
    Report {
        over_item,
        idle_max,
        diagnostics,
        ..most
    }
}

/// Measures one of the images of a module.
// ENGMODEL-LINKS: DO-SND-MODULE-REPORT
// TRLC-LINKS: REQ-SND-620
fn part(m: &Module, image: &Image, steps: &mut Steps) -> Result<Report, String> {
    let values: Vec<f32> = m.params.iter().map(|p| p.default).collect();
    let mut x = Measure {
        m,
        image,
        r: Runner::part(m, image)?,
        rng: Rng(0x9E37_79B9),
        targets: values.clone(),
        values,
        steps,
    };
    let params = responses(m);
    let signal = test_signal_n(DEFAULT_BLOCKS, m.block_size() as usize);
    let mut rep = x.at_defaults(&signal)?;
    let loudest = x.at_random(&signal, &mut rep)?;
    let mut loaded = Report::default();
    let loudest = match params.len() {
        0 => loudest,
        _ => loudest.max(x.loaded(&signal, &params, &mut loaded)?),
    };
    let counted = rep.cycles_max + params.len() as u32 * limits::IR_CYCLES;
    rep.over_item = (loaded.cycles_max > counted).then_some([loaded.cycles_max, counted]);
    rep.state_ext = x.r.external();
    x.r.state_is_all()?;
    x.r.reset()?;
    rep.idle_max = x.r.idle_max;
    rep.diagnostics = remarks(&rep, &x, loudest);
    Ok(rep)
}

// TRLC-LINKS: REQ-SND-621
fn remarks(rep: &Report, x: &Measure<'_>, loudest: f32) -> Vec<Diagnostic> {
    let m = x.m;
    let block_budget = limits::BLOCK as f32 * m.block_size() as f32 / Module::DEFAULT_BLOCK as f32;
    let share = 100.0 * rep.cycles_max as f32 / block_budget;
    let mut v = vec![Diagnostic::new(
        Severity::Info,
        format!(
            "{} cycles per block at most ({share:.1} % of a DSP), {} on average at the default settings",
            rep.cycles_max, rep.cycles_mean
        ),
    )];
    let plays = |flag: u32| m.params.iter().any(|p| p.flags & flag != 0);
    let added = [
        plays(PF_MODEL).then(|| "a neural model adds the cycles of its shape".to_string()),
        plays(PF_IR).then(|| format!("an impulse response adds {}", limits::IR_CYCLES)),
    ];
    for item in added.into_iter().flatten() {
        v.push(Diagnostic::new(
            Severity::Info,
            format!("{item} (not in the cycles per block)"),
        ));
    }
    let mut warn = |m: String| v.push(Diagnostic::new(Severity::Warning, m));
    if rep.peak < 1e-4 && m.emits == 0 {
        warn("silent at the default settings".into());
    }
    // (an instrument plays a chord with all its voices)
    let limit = if x.image.events & NOTES != 0 {
        4.0
    } else {
        1.5
    };
    if rep.peak > limit || loudest > 4.0 * limit {
        warn(format!(
            "loud: peak {:.1} at the default settings, {loudest:.1} at others (full scale is 1)",
            rep.peak
        ));
    }
    v
}
