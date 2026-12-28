// ENGMODEL-OWNER-UNIT: FU-SND-CONV
//! Factory patches: complete chains as a user would pick them, built from the factory content
//! (our NAM models, cab IRs, drum kits, synth preset banks) and written as the host
//! firmware's preset file `OHPR` (soundpack::ohpr; docs/formats.md §11).
//!
//! Blocks are host block types with their parameters set by name; the names, ranges and order
//! are the firmware's tables pinned in `data/fw-blocks.txt` (host
//! `ohfw-app/src/blocks.rs` TYPES with the engine's `dsp/proto/blocks.toml` parameters).
//! Content is referenced by library item id, the first 16 bytes of the item's SHA-256. Names
//! are generic (REQ-SND-052). The tests below encode and decode every patch and check the
//! items that it names; none of them plays a patch.

use soundpack::ohpr::{self, Block, Mode, Patch, Pattern, Strip, SynthHead};
use std::collections::BTreeMap;

pub const FW_BLOCKS: &str = include_str!("../data/fw-blocks.txt");

/// One host block type of the pinned table.
#[derive(Clone, Debug)]
pub struct HostType {
    pub id: u16,
    pub engine: u16,
    pub name: String,
    /// (name, min, max, default) in parameter order.
    pub params: Vec<(String, f32, f32, f32)>,
}

/// A block-type line of the pinned table: `0xID ENGINE "name" ...`, after the `0x`.
// TRLC-LINKS: REQ-SND-341
fn type_line(rest: &str) -> HostType {
    let mut it = rest.splitn(3, ' ');
    let id = u16::from_str_radix(it.next().unwrap(), 16).expect("host id");
    let engine = it.next().unwrap().parse().expect("engine type");
    let name = it
        .next()
        .unwrap()
        .split('"')
        .nth(1)
        .unwrap_or("")
        .to_string();
    HostType {
        id,
        engine,
        name,
        params: Vec::new(),
    }
}

/// A parameter line of the pinned table: `name min max default ...`.
// TRLC-LINKS: REQ-SND-341
fn param_line(l: &str) -> (String, f32, f32, f32) {
    let f: Vec<&str> = l.split_whitespace().collect();
    let num = |s: &str| s.parse::<f32>().expect("number");
    match f.as_slice() {
        [n, lo, hi, d, ..] => (n.to_string(), num(lo), num(hi), num(d)),
        _ => panic!("pinned block table: bad parameter line {l:?}"),
    }
}

// TRLC-LINKS: REQ-SND-341
pub fn host_types() -> Vec<HostType> {
    let mut v: Vec<HostType> = Vec::new();
    for l in FW_BLOCKS.lines() {
        if l.starts_with('#') || l.trim().is_empty() {
            continue;
        }
        if let Some(rest) = l.strip_prefix("0x") {
            v.push(type_line(rest));
        } else {
            v.last_mut()
                .expect("parameter before a block")
                .params
                .push(param_line(l));
        }
    }
    v
}

/// Content a patch refers to, by factory file id, and its library item id.
pub type Items = BTreeMap<String, [u8; 16]>;

// TRLC-LINKS: REQ-SND-341
fn host_type(types: &[HostType], id: u16) -> Result<&HostType, String> {
    types
        .iter()
        .find(|t| t.id == id)
        .ok_or_else(|| format!("no host block type 0x{id:04x}"))
}

/// A block of host type `t` on DSP `dsp` with defaults, then `set` (raw values, by engine
/// parameter name). Unknown names and out-of-range values are errors.
// TRLC-LINKS: REQ-SND-341
fn blk(t: &HostType, dsp: u8, set: &[(&str, f32)]) -> Result<Block, String> {
    let mut params: Vec<f32> = t.params.iter().map(|p| p.3).collect();
    for &(n, x) in set {
        let i = t
            .params
            .iter()
            .position(|p| p.0 == n)
            .ok_or_else(|| format!("{}: no parameter {n}", t.name))?;
        let (_, lo, hi, _) = t.params.get(i).cloned().unwrap_or_default();
        if !(lo..=hi).contains(&x) {
            return Err(format!("{}: {n} = {x} outside {lo}..{hi}", t.name));
        }
        if let Some(p) = params.get_mut(i) {
            *p = x;
        }
    }
    Ok(Block {
        type_id: t.id,
        dsp,
        on: true,
        item: [0; 16],
        params,
    })
}

