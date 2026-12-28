// ENGMODEL-OWNER-UNIT: FU-SND-PACK
//! Patches: the host firmware's preset file `OHPR` (open-helixlt-firmware
//! `docs/preset-format.md` §3; docs/formats.md §11). A patch is a whole
//! chain as the user picks it: guitar blocks, the synth engine and its effects, the drum kit
//! and patterns, the part mixer. Blocks name host block type ids and hold parameter values in
//! the type's order; content (models, IRs, kits, block presets) is referenced by library item
//! id = the first 16 bytes of the item's SHA-256 (a block preset: the bank's id with the
//! preset index, u16 little-endian, in bytes 14–15).
//!
//! This module writes the records a factory patch needs and reads every record back; the host
//! reader (`ohfw_app::format::decode_preset`) is the authority and fills what a patch leaves
//! out (snapshots, footswitches, expression) with its defaults.

use crate::bytes::Reader;
use crate::crc32::crc32;
use crate::{Error, Result};
use alloc::string::String;
use alloc::vec::Vec;

pub const MAGIC: [u8; 4] = *b"OHPR";
pub const VERSION: u16 = 1;

const T_NAME: u8 = 0x01;
const T_HEAD: u8 = 0x02;
const T_BLOCK: u8 = 0x03;
const T_SYNTH: u8 = 0x10;
const T_SYNTH_ENGINE: u8 = 0x11;
const T_SYNTH_FX: u8 = 0x12;
const T_DRUMS: u8 = 0x20;
const T_DRUM_KIT: u8 = 0x21;
const T_PATTERN: u8 = 0x22;
const T_MIXER: u8 = 0x30;

/// Limits of the host format.
pub const MAX_CHAIN: usize = 12;
pub const MAX_SYNTH_FX: usize = 4;
pub const MAX_PATTERNS: usize = 8;
pub const MAX_STEPS: usize = 32;
pub const DRUM_VOICES: usize = 8;
pub const MAX_NAME: usize = 24;

/// Preset mode (head record).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Guitar = 0,
    Bass = 1,
    Synth = 2,
    Drums = 3,
    Layer = 4,
}

impl Mode {
    // TRLC-LINKS: REQ-SND-313
    fn from_u8(v: u8) -> Result<Mode> {
        Ok(match v {
            0 => Mode::Guitar,
            1 => Mode::Bass,
            2 => Mode::Synth,
            3 => Mode::Drums,
            4 => Mode::Layer,
            _ => return Err(Error::Invalid("patch mode")),
        })
    }
}

/// Layer part bits (head record).
pub const PART_GUITAR: u8 = 1;
pub const PART_SYNTH: u8 = 2;
pub const PART_DRUMS: u8 = 4;

/// One block record: host type id, DSP (1/2), on, library item id, parameter values.
#[derive(Clone, Debug, PartialEq)]
pub struct Block {
    pub type_id: u16,
    pub dsp: u8,
    pub on: bool,
    pub item: [u8; 16],
    pub params: Vec<f32>,
}

/// One drum pattern: `steps` steps, velocities per voice (kick, snare, closed hat, open hat,
/// low tom, high tom, clap, rim); 0 = rest.
#[derive(Clone, Debug, PartialEq)]
pub struct Pattern {
    pub steps: u8,
    pub vel: [[u8; MAX_STEPS]; DRUM_VOICES],
}

/// Part mixer strip (guitar, synth, drums).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Strip {
    pub level_db: f32,
    pub pan: f32,
    pub mute: bool,
}

/// Synth settings: octave, velocity curve code, bend range.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SynthHead {
    pub octave: i8,
    pub velocity: u8,
    pub bend: u8,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Patch {
    pub name: String,
    pub mode: Mode,
    pub layers: u8,
    pub tempo: f32,
    pub chain: Vec<Block>,
    pub synth: Option<SynthHead>,
    pub synth_engine: Option<Block>,
    pub synth_fx: Vec<Block>,
    /// Swing % and the pattern chain.
    pub drums: Option<(u8, Vec<u8>)>,
    pub kit: Option<Block>,
    pub patterns: Vec<Pattern>,
    pub mixer: Option<[Strip; 3]>,
}

