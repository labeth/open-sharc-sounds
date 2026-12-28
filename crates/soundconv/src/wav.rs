// ENGMODEL-OWNER-UNIT: FU-SND-CONV
//! WAV reader: RIFF/WAVE with PCM (8-bit unsigned, 16/24/32-bit signed), IEEE float (32/64)
//! and WAVE_FORMAT_EXTENSIBLE carrying either. Sources: Microsoft "Multimedia Programming
//! Interface and Data Specifications 1.0" (RIFF, fmt, data) and the WAVE_FORMAT_EXTENSIBLE
//! description (KSDATAFORMAT_SUBTYPE_PCM / _IEEE_FLOAT GUIDs).

use std::fmt;

#[derive(Debug, Clone, PartialEq)]
pub struct Wav {
    pub sample_rate: u32,
    pub bits: u16,
    pub float: bool,
    /// `channels[c][n]`, samples scaled to [-1, 1).
    pub channels: Vec<Vec<f64>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WavError(pub String);

impl fmt::Display for WavError {
    // TRLC-LINKS: REQ-SND-323
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "WAV: {}", self.0)
    }
}
impl std::error::Error for WavError {}

// TRLC-LINKS: REQ-SND-323
fn err<T>(s: &str) -> Result<T, WavError> {
    Err(WavError(s.into()))
}

// TRLC-LINKS: REQ-SND-323
fn u16le(b: &[u8], o: usize) -> u16 {
    u16::from_le_bytes([b[o], b[o + 1]])
}
// TRLC-LINKS: REQ-SND-323
fn u32le(b: &[u8], o: usize) -> u32 {
    u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]])
}

/// GUID tail shared by the KSDATAFORMAT subtypes (after the 2-byte format code).
const KS_GUID_TAIL: [u8; 14] = [
    0x00, 0x00, 0x00, 0x00, 0x10, 0x00, 0x80, 0x00, 0x00, 0xAA, 0x00, 0x38, 0x9B, 0x71,
];

/// The `fmt ` chunk fields this reader uses (format code resolved through EXTENSIBLE).
#[derive(Clone, Copy)]
struct Fmt {
    code: u16,
    channels: u16,
    rate: u32,
    align: u16,
    bits: u16,
}

// TRLC-LINKS: REQ-SND-323
fn read_fmt(body: &[u8]) -> Result<Fmt, WavError> {
    if body.len() < 16 {
        return err("fmt chunk too short");
    }
    let mut code = u16le(body, 0);
    if code == 0xFFFE {
        if body.len() < 40 {
            return err("extensible fmt chunk too short");
        }
        if body[26..40] != KS_GUID_TAIL {
            return err("unknown extensible subformat");
        }
        code = u16le(body, 24);
    }
    Ok(Fmt {
        code,
        channels: u16le(body, 2),
        rate: u32le(body, 4),
        align: u16le(body, 12),
        bits: u16le(body, 14),
    })
}

/// The last `fmt ` and `data` chunks of the RIFF body after the 12-byte header.
// TRLC-LINKS: REQ-SND-323
fn find_chunks(b: &[u8]) -> Result<(Option<Fmt>, Option<&[u8]>), WavError> {
    let mut pos = 12;
    let mut fmt = None;
    let mut data = None;
    // `pos` can be anything after a chunk of a false size, also where `usize` has 32 bits, as in the browser
    while b.len().saturating_sub(pos) >= 8 {
        let id = &b[pos..pos + 4];
        let size = u32le(b, pos + 4) as usize;
        let start = pos + 8;
        // A streamed file may carry a placeholder size; clamp to the file.
        let end = start.saturating_add(size).min(b.len());
        let body = &b[start..end];
        match id {
            b"fmt " => fmt = Some(read_fmt(body)?),
            b"data" => data = Some(body),
            _ => {}
        }
        pos = start.saturating_add(size).saturating_add(size & 1);
    }
    Ok((fmt, data))
}

/// Whether the samples are floating point; refuses formats and depths this reader lacks.
// TRLC-LINKS: REQ-SND-323
fn is_float(code: u16, bits: u16) -> Result<bool, WavError> {
    match (code, bits) {
        (1, 8 | 16 | 24 | 32) => Ok(false),
        (3, 32 | 64) => Ok(true),
        (1, _) | (3, _) => err("unsupported bit depth"),
        _ => err("unsupported format (only PCM and IEEE float)"),
    }
}

