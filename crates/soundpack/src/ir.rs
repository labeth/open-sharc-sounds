// ENGMODEL-OWNER-UNIT: FU-SND-PACK
//! Impulse response container, kind `OHSI` (docs/formats.md §5).
//!
//! Chunks: `IRHD` header, `SAMP` samples, `META`, `LICN`. Samples are channel-major
//! `[channel][n]`, either f32 or Q15 with one f32 scale per channel. The unit runs at 48 kHz;
//! [`Ir::check_for_unit`] enforces that and the length limit.

use crate::bytes::{Reader, Writer};
use crate::container::{Container, ContainerBuilder, Kind};
use crate::licence::{self, Provenance};
use crate::meta::{self, Meta};
use crate::{Error, Result};
use alloc::vec::Vec;

pub const TAG_HEADER: [u8; 4] = *b"IRHD";
pub const TAG_SAMPLES: [u8; 4] = *b"SAMP";
pub const UNIT_SAMPLE_RATE: u32 = 48_000;
/// Longest IR the container accepts (about 21.8 s at 48 kHz).
pub const MAX_LENGTH: u32 = 1 << 20;
const HEADER_LEN: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum Phase {
    /// As recorded (after resampling and trimming).
    Original = 0,
    /// Converted to minimum phase (same magnitude response, energy moved to the start).
    Minimum = 1,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum Normalisation {
    None = 0,
    /// Largest absolute sample = target (default 1.0, i.e. 0 dBFS).
    Peak = 1,
    /// Sum of squares over all channels' mean = 1 (unit energy: 0 dB gain for white noise).
    Energy = 2,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum SampleType {
    F32 = 0,
    /// `f32 scale[channels]`, then `i16 q[channels][n]`; value = q · scale / 32767.
    Q15 = 1,
}

/// Chunk `IRHD`.
#[derive(Debug, Clone, PartialEq)]
pub struct IrHeader {
    pub sample_rate: u32,
    pub phase: Phase,
    pub normalisation: Normalisation,
    /// Total gain the converter applied (normalisation and user gain), dB.
    pub applied_gain_db: f32,
    pub source_rate: u32,
    /// Length of the source file, in source samples.
    pub source_length: u32,
    /// Bits per sample of the source; bit 8 set for floating point.
    pub source_format: u32,
    /// Fraction of the (resampled) energy kept after trimming, 0..=1.
    pub kept_energy: f32,
    /// Samples removed from the start (pre-delay trimming).
    pub leading_trim: u32,
    /// Length of the fade-out at the end, samples.
    pub fade_length: u32,
    pub sample_type: SampleType,
}

impl Default for IrHeader {
    // TRLC-LINKS: REQ-SND-306
    fn default() -> Self {
        IrHeader {
            sample_rate: UNIT_SAMPLE_RATE,
            phase: Phase::Original,
            normalisation: Normalisation::None,
            applied_gain_db: 0.0,
            source_rate: UNIT_SAMPLE_RATE,
            source_length: 0,
            source_format: 0,
            kept_energy: 1.0,
            leading_trim: 0,
            fade_length: 0,
            sample_type: SampleType::F32,
        }
    }
}

/// A complete IR.
#[derive(Debug, Clone, PartialEq)]
pub struct Ir {
    pub header: IrHeader,
    /// `channels[c][n]`, all channels the same length.
    pub channels: Vec<Vec<f32>>,
    pub meta: Meta,
    pub provenance: Provenance,
}

/// Peak absolute value of samples.
// TRLC-LINKS: REQ-SND-306
fn peak<'a>(x: impl Iterator<Item = &'a f32>) -> f32 {
    x.fold(0f32, |a, &x| a.max(x.abs()))
}

/// One sample as Q15 of `scale`, rounded half away from zero and clamped to ±32767.
// TRLC-LINKS: REQ-SND-306
fn q15(x: f32, sc: f32) -> u16 {
    let q = if sc == 0.0 { 0.0 } else { x / sc * 32767.0 };
    let q = if q >= 0.0 { q + 0.5 } else { q - 0.5 } as i32;
    q.clamp(-32767, 32767) as i16 as u16
}

/// Chunk `SAMP` of Q15 samples: one scale per channel, then the channels, padded to 4 bytes.
// TRLC-LINKS: REQ-SND-306
fn encode_q15(channels: &[Vec<f32>], s: &mut Writer) {
    let scales: Vec<f32> = channels.iter().map(|c| peak(c.iter())).collect();
    scales.iter().for_each(|&x| s.f32(x));
    for (c, &sc) in channels.iter().zip(&scales) {
        c.iter().for_each(|&x| s.u16(q15(x, sc)));
    }
    s.align(4);
}

// TRLC-LINKS: REQ-SND-306
fn sample_type(code: u32) -> Result<SampleType> {
    match code {
        0 => Ok(SampleType::F32),
        1 => Ok(SampleType::Q15),
        _ => Err(Error::Invalid("sample type")),
    }
}

// TRLC-LINKS: REQ-SND-306
fn phase(code: u32) -> Result<Phase> {
    match code {
        0 => Ok(Phase::Original),
        1 => Ok(Phase::Minimum),
        _ => Err(Error::Invalid("phase")),
    }
}

// TRLC-LINKS: REQ-SND-306
fn normalisation(code: u32) -> Result<Normalisation> {
    match code {
        0 => Ok(Normalisation::None),
        1 => Ok(Normalisation::Peak),
        2 => Ok(Normalisation::Energy),
        _ => Err(Error::Invalid("normalisation")),
    }
}

/// Chunk `IRHD` as read: the header plus the sample count and channel count.
// TRLC-LINKS: REQ-SND-306
fn read_header(bytes: &[u8]) -> Result<(IrHeader, usize, usize)> {
    let mut r = Reader::new(bytes);
    let sample_rate = r.u32()?;
    let n = r.count(MAX_LENGTH, "IR length")?;
    let nch = r.count(2, "IR channel count")?;
    let sample_type = sample_type(r.u32()?)?;
    let phase = phase(r.u32()?)?;
    let normalisation = normalisation(r.u32()?)?;
    let applied_gain_db = r.f32()?;
    let source_rate = r.u32()?;
    let source_length = r.u32()?;
    let source_format = r.u32()?;
    let kept_energy = r.f32()?;
    let leading_trim = r.u32()?;
    let _peak = r.f32()?;
    let fade_length = r.u32()?;
    let header = IrHeader {
        sample_rate,
        phase,
        normalisation,
        applied_gain_db,
        source_rate,
        source_length,
        source_format,
        kept_energy,
        leading_trim,
        fade_length,
        sample_type,
    };
    Ok((header, n, nch))
}

/// `n` samples, each read by `f`.
// TRLC-LINKS: REQ-SND-306
fn read_n(n: usize, mut f: impl FnMut() -> Result<f32>) -> Result<Vec<f32>> {
    let mut v = Vec::with_capacity(n);
    for _ in 0..n {
        v.push(f()?);
    }
    Ok(v)
}

/// Chunk `SAMP` of Q15 samples: `nch` scales, then `nch` channels of `n` samples.
// TRLC-LINKS: REQ-SND-306
fn read_q15(s: &mut Reader<'_>, n: usize, nch: usize) -> Result<Vec<Vec<f32>>> {
    let scales = s.f32_vec(nch)?;
    scales
        .into_iter()
        .map(|sc| read_n(n, || Ok(s.u16()? as i16 as f32 * sc / 32767.0)))
        .collect()
}

impl Ir {
    // TRLC-LINKS: REQ-SND-306
    pub fn len(&self) -> usize {
        self.channels.first().map_or(0, |c| c.len())
    }
    // TRLC-LINKS: REQ-SND-306
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Channel count and equal, bounded channel lengths.
    // TRLC-LINKS: REQ-SND-306
    fn validate_shape(&self) -> Result<()> {
        let n = self.len();
        if self.channels.is_empty() || self.channels.len() > 2 {
            return Err(Error::Invalid("IR channel count"));
        }
        let ragged = self.channels.iter().any(|c| c.len() != n);
        if n == 0 || n > MAX_LENGTH as usize || ragged {
            return Err(Error::Invalid("IR length"));
        }
        Ok(())
    }

    // TRLC-LINKS: REQ-SND-306
    fn validate(&self) -> Result<()> {
        self.validate_shape()?;
        if self.channels.iter().flatten().any(|x| !x.is_finite()) {
            return Err(Error::Invalid("non-finite sample"));
        }
        if self.header.sample_rate == 0 {
            return Err(Error::Invalid("sample rate"));
        }
        if !(0.0..=1.0).contains(&self.header.kept_energy) {
            return Err(Error::Invalid("kept energy"));
        }
        Ok(())
    }

    /// Extra rules for loading on the unit.
    // TRLC-LINKS: REQ-SND-306
    pub fn check_for_unit(&self) -> Result<()> {
        self.validate()?;
        if self.header.sample_rate != UNIT_SAMPLE_RATE {
            return Err(Error::Invalid("IR sample rate is not 48 kHz"));
        }
        Ok(())
    }

    /// Chunk `IRHD`.
    // TRLC-LINKS: REQ-SND-306
    fn encode_header(&self) -> Vec<u8> {
        let h = &self.header;
        let mut w = Writer::new();
        w.u32(h.sample_rate);
        w.u32(self.len() as u32);
        w.u32(self.channels.len() as u32);
        w.u32(h.sample_type as u32);
        w.u32(h.phase as u32);
        w.u32(h.normalisation as u32);
        w.f32(h.applied_gain_db);
        w.u32(h.source_rate);
        w.u32(h.source_length);
        w.u32(h.source_format);
        w.f32(h.kept_energy);
        w.u32(h.leading_trim);
        w.f32(peak(self.channels.iter().flatten()));
        w.u32(h.fade_length);
        w.u32(0);
        w.u32(0);
        debug_assert_eq!(w.len(), HEADER_LEN);
        w.into_inner()
    }

    /// Chunk `SAMP`.
    // TRLC-LINKS: REQ-SND-306
    fn encode_samples(&self) -> Vec<u8> {
        let mut s = Writer::new();
        match self.header.sample_type {
            SampleType::F32 => self.channels.iter().flatten().for_each(|&x| s.f32(x)),
            SampleType::Q15 => encode_q15(&self.channels, &mut s),
        }
        s.into_inner()
    }

    // TRLC-LINKS: REQ-SND-306
    pub fn to_bytes(&self) -> Result<Vec<u8>> {
        self.validate()?;
        if self.provenance.check().is_err() {
            return Err(Error::Invalid("licence"));
        }
        Ok(ContainerBuilder::new(Kind::Ir)
            .flags(self.provenance.container_flags())
            .chunk(TAG_HEADER, self.encode_header())
            .chunk(TAG_SAMPLES, self.encode_samples())
            .chunk(meta::TAG, self.meta.encode())
            .chunk(licence::TAG, self.provenance.encode())
            .build())
    }

    // TRLC-LINKS: REQ-SND-306
    pub fn from_bytes(bytes: &[u8]) -> Result<Self> {
        let c = Container::parse_kind(bytes, Kind::Ir)?;
        Self::from_container(&c)
    }

    // TRLC-LINKS: REQ-SND-306, REQ-SND-972
    pub fn from_container(c: &Container<'_>) -> Result<Self> {
        c.check_once(&[])?;
        let (header, n, nch) = read_header(c.require(&TAG_HEADER)?)?;
        if n == 0 || nch == 0 {
            return Err(Error::Invalid("empty IR"));
        }
        let mut s = Reader::new(c.require(&TAG_SAMPLES)?);
        let channels = match header.sample_type {
            SampleType::F32 => (0..nch).map(|_| s.f32_vec(n)).collect::<Result<Vec<_>>>()?,
            SampleType::Q15 => read_q15(&mut s, n, nch)?,
        };
        let meta = match c.chunk(&meta::TAG) {
            Some(d) => Meta::decode(d)?,
            None => Meta::default(),
        };
        let ir = Ir {
            header,
            channels,
            meta,
            provenance: Provenance::decode(c.require(&licence::TAG)?)?,
        };
        ir.validate()?;
        ir.provenance.check_container_flags(c.flags)?;
        Ok(ir)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::tests::test_provenance;
    use alloc::vec;

    fn decay(n: usize) -> Vec<f32> {
        let mut s = 1u32;
        (0..n)
            .map(|i| {
                s = s.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let r = (s >> 8) as f32 / (1u32 << 24) as f32 * 2.0 - 1.0;
                r * (1.0 - i as f32 / n as f32)
            })
            .collect()
    }

    // TRLC-LINKS: REQ-SND-306
    #[test]
    fn round_trip_f32_and_q15() {
        let ir = Ir {
            header: IrHeader {
                phase: Phase::Minimum,
                normalisation: Normalisation::Peak,
                kept_energy: 0.999,
                ..Default::default()
            },
            channels: vec![decay(1000), decay(1000)],
            meta: Meta::default(),
            provenance: test_provenance(),
        };
        let b = ir.to_bytes().unwrap();
        let d = Ir::from_bytes(&b).unwrap();
        assert_eq!(d, ir);
        d.check_for_unit().unwrap();

        let mut q = ir.clone();
        q.header.sample_type = SampleType::Q15;
        let b = q.to_bytes().unwrap();
        let d = Ir::from_bytes(&b).unwrap();
        for (a, b) in ir
            .channels
            .iter()
            .flatten()
            .zip(d.channels.iter().flatten())
        {
            assert!((a - b).abs() <= 0.5 / 32767.0 + 1e-7);
        }
    }

    // TRLC-LINKS: REQ-SND-306
    #[test]
    fn rejects_bad_irs() {
        let mut ir = Ir {
            header: IrHeader::default(),
            channels: vec![vec![0.5; 10], vec![0.5; 9]],
            meta: Meta::default(),
            provenance: test_provenance(),
        };
        assert!(ir.to_bytes().is_err());
        ir.channels[1].push(f32::INFINITY);
        assert!(ir.to_bytes().is_err());
        ir.channels[1][9] = 0.0;
        ir.header.sample_rate = 44_100;
        let b = ir.to_bytes().unwrap();
        assert!(Ir::from_bytes(&b).unwrap().check_for_unit().is_err());
    }
}