struct W(Vec<u8>);

impl W {
    // TRLC-LINKS: REQ-SND-313
    fn u8(&mut self, v: u8) -> &mut Self {
        self.0.push(v);
        self
    }
    // TRLC-LINKS: REQ-SND-313
    fn u16(&mut self, v: u16) -> &mut Self {
        self.0.extend_from_slice(&v.to_le_bytes());
        self
    }
    // TRLC-LINKS: REQ-SND-313
    fn u32(&mut self, v: u32) -> &mut Self {
        self.0.extend_from_slice(&v.to_le_bytes());
        self
    }
    // TRLC-LINKS: REQ-SND-313
    fn f32(&mut self, v: f32) -> &mut Self {
        self.0.extend_from_slice(&v.to_le_bytes());
        self
    }
    // TRLC-LINKS: REQ-SND-313
    fn bytes(&mut self, b: &[u8]) -> &mut Self {
        self.0.extend_from_slice(b);
        self
    }
    // TRLC-LINKS: REQ-SND-313
    fn str(&mut self, s: &str) -> &mut Self {
        let b = s.as_bytes();
        let b = b.get(..b.len().min(MAX_NAME)).unwrap_or(b);
        self.u8(b.len() as u8).bytes(b)
    }
}

// TRLC-LINKS: REQ-SND-313
fn block(b: &Block) -> Vec<u8> {
    let mut w = W(Vec::new());
    w.u16(b.type_id)
        .u8(b.dsp)
        .u8(b.on as u8)
        .bytes(&b.item)
        .u8(b.params.len() as u8);
    for &p in &b.params {
        w.f32(p);
    }
    w.0
}

// TRLC-LINKS: REQ-SND-313
fn u8(r: &mut Reader) -> Result<u8> {
    let [b] = r.array::<1>()?;
    Ok(b)
}

// TRLC-LINKS: REQ-SND-313
fn get_block(d: &[u8]) -> Result<Block> {
    let mut r = Reader::new(d);
    let type_id = r.u16()?;
    let dsp = u8(&mut r)?;
    let on = u8(&mut r)? != 0;
    let item = r.array::<16>()?;
    let n = usize::from(u8(&mut r)?);
    let params = (0..n).map(|_| r.f32()).collect::<Result<Vec<_>>>()?;
    if !(1..=2).contains(&dsp) {
        return Err(Error::Invalid("block dsp"));
    }
    Ok(Block {
        type_id,
        dsp,
        on,
        item,
        params,
    })
}

// TRLC-LINKS: REQ-SND-313
fn name_ok(s: &str) -> bool {
    s.len() <= MAX_NAME && s.bytes().all(|c| (0x20..0x7F).contains(&c))
}

/// The record stream of a patch body: `tag u8, length u16, data`.
struct Body(Vec<u8>);

impl Body {
    // TRLC-LINKS: REQ-SND-313
    fn rec(&mut self, tag: u8, d: Vec<u8>) {
        self.0.push(tag);
        self.0
            .extend_from_slice(&u16::try_from(d.len()).unwrap_or(u16::MAX).to_le_bytes());
        self.0.extend_from_slice(&d);
    }
}

// TRLC-LINKS: REQ-SND-313
fn pattern_record(p: &Pattern) -> Vec<u8> {
    let mut w = W(Vec::new());
    w.u8(p.steps);
    for v in &p.vel {
        w.bytes(v.get(..usize::from(p.steps)).unwrap_or(v));
    }
    w.0
}

// TRLC-LINKS: REQ-SND-313
fn mixer_record(m: &[Strip; 3]) -> Vec<u8> {
    let mut w = W(Vec::new());
    for s in m {
        w.f32(s.level_db).f32(s.pan).u8(s.mute as u8);
    }
    w.0
}