/// One sample, scaled to [-1, 1).
// TRLC-LINKS: REQ-SND-323
fn sample(s: &[u8], float: bool, bits: u16) -> f64 {
    match (float, bits) {
        (false, 8) => (s[0] as f64 - 128.0) / 128.0,
        (false, 16) => i16::from_le_bytes([s[0], s[1]]) as f64 / 32768.0,
        (false, 24) => (i32::from_le_bytes([0, s[0], s[1], s[2]]) >> 8) as f64 / 8_388_608.0,
        (false, 32) => i32::from_le_bytes([s[0], s[1], s[2], s[3]]) as f64 / 2_147_483_648.0,
        (true, 32) => f32::from_le_bytes([s[0], s[1], s[2], s[3]]) as f64,
        (true, 64) => f64::from_le_bytes(s.try_into().unwrap()),
        _ => unreachable!(),
    }
}

/// De-interleave whole frames into channels.
// TRLC-LINKS: REQ-SND-323
fn decode(data: &[u8], f: Fmt, float: bool) -> Vec<Vec<f64>> {
    let bps = (f.bits as usize).div_ceil(8);
    let align = f.align as usize;
    let frames = data.len() / align;
    let mut channels = vec![Vec::with_capacity(frames); f.channels as usize];
    for frame in data.chunks_exact(align) {
        for (chan, s) in channels.iter_mut().zip(frame.chunks_exact(bps)) {
            chan.push(sample(s, float, f.bits));
        }
    }
    channels
}

// TRLC-LINKS: REQ-SND-323
fn is_riff_wave(b: &[u8]) -> bool {
    b.len() >= 12 && &b[0..4] == b"RIFF" && &b[8..12] == b"WAVE"
}

// TRLC-LINKS: REQ-SND-323
// ENGMODEL-LINKS: IF-REF-RIFF-WAVE, DO-SND-IR-WAV
pub fn parse(b: &[u8]) -> Result<Wav, WavError> {
    if !is_riff_wave(b) {
        return err("not a RIFF/WAVE file");
    }
    let (fmt, data) = find_chunks(b)?;
    let Some(f) = fmt else {
        return err("no fmt chunk");
    };
    let Some(data) = data else {
        return err("no data chunk");
    };
    if f.channels == 0 || f.rate == 0 {
        return err("zero channels or sample rate");
    }
    let bps = (f.bits as usize).div_ceil(8);
    if f.align as usize != bps * f.channels as usize {
        return err("block align does not match channels x sample size");
    }
    let float = is_float(f.code, f.bits)?;
    let channels = decode(data, f, float);
    if channels.iter().flatten().any(|x| !x.is_finite()) {
        return err("non-finite samples");
    }
    Ok(Wav {
        sample_rate: f.rate,
        bits: f.bits,
        float,
        channels,
    })
}

/// Sample format of a written WAV.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WavFormat {
    pub rate: u32,
    pub bits: u16,
    pub float: bool,
    /// Write WAVE_FORMAT_EXTENSIBLE instead of the plain format code.
    pub extensible: bool,
}

/// Append one sample in format `f`.
// TRLC-LINKS: REQ-SND-340
fn encode_sample(f: &WavFormat, x: f64, data: &mut Vec<u8>) {
    match (f.float, f.bits) {
        (false, 8) => data.push(((x * 128.0).round().clamp(-128.0, 127.0) as i32 + 128) as u8),
        (false, 16) => data.extend_from_slice(
            &((x * 32768.0).round().clamp(-32768.0, 32767.0) as i16).to_le_bytes(),
        ),
        (false, 24) => {
            let v = (x * 8_388_608.0).round().clamp(-8_388_608.0, 8_388_607.0) as i32;
            data.extend_from_slice(&v.to_le_bytes()[..3]);
        }
        (false, 32) => data.extend_from_slice(
            &((x * 2_147_483_648.0)
                .round()
                .clamp(-2_147_483_648.0, 2_147_483_647.0) as i32)
                .to_le_bytes(),
        ),
        (true, 32) => data.extend_from_slice(&(x as f32).to_le_bytes()),
        (true, 64) => data.extend_from_slice(&x.to_le_bytes()),
        _ => panic!("unsupported test format"),
    }
}

