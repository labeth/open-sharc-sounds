// ENGMODEL-OWNER-UNIT: FU-SND-PACK
//! Drum kit, magic `OHSK` (docs/formats.md §8): rendered one-shot samples with their MIDI
//! notes, plus the parameter preset of the engine block that plays the same kit
//! synthesised.
//!
//! ```text
//! KTHD  u32 sample rate, u32 sample count, u32 block type (0 = none), u32 parameter count,
//!       u32 reserved[4]                                                          (32 bytes)
//! per sample, in order:
//!   SMHD  string name, u32 MIDI note, u32 voice index in the block, u32 voice mode,
//!         u32 length
//!   SAMP  f32 samples[length]
//! PRST  f32 parameter values in the block's parameter order (blocks.toml)
//! META, LICN as in every item
//! ```

use crate::bytes::{Reader, Writer};
use crate::container::{Container, ContainerBuilder, Kind};
use crate::licence::{self, Provenance};
use crate::meta::{self, Meta};
use crate::{Error, Result};
use alloc::string::String;
use alloc::vec::Vec;

pub const TAG_HEADER: [u8; 4] = *b"KTHD";
pub const TAG_SAMPLE_HEADER: [u8; 4] = *b"SMHD";
pub const TAG_SAMPLES: [u8; 4] = *b"SAMP";
pub const TAG_PRESET: [u8; 4] = *b"PRST";
/// Most samples in a kit.
pub const MAX_SAMPLES: u32 = 128;
/// Longest sample (about 21.8 s at 48 kHz).
pub const MAX_LENGTH: u32 = 1 << 20;
/// Most preset parameters.
pub const MAX_PARAMS: u32 = 256;

/// One one-shot sample.
#[derive(Debug, Clone, PartialEq)]
pub struct KitSample {
    pub name: String,
    /// MIDI note that plays it (General MIDI drum map where one applies).
    pub note: u32,
    /// The voice of the block it was rendered from, and that voice's mode (e.g. rim / bell).
    pub voice: u32,
    pub mode: u32,
    pub samples: Vec<f32>,
}

/// A complete kit.
#[derive(Debug, Clone, PartialEq)]
pub struct Kit {
    pub sample_rate: u32,
    /// Engine block type the preset is for (0 = none).
    pub block_type: u32,
    /// The block's parameter values, in its parameter order.
    pub params: Vec<f32>,
    pub samples: Vec<KitSample>,
    pub meta: Meta,
    pub provenance: Provenance,
}

// TRLC-LINKS: REQ-SND-310
fn validate_sample(s: &KitSample) -> Result<()> {
    if s.samples.is_empty() || s.samples.len() > MAX_LENGTH as usize {
        return Err(Error::Invalid("kit sample length"));
    }
    if s.note > 127 {
        return Err(Error::Invalid("MIDI note"));
    }
    if s.samples.iter().any(|x| !x.is_finite()) {
        return Err(Error::Invalid("non-finite sample"));
    }
    Ok(())
}

/// One sample from its `SMHD` header chunk and `SAMP` data chunk.
// TRLC-LINKS: REQ-SND-310
fn read_sample(head: &[u8], data: &[u8]) -> Result<KitSample> {
    let mut r = Reader::new(head);
    let name = r.string()?;
    let note = r.u32()?;
    let voice = r.u32()?;
    let mode = r.u32()?;
    let len = r.count(MAX_LENGTH, "kit sample length")?;
    let samples = Reader::new(data).f32_vec(len)?;
    Ok(KitSample {
        name,
        note,
        voice,
        mode,
        samples,
    })
}

impl Kit {
    // TRLC-LINKS: REQ-SND-310
    fn validate(&self) -> Result<()> {
        if self.sample_rate == 0 {
            return Err(Error::Invalid("sample rate"));
        }
        if self.samples.is_empty() || self.samples.len() > MAX_SAMPLES as usize {
            return Err(Error::Invalid("kit sample count"));
        }
        if self.params.len() > MAX_PARAMS as usize || self.params.iter().any(|x| !x.is_finite()) {
            return Err(Error::Invalid("kit preset"));
        }
        self.samples.iter().try_for_each(validate_sample)
    }