/// The file frame around a body: magic, version, length, body, CRC-32 of all before it.
// TRLC-LINKS: REQ-SND-313
fn frame(body: &[u8]) -> Vec<u8> {
    let mut f = W(Vec::new());
    f.bytes(&MAGIC)
        .u16(VERSION)
        .u16(0)
        .u32(body.len() as u32)
        .bytes(body);
    let c = crc32(&f.0);
    f.u32(c);
    f.0
}

/// The body of a framed file, after checking magic, version, length and CRC.
// TRLC-LINKS: REQ-SND-313
fn unframe(f: &[u8]) -> Result<&[u8]> {
    let mut r = Reader::new(f);
    if r.array::<4>()? != MAGIC {
        return Err(Error::BadMagic);
    }
    let ver = r.u16()?;
    let _ = r.u16()?;
    if ver != VERSION {
        return Err(Error::UnsupportedVersion {
            major: ver,
            minor: 0,
        });
    }
    let len = usize::try_from(r.u32()?).map_err(|_| Error::Truncated)?;
    let body = r.bytes(len)?;
    let covered = f.get(..r.pos()).ok_or(Error::Truncated)?;
    let want = r.u32()?;
    if r.remaining() != 0 {
        return Err(Error::Invalid("patch length"));
    }
    if crc32(covered) != want {
        return Err(Error::Checksum("patch"));
    }
    Ok(body)
}

// TRLC-LINKS: REQ-SND-313
fn read_name(d: &[u8]) -> Result<String> {
    let mut r = Reader::new(d);
    let n = usize::from(u8(&mut r)?);
    let name = String::from_utf8(r.bytes(n)?.to_vec()).map_err(|_| Error::Invalid("patch name"))?;
    if !name_ok(&name) {
        return Err(Error::Invalid("patch name"));
    }
    Ok(name)
}

// TRLC-LINKS: REQ-SND-313
fn read_pattern(d: &[u8]) -> Result<Pattern> {
    let mut r = Reader::new(d);
    let steps = u8(&mut r)?;
    let k = usize::from(steps);
    if k == 0 || k > MAX_STEPS {
        return Err(Error::Invalid("pattern steps"));
    }
    let mut vel = [[0u8; MAX_STEPS]; DRUM_VOICES];
    for v in vel.iter_mut() {
        v.get_mut(..k)
            .ok_or(Error::Invalid("pattern steps"))?
            .copy_from_slice(r.bytes(k)?);
    }
    Ok(Pattern { steps, vel })
}

// TRLC-LINKS: REQ-SND-313
fn read_mixer(d: &[u8]) -> Result<[Strip; 3]> {
    let mut r = Reader::new(d);
    let mut m = [Strip {
        level_db: 0.0,
        pan: 0.0,
        mute: false,
    }; 3];
    for s in m.iter_mut() {
        s.level_db = r.f32()?;
        s.pan = r.f32()?;
        s.mute = u8(&mut r)? != 0;
    }
    Ok(m)
}

impl Patch {
    /// The record counts and pattern lengths fit the host format.
    // TRLC-LINKS: REQ-SND-313
    fn structure_ok(&self) -> bool {
        let counts_ok = self.chain.len() <= MAX_CHAIN && self.synth_fx.len() <= MAX_SYNTH_FX;
        let steps_ok = self
            .patterns
            .iter()
            .all(|p| p.steps != 0 && p.steps as usize <= MAX_STEPS);
        counts_ok && self.patterns.len() <= MAX_PATTERNS && steps_ok
    }

    /// Name, head and guitar chain records.
    // TRLC-LINKS: REQ-SND-313
    fn encode_guitar(&self, body: &mut Body) {
        let mut w = W(Vec::new());
        w.str(&self.name);
        body.rec(T_NAME, w.0);
        let mut w = W(Vec::new());
        w.u8(self.mode as u8)
            .u8(self.layers & 7)
            .f32(self.tempo)
            .u8(0);
        body.rec(T_HEAD, w.0);
        for b in &self.chain {
            body.rec(T_BLOCK, block(b));
        }
    }