/// The `fmt ` chunk body for `nch` channels.
// TRLC-LINKS: REQ-SND-340
fn fmt_chunk(f: &WavFormat, nch: u16) -> Vec<u8> {
    let bps = (f.bits / 8) as usize;
    let code: u16 = if f.float { 3 } else { 1 };
    let mut fmt = Vec::new();
    fmt.extend_from_slice(&(if f.extensible { 0xFFFE } else { code }).to_le_bytes());
    fmt.extend_from_slice(&nch.to_le_bytes());
    fmt.extend_from_slice(&f.rate.to_le_bytes());
    fmt.extend_from_slice(&(f.rate * bps as u32 * nch as u32).to_le_bytes());
    fmt.extend_from_slice(&((bps as u16) * nch).to_le_bytes());
    fmt.extend_from_slice(&f.bits.to_le_bytes());
    if f.extensible {
        fmt.extend_from_slice(&22u16.to_le_bytes());
        fmt.extend_from_slice(&f.bits.to_le_bytes());
        fmt.extend_from_slice(&0u32.to_le_bytes());
        fmt.extend_from_slice(&code.to_le_bytes());
        fmt.extend_from_slice(&KS_GUID_TAIL);
    }
    fmt
}

/// Write a WAV (used by tests to generate input files, and by `soundconv render-ir`).
// TRLC-LINKS: REQ-SND-340
pub fn write(f: &WavFormat, ch: &[Vec<f64>]) -> Vec<u8> {
    let nch = ch.len() as u16;
    let bps = (f.bits / 8) as usize;
    let frames = ch.first().map_or(0, |c| c.len());
    let mut data = Vec::with_capacity(frames * bps * nch as usize);
    for i in 0..frames {
        ch.iter().for_each(|c| encode_sample(f, c[i], &mut data));
    }
    let fmt = fmt_chunk(f, nch);
    let mut out = Vec::new();
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(b"WAVE");
    // An odd-sized unknown chunk first, to exercise the pad-byte rule.
    out.extend_from_slice(b"LIST");
    out.extend_from_slice(&3u32.to_le_bytes());
    out.extend_from_slice(&[1, 2, 3, 0]);
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&(fmt.len() as u32).to_le_bytes());
    out.extend_from_slice(&fmt);
    out.extend_from_slice(b"data");
    out.extend_from_slice(&(data.len() as u32).to_le_bytes());
    out.extend_from_slice(&data);
    if data.len() % 2 == 1 {
        out.push(0);
    }
    let riff = (out.len() - 8) as u32;
    out[4..8].copy_from_slice(&riff.to_le_bytes());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two-channel `write` → `parse` at 44.1 kHz: channel 0 comes back within `tol`.
    fn check_round_trip(f: &WavFormat, sig: &[f64], tol: f64) {
        let sig2: Vec<f64> = sig.iter().map(|x| -x * 0.5).collect();
        let b = write(f, &[sig.to_vec(), sig2]);
        let w = parse(&b).unwrap();
        assert_eq!(w.sample_rate, 44_100);
        assert_eq!(w.channels.len(), 2);
        assert_eq!(w.channels[0].len(), 101);
        let (bits, float) = (f.bits, f.float);
        for (a, b) in sig.iter().zip(&w.channels[0]) {
            assert!((a - b).abs() <= tol, "{bits} {float}");
        }
    }

    // TRLC-LINKS: REQ-SND-323, REQ-SND-340
    #[test]
    fn all_formats_round_trip() {
        let sig: Vec<f64> = (0..101).map(|i| ((i as f64) * 0.3).sin() * 0.9).collect();
        for (bits, float, tol) in [
            (8u16, false, 1.0 / 128.0),
            (16, false, 1.0 / 32768.0),
            (24, false, 1.0 / 8_388_608.0),
            (32, false, 1e-9),
            (32, true, 1e-7),
            (64, true, 0.0),
        ] {
            for extensible in [false, true] {
                let f = WavFormat {
                    rate: 44_100,
                    bits,
                    float,
                    extensible,
                };
                check_round_trip(&f, &sig, tol);
            }
        }
    }

    // TRLC-LINKS: REQ-SND-323
    #[test]
    fn rejects_garbage() {
        assert!(parse(b"RIFF\0\0\0\0WAVE").is_err());
        assert!(parse(b"not a wav").is_err());
        let endless = b"RIFF\0\0\0\0WAVEjunk\xff\xff\xff\xff12345678";
        assert!(parse(endless).is_err());
        let f = WavFormat {
            rate: 48_000,
            bits: 16,
            float: false,
            extensible: false,
        };
        let mut b = write(&f, &[vec![0.0; 4]]);
        // Corrupt the format code to ADPCM (2).
        let p = b.windows(4).position(|w| w == b"fmt ").unwrap() + 8;
        b[p] = 2;
        assert!(parse(&b).is_err());
    }
}