/// Our NAM models are amp-and-cab models (their reference amps end in a cab IR), so a patch puts
/// no cab block after them; algorithmic amps get one.
///
/// RMS a NAM block's output is set to (about -26 dBFS: amp models have crest factors up to
/// 14, and the cab, delay and reverb after them add up; the patch trims add or take from it).
pub const NAM_OUT_RMS: f32 = 0.05;

/// The NAM block `level` (dB) that brings model `file` (crate::cli::FACTORY_MODELS) to
/// [`NAM_OUT_RMS`] on 4 s of generated DI for its instrument (sound_ref::di; bass models get
/// bass DI), so patch levels follow a retrained model.
// TRLC-LINKS: REQ-SND-341
pub fn nam_level(file: &str) -> Result<f32, String> {
    use sound_ref::di::{performance, Instrument};
    let (_, _, json) = crate::cli::FACTORY_MODELS
        .iter()
        .find(|(f, _, _)| *f == file)
        .ok_or_else(|| format!("no factory model {file}"))?;
    let m = sound_ref::nam::Model::from_json(json)?;
    let inst = if file.starts_with("bass") {
        Instrument::Bass
    } else {
        Instrument::Guitar
    };
    let x = performance(inst, 4.0, 5);
    let y = match &m.arch {
        sound_ref::nam::Arch::WaveNet(w) => w.process(&mut w.warm_state(false), &x, false),
        _ => return Err(format!("{file}: not a WaveNet")),
    };
    let rms = (y.iter().map(|v| v * v).sum::<f32>() / y.len() as f32)
        .sqrt()
        .max(1e-6);
    Ok((20.0 * (NAM_OUT_RMS / rms).log10()).clamp(-40.0, 12.0))
}

// TRLC-LINKS: REQ-SND-341
fn with_item(mut b: Block, items: &Items, file: &str) -> Result<Block, String> {
    b.item = *items
        .get(file)
        .ok_or_else(|| format!("no factory item {file}"))?;
    Ok(b)
}

// TRLC-LINKS: REQ-SND-341
fn pattern(steps: u8, hits: &[(usize, &[usize], u8)]) -> Pattern {
    let mut vel = [[0u8; ohpr::MAX_STEPS]; ohpr::DRUM_VOICES];
    let each_hit = hits
        .iter()
        .flat_map(|&(voice, at, v)| at.iter().map(move |&s| (voice, s, v)));
    for (voice, s, v) in each_hit {
        if let Some(c) = vel.get_mut(voice).and_then(|r| r.get_mut(s)) {
            *c = v;
        }
    }
    Pattern { steps, vel }
}

const UNITY: Strip = Strip {
    level_db: 0.0,
    pan: 0.0,
    mute: false,
};

/// A mixer with unity strips except one part at `level_db`.
// TRLC-LINKS: REQ-SND-341
fn mixer_with(part: usize, level_db: f32) -> [Strip; 3] {
    let mut m = [UNITY; 3];
    m[part].level_db = level_db;
    m
}

/// Name, mode and tempo of a patch.
struct Head<'a> {
    name: &'a str,
    mode: Mode,
    tempo: f32,
}

// TRLC-LINKS: REQ-SND-341
fn guitar(h: Head<'_>, chain: Vec<Block>) -> Patch {
    Patch {
        name: h.name.into(),
        mode: h.mode,
        layers: ohpr::PART_GUITAR,
        tempo: h.tempo,
        chain,
        synth: None,
        synth_engine: None,
        synth_fx: Vec::new(),
        drums: None,
        kit: None,
        patterns: Vec::new(),
        mixer: Some([UNITY; 3]),
    }
}

/// A synth patch at 100 BPM, octave 0.
// TRLC-LINKS: REQ-SND-341
fn synth(name: &str, engine: Block, fx: Vec<Block>) -> Patch {
    Patch {
        name: name.into(),
        mode: Mode::Synth,
        layers: ohpr::PART_SYNTH,
        tempo: 100.0,
        chain: Vec::new(),
        synth: Some(SynthHead {
            octave: 0,
            velocity: 0,
            bend: 2,
        }),
        synth_engine: Some(engine),
        synth_fx: fx,
        drums: None,
        kit: None,
        patterns: Vec::new(),
        mixer: Some([UNITY; 3]),
    }
}

/// A synth engine type with its preset bank: host block type, bank file, parameter table and
/// presets.
struct Engine {
    host_id: u16,
    bank_file: &'static str,
    table: &'static [sound_ref::synthpresets::Param],
    presets: &'static [sound_ref::synthpresets::PresetDef],
}