    // TRLC-LINKS: REQ-SND-313
    fn encode_synth(&self, body: &mut Body) {
        if let Some(s) = self.synth {
            let mut w = W(Vec::new());
            w.u8(s.octave as u8).u8(s.velocity).u8(s.bend);
            body.rec(T_SYNTH, w.0);
        }
        if let Some(b) = &self.synth_engine {
            body.rec(T_SYNTH_ENGINE, block(b));
        }
        for b in &self.synth_fx {
            body.rec(T_SYNTH_FX, block(b));
        }
    }

    // TRLC-LINKS: REQ-SND-313
    fn encode_drums(&self, body: &mut Body) {
        if let Some((swing, chain)) = &self.drums {
            let mut w = W(Vec::new());
            w.u8(*swing).u8(chain.len() as u8).bytes(chain);
            body.rec(T_DRUMS, w.0);
        }
        if let Some(b) = &self.kit {
            body.rec(T_DRUM_KIT, block(b));
        }
        for p in &self.patterns {
            body.rec(T_PATTERN, pattern_record(p));
        }
    }

    /// Encode as an OHPR file. Fails on a name or a structure the host format cannot hold.
    // TRLC-LINKS: REQ-SND-313
    // ENGMODEL-LINKS: IF-SND-PATCH-FILE, DO-SND-PATCH
    pub fn encode(&self) -> Result<Vec<u8>> {
        if !name_ok(&self.name) {
            return Err(Error::Invalid("patch name"));
        }
        if !self.structure_ok() {
            return Err(Error::Invalid("patch structure"));
        }
        let mut body = Body(Vec::new());
        self.encode_guitar(&mut body);
        self.encode_synth(&mut body);
        self.encode_drums(&mut body);
        if let Some(m) = &self.mixer {
            body.rec(T_MIXER, mixer_record(m));
        }
        Ok(frame(&body.0))
    }

    /// Name, head and guitar block records.
    // TRLC-LINKS: REQ-SND-313
    fn read_guitar(&mut self, tag: u8, d: &[u8]) -> Result<()> {
        match tag {
            T_NAME => self.name = read_name(d)?,
            T_HEAD => {
                let mut r = Reader::new(d);
                self.mode = Mode::from_u8(u8(&mut r)?)?;
                self.layers = u8(&mut r)? & 7;
                self.tempo = r.f32()?;
            }
            T_BLOCK if self.chain.len() < MAX_CHAIN => self.chain.push(get_block(d)?),
            _ => {}
        }
        Ok(())
    }

    // TRLC-LINKS: REQ-SND-313
    fn read_synth(&mut self, tag: u8, d: &[u8]) -> Result<()> {
        match tag {
            T_SYNTH => {
                let [o, v, bend] = Reader::new(d).array::<3>()?;
                self.synth = Some(SynthHead {
                    octave: o as i8,
                    velocity: v,
                    bend,
                });
            }
            T_SYNTH_ENGINE => self.synth_engine = Some(get_block(d)?),
            T_SYNTH_FX if self.synth_fx.len() < MAX_SYNTH_FX => self.synth_fx.push(get_block(d)?),
            _ => {}
        }
        Ok(())
    }

    // TRLC-LINKS: REQ-SND-313
    fn read_drums(&mut self, tag: u8, d: &[u8]) -> Result<()> {
        match tag {
            T_DRUMS => {
                let mut r = Reader::new(d);
                let swing = u8(&mut r)?;
                let n = usize::from(u8(&mut r)?);
                self.drums = Some((swing, r.bytes(n)?.to_vec()));
            }
            T_DRUM_KIT => self.kit = Some(get_block(d)?),
            T_PATTERN if self.patterns.len() < MAX_PATTERNS => self.patterns.push(read_pattern(d)?),
            _ => {}
        }
        Ok(())
    }

    /// One record, by the tag's group (high nibble); unknown tags are skipped.
    // TRLC-LINKS: REQ-SND-313
    fn read_record(&mut self, tag: u8, d: &[u8]) -> Result<()> {
        match tag >> 4 {
            0 => self.read_guitar(tag, d),
            1 => self.read_synth(tag, d),
            2 => self.read_drums(tag, d),
            _ if tag == T_MIXER => {
                self.mixer = Some(read_mixer(d)?);
                Ok(())
            }
            _ => Ok(()),
        }
    }

