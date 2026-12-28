// ENGMODEL-OWNER-UNIT: FU-SND-PACK
//! Wavetable set, magic `OHSW` (docs/formats.md §9): band-limited single-cycle frames in the
//! engine wavetable synth's own layout (open-helixlt-firmware `lib/syn_wtk.h`): frame-major,
//! one table per mip level, each `len` samples plus wrap points up to `stride`.
//!
//! ```text
//! WTHD  u32 frames, u32 levels, u32 len, u32 stride, u32 harmonics at level 0,
//!       u32 reserved[3]                                                         (32 bytes)
//! WTDT  f32 table[frames][levels][stride]   (t[len + k] = t[k] for the wrap points)
//! META, LICN as in every item
//! ```

use crate::bytes::{Reader, Writer};
use crate::container::{Container, ContainerBuilder, Kind};
use crate::licence::{self, Provenance};
use crate::meta::{self, Meta};
use crate::{Error, Result};
use alloc::vec::Vec;

pub const TAG_HEADER: [u8; 4] = *b"WTHD";
pub const TAG_DATA: [u8; 4] = *b"WTDT";
/// Upper bounds the reader accepts.
pub const MAX_FRAMES: u32 = 256;
pub const MAX_LEVELS: u32 = 16;
pub const MAX_LEN: u32 = 4096;

/// A complete wavetable set.
#[derive(Debug, Clone, PartialEq)]
pub struct Wavetable {
    pub frames: u32,
    pub levels: u32,
    /// Samples per cycle.
    pub len: u32,
    /// Distance between tables (`len` plus wrap points).
    pub stride: u32,
    /// Harmonics kept at level 0 (informational; level L keeps fewer).
    pub harmonics: u32,
    /// `frames · levels · stride` values.
    pub data: Vec<f32>,
    pub meta: Meta,
    pub provenance: Provenance,
}

/// Frame and mip level counts within the reader's bounds.
// TRLC-LINKS: REQ-SND-311
fn counts_ok(frames: u32, levels: u32) -> bool {
    (1..=MAX_FRAMES).contains(&frames) && (1..=MAX_LEVELS).contains(&levels)
}

impl Wavetable {
    /// The table of `frame` at mip `level` (`stride` values).
    // TRLC-LINKS: REQ-SND-311
    pub fn table(&self, frame: u32, level: u32) -> &[f32] {
        let s = self.stride as usize;
        let o = ((frame * self.levels + level) as usize) * s;
        &self.data[o..o + s]
    }

    /// The wrap points of one table repeat its start, bit for bit.
    // TRLC-LINKS: REQ-SND-311
    fn wraps_ok(&self, t: &[f32]) -> bool {
        (self.len..self.stride)
            .all(|k| t[k as usize].to_bits() == t[(k - self.len) as usize].to_bits())
    }

    // TRLC-LINKS: REQ-SND-311
    fn validate(&self) -> Result<()> {
        if !counts_ok(self.frames, self.levels) {
            return Err(Error::Invalid("wavetable frames / levels"));
        }
        let len_ok = (2..=MAX_LEN).contains(&self.len);
        if !(len_ok && (self.len..=self.len + 8).contains(&self.stride)) {
            return Err(Error::Invalid("wavetable length / stride"));
        }
        if self.data.len() != (self.frames * self.levels * self.stride) as usize {
            return Err(Error::Invalid("wavetable data size"));
        }
        if self.data.iter().any(|x| !x.is_finite()) {
            return Err(Error::Invalid("non-finite sample"));
        }
        // The tables in frame-major, level-minor order are consecutive `stride` runs.
        if !self
            .data
            .chunks(self.stride as usize)
            .all(|t| self.wraps_ok(t))
        {
            return Err(Error::Invalid("wavetable wrap point"));
        }
        Ok(())
    }

    // TRLC-LINKS: REQ-SND-311
    pub fn to_bytes(&self) -> Result<Vec<u8>> {
        self.validate()?;
        if self.provenance.check().is_err() {
            return Err(Error::Invalid("licence"));
        }
        let mut h = Writer::new();
        for v in [
            self.frames,
            self.levels,
            self.len,
            self.stride,
            self.harmonics,
            0,
            0,
            0,
        ] {
            h.u32(v);
        }
        let mut d = Writer::new();
        self.data.iter().for_each(|&x| d.f32(x));
        Ok(ContainerBuilder::new(Kind::Wavetable)
            .flags(self.provenance.container_flags())
            .chunk(TAG_HEADER, h.into_inner())
            .chunk(TAG_DATA, d.into_inner())
            .chunk(meta::TAG, self.meta.encode())
            .chunk(licence::TAG, self.provenance.encode())
            .build())
    }

    // TRLC-LINKS: REQ-SND-311
    pub fn from_bytes(bytes: &[u8]) -> Result<Self> {
        let c = Container::parse_kind(bytes, Kind::Wavetable)?;
        Self::from_container(&c)
    }

    // TRLC-LINKS: REQ-SND-311
    pub fn from_container(c: &Container<'_>) -> Result<Self> {
        let mut r = Reader::new(c.require(&TAG_HEADER)?);
        let frames = r.u32()?;
        let levels = r.u32()?;
        let len = r.u32()?;
        let stride = r.u32()?;
        let harmonics = r.u32()?;
        let len_ok = len <= MAX_LEN && stride <= len + 8;
        if !(counts_ok(frames, levels) && len_ok) {
            return Err(Error::Invalid("wavetable header"));
        }
        let n = (frames * levels * stride) as usize;
        let data = Reader::new(c.require(&TAG_DATA)?).f32_vec(n)?;
        let w = Wavetable {
            frames,
            levels,
            len,
            stride,
            harmonics,
            data,
            meta: c
                .chunk(&meta::TAG)
                .map(Meta::decode)
                .transpose()?
                .unwrap_or_default(),
            provenance: Provenance::decode(c.require(&licence::TAG)?)?,
        };
        w.validate()?;
        Ok(w)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::string::ToString;
    use alloc::vec;

    fn wt() -> Wavetable {
        let (frames, levels, len, stride) = (2u32, 2u32, 4u32, 6u32);
        let mut data = vec![0f32; (frames * levels * stride) as usize];
        for t in data.chunks_mut(stride as usize) {
            for (i, v) in t.iter_mut().take(len as usize).enumerate() {
                *v = i as f32 * 0.25 - 0.5;
            }
            t[4] = t[0];
            t[5] = t[1];
        }
        Wavetable {
            frames,
            levels,
            len,
            stride,
            harmonics: 2,
            data,
            meta: Meta::new(),
            provenance: Provenance {
                spdx: "GPL-3.0-or-later".to_string(),
                redistributable: true,
                ..Default::default()
            },
        }
    }

    // TRLC-LINKS: REQ-SND-311
    #[test]
    fn round_trip_and_checks() {
        let w = wt();
        let b = w.to_bytes().unwrap();
        assert_eq!(Wavetable::from_bytes(&b).unwrap(), w);
        let mut bad = wt();
        bad.data[4] = 9.0; // wrap point no longer equals sample 0
        assert!(bad.to_bytes().is_err());
        let mut bad = wt();
        bad.stride = 20;
        assert!(bad.to_bytes().is_err());
        for n in 0..b.len() {
            let _ = Wavetable::from_bytes(&b[..n]);
        }
    }
}