    // TRLC-LINKS: REQ-SND-310
    pub fn to_bytes(&self) -> Result<Vec<u8>> {
        self.validate()?;
        if self.provenance.check().is_err() {
            return Err(Error::Invalid("licence"));
        }
        let mut h = Writer::new();
        h.u32(self.sample_rate);
        h.u32(self.samples.len() as u32);
        h.u32(self.block_type);
        h.u32(self.params.len() as u32);
        for _ in 0..4 {
            h.u32(0);
        }
        let mut b = ContainerBuilder::new(Kind::Kit)
            .flags(self.provenance.container_flags())
            .chunk(TAG_HEADER, h.into_inner());
        for s in &self.samples {
            let mut w = Writer::new();
            w.string(&s.name);
            w.u32(s.note);
            w.u32(s.voice);
            w.u32(s.mode);
            w.u32(s.samples.len() as u32);
            b.push(TAG_SAMPLE_HEADER, w.into_inner());
            let mut d = Writer::new();
            s.samples.iter().for_each(|&x| d.f32(x));
            b.push(TAG_SAMPLES, d.into_inner());
        }
        let mut p = Writer::new();
        self.params.iter().for_each(|&x| p.f32(x));
        Ok(b.chunk(TAG_PRESET, p.into_inner())
            .chunk(meta::TAG, self.meta.encode())
            .chunk(licence::TAG, self.provenance.encode())
            .build())
    }

    // TRLC-LINKS: REQ-SND-310
    pub fn from_bytes(bytes: &[u8]) -> Result<Self> {
        let c = Container::parse_kind(bytes, Kind::Kit)?;
        Self::from_container(&c)
    }

    // TRLC-LINKS: REQ-SND-310
    pub fn from_container(c: &Container<'_>) -> Result<Self> {
        let mut r = Reader::new(c.require(&TAG_HEADER)?);
        let sample_rate = r.u32()?;
        let n = r.count(MAX_SAMPLES, "kit sample count")?;
        let block_type = r.u32()?;
        let np = r.count(MAX_PARAMS, "kit preset")?;
        let heads: Vec<_> = c.chunks_with(&TAG_SAMPLE_HEADER).collect();
        let datas: Vec<_> = c.chunks_with(&TAG_SAMPLES).collect();
        if heads.len() != n || datas.len() != n {
            return Err(Error::Invalid("kit sample chunks"));
        }
        let samples = heads
            .iter()
            .zip(&datas)
            .map(|(h, d)| read_sample(h.data, d.data))
            .collect::<Result<Vec<_>>>()?;
        let params = Reader::new(c.require(&TAG_PRESET)?).f32_vec(np)?;
        let k = Kit {
            sample_rate,
            block_type,
            params,
            samples,
            meta: c
                .chunk(&meta::TAG)
                .map(Meta::decode)
                .transpose()?
                .unwrap_or_default(),
            provenance: Provenance::decode(c.require(&licence::TAG)?)?,
        };
        k.validate()?;
        Ok(k)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::string::ToString;
    use alloc::vec;

    fn kit() -> Kit {
        Kit {
            sample_rate: 48_000,
            block_type: 50,
            params: vec![0.0, -2.0, 1.4, 0.0, 12.0],
            samples: vec![
                KitSample {
                    name: "kick".into(),
                    note: 36,
                    voice: 0,
                    mode: 0,
                    samples: vec![0.5, -0.25, 0.125],
                },
                KitSample {
                    name: "rim".into(),
                    note: 37,
                    voice: 7,
                    mode: 0,
                    samples: vec![0.1; 7],
                },
            ],
            meta: Meta::new(),
            provenance: Provenance {
                spdx: "GPL-3.0-or-later".to_string(),
                redistributable: true,
                ..Default::default()
            },
        }
    }

    // TRLC-LINKS: REQ-SND-310
    #[test]
    fn round_trip() {
        let k = kit();
        let b = k.to_bytes().unwrap();
        assert_eq!(Kit::from_bytes(&b).unwrap(), k);
    }

    // TRLC-LINKS: REQ-SND-310
    #[test]
    fn rejects_bad_kits() {
        let mut k = kit();
        k.samples[0].note = 200;
        assert!(k.to_bytes().is_err());
        let mut k = kit();
        k.samples.clear();
        assert!(k.to_bytes().is_err());
        let mut k = kit();
        k.provenance.spdx.clear();
        assert!(k.to_bytes().is_err());
        // truncated input never panics
        let b = kit().to_bytes().unwrap();
        for n in 0..b.len() {
            let _ = Kit::from_bytes(&b[..n]);
        }
    }
}