const WAVETABLE: Engine = Engine {
    host_id: 0x0102,
    bank_file: "presets-wavetable",
    table: sound_ref::synthpresets::SYNTH_WT,
    presets: sound_ref::synthpresets::WT_PRESETS,
};

const FM6: Engine = Engine {
    host_id: 0x0103,
    bank_file: "presets-fm6",
    table: sound_ref::synthpresets::SYNTH_FM6,
    presets: sound_ref::synthpresets::FM6_PRESETS,
};

/// Blocks of the factory patches, from the pinned host table and the factory items.
struct Factory<'a> {
    types: &'a [HostType],
    items: &'a Items,
}

impl Factory<'_> {
    // TRLC-LINKS: REQ-SND-341
    fn blk(&self, id: u16, dsp: u8, set: &[(&str, f32)]) -> Result<Block, String> {
        blk(host_type(self.types, id)?, dsp, set)
    }

    /// NAM block: level calibrated from the model (nam_level), plus the patch's trim in dB.
    // TRLC-LINKS: REQ-SND-341
    fn nam(&self, file: &str, input_gain: f32, trim: f32) -> Result<Block, String> {
        let level = (nam_level(file)? + trim).clamp(-40.0, 12.0);
        let b = self.blk(0x0021, 1, &[("input_gain", input_gain), ("level", level)])?;
        with_item(b, self.items, file)
    }

    // TRLC-LINKS: REQ-SND-341
    fn cab(&self, file: &str, low: f32, high: f32) -> Result<Block, String> {
        let b = self.blk(
            0x0030,
            2,
            &[("low_cut", low), ("high_cut", high), ("taps", 1024.0)],
        )?;
        with_item(b, self.items, file)
    }

    // TRLC-LINKS: REQ-SND-341
    fn gate(&self, thr: f32) -> Result<Block, String> {
        self.blk(0x0001, 1, &[("threshold", thr)])
    }

    /// A synth engine block from a preset bank: the preset's values and its block-preset id.
    // TRLC-LINKS: REQ-SND-341
    fn engine(&self, e: &Engine, preset: &str) -> Result<Block, String> {
        let (index, p) = e
            .presets
            .iter()
            .enumerate()
            .find(|(_, p)| p.name == preset)
            .ok_or_else(|| format!("no preset {preset}"))?;
        let mut b = self.blk(e.host_id, 2, &[])?;
        let v = sound_ref::synthpresets::values(e.table, p);
        if v.len() > b.params.len() {
            return Err(format!(
                "{preset}: more values than the block has parameters"
            ));
        }
        b.params
            .get_mut(..v.len())
            .ok_or_else(|| format!("{preset}: more values than the block has parameters"))?
            .copy_from_slice(&v);
        let bank = *self
            .items
            .get(e.bank_file)
            .ok_or_else(|| format!("no factory item {}", e.bank_file))?;
        b.item = ohpr::preset_id(bank, index as u16);
        Ok(b)
    }

    // TRLC-LINKS: REQ-SND-341
    fn guitar_clean(&self) -> Result<Patch, String> {
        let head = Head {
            name: "Clean Shimmer",
            mode: Mode::Guitar,
            tempo: 100.0,
        };
        let comp = [
            ("threshold", -24.0),
            ("ratio", 3.0),
            ("makeup", 4.0),
            ("mix", 0.6),
        ];
        Ok(guitar(
            head,
            vec![
                self.gate(-70.0)?,
                self.blk(0x0002, 1, &comp)?,
                self.nam("clean-amp-4x7-2x3", 0.0, 0.0)?,
                self.blk(0x0050, 2, &[("rate", 0.6), ("depth", 2.5), ("mix", 0.3)])?,
                self.blk(
                    0x0060,
                    2,
                    &[("time", 380.0), ("feedback", 0.25), ("mix", 0.2)],
                )?,
                self.blk(0x0070, 2, &[("decay", 1.8), ("mix", 0.25)])?,
            ],
        ))
    }

    // TRLC-LINKS: REQ-SND-341
    fn guitar_crunch(&self) -> Result<Patch, String> {
        let head = Head {
            name: "Crunch Rhythm",
            mode: Mode::Guitar,
            tempo: 120.0,
        };
        Ok(guitar(
            head,
            vec![
                self.gate(-65.0)?,
                self.blk(
                    0x0010,
                    1,
                    &[("drive", 0.25), ("tone", 0.55), ("level", 3.0)],
                )?,
                self.nam("light-amp-nano", 0.0, 0.0)?,
                self.blk(0x0070, 2, &[("decay", 1.2), ("size", 0.5), ("mix", 0.18)])?,
            ],
        ))
    }

    // TRLC-LINKS: REQ-SND-341
    fn guitar_lead(&self) -> Result<Patch, String> {
        let head = Head {
            name: "High-Gain Lead",
            mode: Mode::Guitar,
            tempo: 110.0,
        };
        let delay = [
            ("time", 450.0),
            ("feedback", 0.35),
            ("mix", 0.25),
            ("mod_depth", 0.6),
        ];
        Ok(guitar(
            head,
            vec![
                self.gate(-55.0)?,
                self.blk(0x0010, 1, &[("drive", 0.15), ("tone", 0.6), ("level", 6.0)])?,
                self.nam("high-gain-amp-nano", 0.0, 0.0)?,
                self.blk(0x0061, 2, &delay)?,
                self.blk(0x0071, 2, &[("decay", 3.0), ("mix", 0.2)])?,
            ],
        ))
    }

    // TRLC-LINKS: REQ-SND-341
    fn guitar_ambient(&self) -> Result<Patch, String> {
        let head = Head {
            name: "Ambient Wash",
            mode: Mode::Guitar,
            tempo: 70.0,
        };
        // slow, deep chorus
        let chorus = [
            ("rate", 0.15),
            ("depth", 6.0),
            ("delay", 12.0),
            ("mix", 0.4),
        ];
        let delay = [
            ("time", 650.0),
            ("feedback", 0.55),
            ("mix", 0.35),
            ("mod_depth", 1.0),
        ];
        let reverb = [
            ("decay", 8.0),
            ("size", 1.0),
            ("predelay", 40.0),
            ("mix", 0.5),
        ];
        Ok(guitar(
            head,
            vec![
                self.blk(0x00A0, 1, &[("gain", -3.0)])?,
                self.nam("clean-amp-4x7-2x3", 0.0, -6.0)?,
                self.blk(0x0050, 2, &chorus)?,
                self.blk(0x0061, 2, &delay)?,
                self.blk(0x0071, 2, &reverb)?,
            ],
        ))
    }

    // TRLC-LINKS: REQ-SND-341
    fn bass_clean(&self) -> Result<Patch, String> {
        let head = Head {
            name: "Bass Clean",
            mode: Mode::Bass,
            tempo: 110.0,
        };
        let eq = [
            ("hpf", 30.0),
            ("low_gain", 2.0),
            ("low_freq", 80.0),
            ("mid_gain", -2.0),
            ("mid_freq", 400.0),
        ];
        Ok(guitar(
            head,
            vec![
                self.blk(
                    0x0002,
                    1,
                    &[("threshold", -22.0), ("ratio", 4.0), ("makeup", 4.0)],
                )?,
                self.nam("bass-amp-nano", 0.0, 0.0)?,
                self.blk(0x0040, 2, &eq)?,
            ],
        ))
    }

    // TRLC-LINKS: REQ-SND-341
    fn bass_driven(&self) -> Result<Patch, String> {
        let head = Head {
            name: "Bass Driven",
            mode: Mode::Bass,
            tempo: 120.0,
        };
        let bass_drive = [
            ("drive", 0.6),
            ("bass", 0.6),
            ("mid", 0.55),
            ("treble", 0.45),
            ("blend", 0.4),
            ("level", -12.0),
        ];
        Ok(guitar(
            head,
            vec![
                self.blk(
                    0x0002,
                    1,
                    &[("threshold", -20.0), ("ratio", 3.0), ("makeup", 3.0)],
                )?,
                self.blk(
                    0x0010,
                    1,
                    &[("drive", 0.45), ("tone", 0.45), ("level", 0.0)],
                )?,
                self.blk(0x0022, 1, &bass_drive)?,
                self.cab("cab-1x15-bass", 35.0, 5000.0)?,
            ],
        ))
    }

    // TRLC-LINKS: REQ-SND-341
    fn synth_pad(&self) -> Result<Patch, String> {
        let mut p = synth(
            "Warm Pad",
            self.engine(&WAVETABLE, "Warm pad")?,
            vec![
                self.blk(0x0050, 2, &[("rate", 0.3), ("mix", 0.35)])?,
                self.blk(0x0071, 2, &[("decay", 5.0), ("mix", 0.4)])?,
            ],
        );
        // the pad's chords sum to about 1.2 at full level: its synth part 4 dB down
        p.mixer = Some(mixer_with(1, -4.0));
        Ok(p)
    }

    // TRLC-LINKS: REQ-SND-341
    fn synth_lead(&self) -> Result<Patch, String> {
        let delay = [
            ("time", 300.0),
            ("feedback", 0.3),
            ("mix", 0.25),
            ("pingpong", 1.0),
        ];
        Ok(synth(
            "Sweep Lead",
            self.engine(&WAVETABLE, "Sweep lead")?,
            vec![
                self.blk(0x0060, 2, &delay)?,
                self.blk(0x0070, 2, &[("decay", 1.5), ("mix", 0.2)])?,
            ],
        ))
    }

    // TRLC-LINKS: REQ-SND-341
    fn synth_bass(&self) -> Result<Patch, String> {
        let mut p = synth("FM Bass", self.engine(&FM6, "FM bass")?, Vec::new());
        p.synth = Some(SynthHead {
            octave: -1,
            velocity: 0,
            bend: 2,
        });
        Ok(p)
    }

    /// The acoustic kit block with the kit's own parameter values.
    // TRLC-LINKS: REQ-SND-341
    fn acoustic_kit(&self) -> Result<Block, String> {
        let kit = sound_ref::fwdrums::KITS
            .iter()
            .find(|k| k.id == "kit-acoustic")
            .ok_or("no kit-acoustic")?;
        let mut kb = with_item(self.blk(0x0200, 2, &[])?, self.items, "kit-acoustic")?;
        let kp = kit.params();
        if kp.len() != kb.params.len() {
            return Err(format!(
                "kit-acoustic: {} parameters, the block has {}",
                kp.len(),
                kb.params.len()
            ));
        }
        kb.params.copy_from_slice(&kp);
        Ok(kb)
    }

    // TRLC-LINKS: REQ-SND-341
    fn drum_groove(&self) -> Result<Patch, String> {
        Ok(Patch {
            name: "Drum Groove".into(),
            mode: Mode::Drums,
            layers: ohpr::PART_DRUMS,
            tempo: 96.0,
            chain: Vec::new(),
            synth: None,
            synth_engine: None,
            synth_fx: Vec::new(),
            drums: Some((8, vec![0, 0, 0, 1])),
            kit: Some(self.acoustic_kit()?),
            patterns: drum_patterns(),
            // the kit at full velocity peaks near 1.2: the drum part 4 dB down
            mixer: Some(mixer_with(2, -4.0)),
        })
    }

    /// Guitar + synth layer: the clean amp chain with a pad an octave down under it.
    // TRLC-LINKS: REQ-SND-341
    fn layer_guitar_pad(&self) -> Result<Patch, String> {
        let head = Head {
            name: "Guitar Over Pad",
            mode: Mode::Layer,
            tempo: 90.0,
        };
        let mut layer = guitar(
            head,
            vec![
                self.gate(-70.0)?,
                self.nam("clean-amp-4x7-2x3", 0.0, -2.0)?,
                self.blk(
                    0x0060,
                    2,
                    &[("time", 333.0), ("feedback", 0.3), ("mix", 0.2)],
                )?,
                self.blk(0x0071, 2, &[("decay", 3.0), ("mix", 0.3)])?,
            ],
        );
        layer.layers = ohpr::PART_GUITAR | ohpr::PART_SYNTH;
        layer.synth = Some(SynthHead {
            octave: -1,
            velocity: 1,
            bend: 2,
        });
        layer.synth_engine = Some(self.engine(&WAVETABLE, "Warm pad")?);
        layer.synth_fx = vec![self.blk(0x0071, 2, &[("decay", 4.0), ("mix", 0.35)])?];
        layer.mixer = Some(mixer_with(1, -8.0));
        Ok(layer)
    }
}

