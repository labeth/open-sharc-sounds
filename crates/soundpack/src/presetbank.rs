// ENGMODEL-OWNER-UNIT: FU-SND-PACK
//! Block preset bank, magic `OHSB` (docs/formats.md §10): named parameter sets for one engine
//! block type, applied by the host as one parameter write to the block's slot. Each preset
//! stores its own parameter count: blocks only ever append parameters (never reorder), so a
//! preset written for an older block sets the first `count` values and leaves the rest.
//!
//! ```text
//! PBHD  u32 block type, u32 preset count, u32 reserved[2]                    (16 bytes)
//! PRSE  per preset, in order: string name, string category, u32 count, f32 values[count]
//! META, LICN as in every item
//! ```

use crate::bytes::{Reader, Writer};
use crate::container::{Container, ContainerBuilder, Kind, FLAG_NOT_FOR_REDISTRIBUTION};
use crate::licence::{self, Provenance};
use crate::meta::{self, Meta};
use crate::{Error, Result};
use alloc::string::String;
use alloc::vec::Vec;

pub const TAG_HEADER: [u8; 4] = *b"PBHD";
pub const TAG_PRESET: [u8; 4] = *b"PRSE";
pub const MAX_PRESETS: u32 = 1024;
pub const MAX_PARAMS: u32 = 256;

#[derive(Debug, Clone, PartialEq)]
pub struct BlockPreset {
    pub name: String,
    /// Library category, e.g. `keys`, `pad`, `bass`.
    pub category: String,
    pub values: Vec<f32>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PresetBank {
    /// Engine block type (dsp/proto/blocks.toml `type`).
    pub block_type: u32,
    pub presets: Vec<BlockPreset>,
    pub meta: Meta,
    pub provenance: Provenance,
}

impl PresetBank {
    // TRLC-LINKS: REQ-SND-312
    fn validate(&self) -> Result<()> {
        if self.presets.is_empty() || self.presets.len() > MAX_PRESETS as usize {
            return Err(Error::Invalid("preset count"));
        }
        for p in &self.presets {
            if p.values.is_empty()
                || p.values.len() > MAX_PARAMS as usize
                || p.values.iter().any(|x| !x.is_finite())
            {
                return Err(Error::Invalid("preset values"));
            }
        }
        Ok(())
    }

    // TRLC-LINKS: REQ-SND-312
    pub fn to_bytes(&self) -> Result<Vec<u8>> {
        self.validate()?;
        if self.provenance.check().is_err() {
            return Err(Error::Invalid("licence"));
        }
        let mut h = Writer::new();
        for v in [self.block_type, self.presets.len() as u32, 0, 0] {
            h.u32(v);
        }
        let flags = if self.provenance.redistributable {
            0
        } else {
            FLAG_NOT_FOR_REDISTRIBUTION
        };
        let mut b = ContainerBuilder::new(Kind::PresetBank)
            .flags(flags)
            .chunk(TAG_HEADER, h.into_inner());
        for p in &self.presets {
            let mut w = Writer::new();
            w.string(&p.name);
            w.string(&p.category);
            w.u32(p.values.len() as u32);
            p.values.iter().for_each(|&x| w.f32(x));
            b.push(TAG_PRESET, w.into_inner());
        }
        Ok(b.chunk(meta::TAG, self.meta.encode())
            .chunk(licence::TAG, self.provenance.encode())
            .build())
    }

    // TRLC-LINKS: REQ-SND-312
    pub fn from_bytes(bytes: &[u8]) -> Result<Self> {
        let c = Container::parse_kind(bytes, Kind::PresetBank)?;
        Self::from_container(&c)
    }

    // TRLC-LINKS: REQ-SND-312
    pub fn from_container(c: &Container<'_>) -> Result<Self> {
        let mut r = Reader::new(c.require(&TAG_HEADER)?);
        let block_type = r.u32()?;
        let n = r.count(MAX_PRESETS, "preset count")?;
        let chunks: Vec<_> = c.chunks_with(&TAG_PRESET).collect();
        if chunks.len() != n {
            return Err(Error::Invalid("preset chunks"));
        }
        let mut presets = Vec::with_capacity(n);
        for ch in chunks {
            let mut r = Reader::new(ch.data);
            let name = r.string()?;
            let category = r.string()?;
            let k = r.count(MAX_PARAMS, "preset values")?;
            let mut values = Vec::with_capacity(k);
            for _ in 0..k {
                values.push(r.f32()?);
            }
            presets.push(BlockPreset {
                name,
                category,
                values,
            });
        }
        let b = PresetBank {
            block_type,
            presets,
            meta: c
                .chunk(&meta::TAG)
                .map(Meta::decode)
                .transpose()?
                .unwrap_or_default(),
            provenance: Provenance::decode(c.require(&licence::TAG)?)?,
        };
        b.validate()?;
        Ok(b)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::string::ToString;
    use alloc::vec;

    // TRLC-LINKS: REQ-SND-312
    #[test]
    fn round_trip_and_checks() {
        let b = PresetBank {
            block_type: 44,
            presets: vec![
                BlockPreset {
                    name: "Bell".into(),
                    category: "keys".into(),
                    values: vec![-12.0, 12.0, 2.0],
                },
                BlockPreset {
                    name: "Bass".into(),
                    category: "bass".into(),
                    values: vec![-9.0],
                },
            ],
            meta: Meta::new(),
            provenance: Provenance {
                spdx: "GPL-3.0-or-later".to_string(),
                redistributable: true,
                ..Default::default()
            },
        };
        let x = b.to_bytes().unwrap();
        assert_eq!(PresetBank::from_bytes(&x).unwrap(), b);
        let mut bad = b.clone();
        bad.presets[0].values.clear();
        assert!(bad.to_bytes().is_err());
        for n in 0..x.len() {
            let _ = PresetBank::from_bytes(&x[..n]);
        }
    }
}