    /// Decode an OHPR file (CRC checked; unknown tags skipped, as the host reader does).
    // TRLC-LINKS: REQ-SND-313
    // ENGMODEL-LINKS: IF-SND-PATCH-FILE, DO-SND-PATCH
    pub fn decode(f: &[u8]) -> Result<Patch> {
        let body = unframe(f)?;
        let mut p = Patch {
            name: String::new(),
            mode: Mode::Guitar,
            layers: 0,
            tempo: 120.0,
            chain: Vec::new(),
            synth: None,
            synth_engine: None,
            synth_fx: Vec::new(),
            drums: None,
            kit: None,
            patterns: Vec::new(),
            mixer: None,
        };
        let mut b = Reader::new(body);
        while b.remaining() > 0 {
            let tag = u8(&mut b)?;
            let n = usize::from(b.u16()?);
            p.read_record(tag, b.bytes(n)?)?;
        }
        Ok(p)
    }
}

/// The library item id of a block preset: the bank's id with the preset index in bytes 14–15.
// TRLC-LINKS: REQ-SND-309, REQ-SND-313
pub fn preset_id(bank_id: [u8; 16], index: u16) -> [u8; 16] {
    let mut id = bank_id;
    id[14..16].copy_from_slice(&index.to_le_bytes());
    id
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    fn sample() -> Patch {
        let mut vel = [[0u8; MAX_STEPS]; DRUM_VOICES];
        vel[0][0] = 127;
        vel[1][4] = 100;
        Patch {
            name: "Clean".into(),
            mode: Mode::Layer,
            layers: PART_GUITAR | PART_SYNTH | PART_DRUMS,
            tempo: 100.0,
            chain: vec![Block {
                type_id: 0x21,
                dsp: 1,
                on: true,
                item: [7; 16],
                params: vec![0.0, 1.0, -6.0],
            }],
            synth: Some(SynthHead {
                octave: -1,
                velocity: 0,
                bend: 2,
            }),
            synth_engine: Some(Block {
                type_id: 0x102,
                dsp: 2,
                on: true,
                item: [1; 16],
                params: vec![0.5; 27],
            }),
            synth_fx: vec![Block {
                type_id: 0x71,
                dsp: 2,
                on: true,
                item: [0; 16],
                params: vec![0.3; 8],
            }],
            drums: Some((10, vec![0, 0, 1])),
            kit: Some(Block {
                type_id: 0x200,
                dsp: 2,
                on: true,
                item: [3; 16],
                params: vec![0.0; 35],
            }),
            patterns: vec![Pattern { steps: 16, vel }],
            mixer: Some(sample_mixer()),
        }
    }

    fn sample_mixer() -> [Strip; 3] {
        [
            Strip {
                level_db: 0.0,
                pan: 0.0,
                mute: false,
            },
            Strip {
                level_db: -6.0,
                pan: 0.2,
                mute: false,
            },
            Strip {
                level_db: -3.0,
                pan: 0.0,
                mute: true,
            },
        ]
    }

    // TRLC-LINKS: REQ-SND-313
    #[test]
    fn round_trip_and_checks() {
        let p = sample();
        let f = p.encode().unwrap();
        assert_eq!(&f[..4], b"OHPR");
        assert_eq!(Patch::decode(&f).unwrap(), p);
        // corruption and truncation are refused, never panic
        let mut g = f.clone();
        g[20] ^= 1;
        assert!(Patch::decode(&g).is_err());
        for n in 0..f.len() {
            assert!(Patch::decode(&f[..n]).is_err());
        }
        let mut q = p.clone();
        q.name = "a name far longer than twenty-four".into();
        assert!(q.encode().is_err());
    }

    // TRLC-LINKS: REQ-SND-309, REQ-SND-313
    #[test]
    fn block_preset_id() {
        let id = preset_id([0xAA; 16], 3);
        assert_eq!(&id[..14], &[0xAA; 14]);
        assert_eq!(&id[14..], &[3, 0]);
    }
}