/// Drum groove: a straight eighth-note groove and a tom fill (voices: kick, snare, closed
/// hat, open hat, low tom, high tom, clap, rim).
// TRLC-LINKS: REQ-SND-341
fn drum_patterns() -> Vec<Pattern> {
    let groove = pattern(
        16,
        &[
            (0, &[0, 7, 8, 10], 118),
            (1, &[4, 12], 108),
            (2, &[0, 2, 4, 6, 8, 10, 12], 78),
            (3, &[14], 84),
            (7, &[15], 50),
        ],
    );
    let fill = pattern(
        16,
        &[
            (0, &[0, 8], 118),
            (1, &[4, 9, 10, 11], 100),
            (2, &[0, 2, 4, 6], 78),
            (5, &[12, 13], 104),
            (4, &[14, 15], 110),
        ],
    );
    vec![groove, fill]
}

/// The factory patches (file id, patch). `items` maps factory file ids (e.g.
/// `clean-amp-4x7-2x3`, `cab-2x12-open`, `kit-acoustic`, `presets-wavetable`) to item ids.
// TRLC-LINKS: REQ-SND-341
// ENGMODEL-LINKS: IF-SND-PATCH-FILE, DO-SND-PATCH, DO-SND-FW-FIXTURE
pub fn factory(items: &Items) -> Result<Vec<(&'static str, Patch)>, String> {
    let types = host_types();
    let f = Factory {
        types: &types,
        items,
    };
    Ok(vec![
        ("patch-guitar-clean", f.guitar_clean()?),
        ("patch-guitar-crunch", f.guitar_crunch()?),
        ("patch-guitar-lead", f.guitar_lead()?),
        ("patch-guitar-ambient", f.guitar_ambient()?),
        ("patch-bass-clean", f.bass_clean()?),
        ("patch-bass-driven", f.bass_driven()?),
        ("patch-synth-pad", f.synth_pad()?),
        ("patch-synth-lead", f.synth_lead()?),
        ("patch-synth-bass", f.synth_bass()?),
        ("patch-drum-groove", f.drum_groove()?),
        ("patch-layer-guitar-pad", f.layer_guitar_pad()?),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn items() -> Items {
        [
            "clean-amp-nano",
            "clean-amp-4x7-2x3",
            "light-amp-nano",
            "high-gain-amp-nano",
            "bass-amp-nano",
            "cab-2x12-open",
            "cab-1x12-open",
            "cab-4x12-closed",
            "cab-4x10-bass",
            "cab-1x15-bass",
            "kit-acoustic",
            "presets-wavetable",
            "presets-fm6",
        ]
        .iter()
        .enumerate()
        .map(|(i, f)| (f.to_string(), [(i as u8).wrapping_add(1); 16]))
        .collect()
    }

    /// Our preset tables (pinned at older firmware commits) agree with the pinned host table:
    /// same leading parameter names, so preset values land on the right parameters.
    // TRLC-LINKS: REQ-SND-341
    #[test]
    fn preset_tables_match_the_host_table() {
        let t = host_types();
        for (id, table) in [
            (0x0102u16, sound_ref::synthpresets::SYNTH_WT),
            (0x0103, sound_ref::synthpresets::SYNTH_FM6),
        ] {
            let h = t.iter().find(|h| h.id == id).unwrap();
            assert!(h.params.len() >= table.len());
            for (a, b) in table.iter().zip(&h.params) {
                assert_eq!(a.0, b.0, "0x{id:04x}");
            }
        }
        let k = t.iter().find(|h| h.id == 0x0200).unwrap();
        assert_eq!(k.params.len(), sound_ref::fwdrums::KITS[0].params().len());
    }

    /// Every content-needing block refers to an item.
    fn check_items_referenced(f: &str, p: &Patch) {
        for blk in p.chain.iter().chain(&p.synth_engine).chain(&p.kit) {
            if [0x0021, 0x0030, 0x0102, 0x0103, 0x0200].contains(&blk.type_id) {
                assert_ne!(
                    blk.item, [0; 16],
                    "{f}: 0x{:04x} without an item",
                    blk.type_id
                );
            }
        }
    }

    /// TRLC-LINKS: REQ-SND-052
    #[test]
    fn factory_patches_encode_and_cover_the_list() {
        let v = factory(&items()).unwrap();
        let ids: Vec<&str> = v.iter().map(|(f, _)| *f).collect();
        assert_eq!(v.len(), 11, "{ids:?}");
        for (f, p) in &v {
            let b = p.encode().unwrap();
            assert_eq!(&Patch::decode(&b).unwrap(), p, "{f}");
            check_items_referenced(f, p);
        }
        let modes = |m: Mode| v.iter().filter(|(_, p)| p.mode == m).count();
        assert_eq!(
            (
                modes(Mode::Guitar),
                modes(Mode::Bass),
                modes(Mode::Synth),
                modes(Mode::Drums),
                modes(Mode::Layer)
            ),
            (4, 2, 3, 1, 1)
        );
    }
}
