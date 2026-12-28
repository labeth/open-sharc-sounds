// ENGMODEL-OWNER-UNIT: FU-SND-PACK
//! The chunked container shared by models, IRs and packs (docs/formats.md §2).
//!
//! ```text
//! 0x00 magic [4]          "OHSM" model | "OHSI" IR | "OHSP" pack
//! 0x04 major u16, minor u16
//! 0x08 chunk count u32
//! 0x0C total size u32     bytes, header to end of last chunk
//! 0x10 flags u32          bit 0: not for redistribution
//! 0x14 reserved u32 x 2   zero
//! 0x1C header CRC-32      over bytes 0x00..0x1C, then the whole directory
//! 0x20 directory          count x {tag [4], offset u32, size u32, CRC-32 u32}
//!      chunks             each at a 16-byte aligned offset, zero padding between
//! ```
//!
//! Readers reject an unknown major version and ignore chunk tags they do not know, so a minor
//! version can add chunks without breaking old firmware.

use crate::bytes::Reader;
use crate::crc32::{crc32, Crc32};
use crate::{Error, Result};
use alloc::vec::Vec;

pub const MAJOR: u16 = 1;
pub const MINOR: u16 = 0;
pub const HEADER_LEN: usize = 32;
pub const DIR_ENTRY_LEN: usize = 16;
pub const CHUNK_ALIGN: usize = 16;
/// Upper bound on chunks, so a hostile count cannot make a reader allocate without limit.
pub const MAX_CHUNKS: u32 = 4096;

/// Container flag: the content must not be redistributed (personal-use import).
pub const FLAG_NOT_FOR_REDISTRIBUTION: u32 = 1;

/// The file kinds. [`Kind::Patch`] is the host firmware's own preset file (`OHPR`,
/// [`crate::ohpr`]), not a chunked container: it only appears as a pack item.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Model,
    Ir,
    Pack,
    Kit,
    Wavetable,
    PresetBank,
    Patch,
    Module,
}

/// Every kind: its magic, file extension and code in a pack's manifest.
const KINDS: [(Kind, [u8; 4], &str, u32); 8] = [
    (Kind::Model, *b"OHSM", "ohm", 1),
    (Kind::Ir, *b"OHSI", "ohi", 2),
    (Kind::Pack, *b"OHSP", "ohp", 3),
    (Kind::Kit, *b"OHSK", "ohk", 4),
    (Kind::Wavetable, *b"OHSW", "ohw", 5),
    (Kind::PresetBank, *b"OHSB", "ohb", 6),
    (Kind::Patch, *b"OHPR", "ohr", 7),
    (Kind::Module, *b"OHSX", "ohx", 8),
];

impl Kind {
    /// The place in [`KINDS`], which has the kinds in the order of their declaration.
    // TRLC-LINKS: REQ-SND-300
    const fn row(self) -> &'static (Kind, [u8; 4], &'static str, u32) {
        &KINDS[self as usize]
    }
    // TRLC-LINKS: REQ-SND-300
    pub const fn magic(self) -> [u8; 4] {
        self.row().1
    }
    /// The kind of a chunked container ([`Kind::Patch`] is not one).
    // TRLC-LINKS: REQ-SND-301
    pub fn from_magic(m: [u8; 4]) -> Option<Kind> {
        let k = KINDS.iter().find(|k| k.1 == m)?.0;
        (k != Kind::Patch).then_some(k)
    }
    /// The conventional file extension.
    // TRLC-LINKS: REQ-SND-300
    pub const fn extension(self) -> &'static str {
        self.row().2
    }
    /// The kind's code in a pack's manifest.
    // TRLC-LINKS: REQ-SND-308
    pub const fn code(self) -> u32 {
        self.row().3
    }
    /// The kind of a manifest code; a pack holds no packs.
    // TRLC-LINKS: REQ-SND-307
    pub fn item(code: u32) -> Option<Kind> {
        let k = KINDS.iter().find(|k| k.3 == code)?.0;
        (k != Kind::Pack).then_some(k)
    }
}

/// One chunk of a parsed container (borrowed).
#[derive(Debug, Clone, Copy)]
pub struct Chunk<'a> {
    pub tag: [u8; 4],
    pub offset: usize,
    pub data: &'a [u8],
}

/// A parsed, checksum-verified container.
#[derive(Debug, Clone)]
pub struct Container<'a> {
    pub kind: Kind,
    pub major: u16,
    pub minor: u16,
    pub flags: u32,
    /// The container bytes (exactly `total size` long).
    pub bytes: &'a [u8],
    pub chunks: Vec<Chunk<'a>>,
}

/// The format version; only major version [`MAJOR`] is read.
// TRLC-LINKS: REQ-SND-302
fn read_version(r: &mut Reader<'_>) -> Result<(u16, u16)> {
    let major = r.u16()?;
    let minor = r.u16()?;
    if major != MAJOR {
        return Err(Error::UnsupportedVersion { major, minor });
    }
    Ok((major, minor))
}

/// The total size covers the directory and fits in the data.
// TRLC-LINKS: REQ-SND-301
fn check_total(total: usize, dir_end: usize, data_len: usize) -> Result<()> {
    if total > data_len {
        return Err(Error::Truncated);
    }
    if total < dir_end {
        return Err(Error::Invalid("total size"));
    }
    Ok(())
}

/// One directory entry and its chunk in `bytes`, which must start at or after `prev_end`.
// TRLC-LINKS: REQ-SND-301
fn read_chunk<'a>(r: &mut Reader<'_>, bytes: &'a [u8], prev_end: usize) -> Result<Chunk<'a>> {
    let tag: [u8; 4] = r.array()?;
    let offset = r.u32()? as usize;
    let size = r.u32()? as usize;
    let ccrc = r.u32()?;
    let end = offset
        .checked_add(size)
        .ok_or(Error::Invalid("chunk size"))?;
    // Chunks are stored in directory order, aligned, without overlap.
    let in_order = offset.is_multiple_of(CHUNK_ALIGN) && offset >= prev_end;
    if !in_order || end > bytes.len() {
        return Err(Error::Invalid("chunk placement"));
    }
    let data = &bytes[offset..end];
    if crc32(data) != ccrc {
        return Err(Error::ChunkChecksum(tag));
    }
    Ok(Chunk { tag, offset, data })
}

impl<'a> Container<'a> {
    /// Parse and verify every checksum. `data` may be longer than the container (e.g. read in
    /// whole sectors); the extra bytes are ignored.
    // TRLC-LINKS: REQ-SND-301, REQ-SND-302
    // ENGMODEL-LINKS: IF-SND-PACK, TR-SND-PACK-LOAD-CONTAINER-OK, TR-SND-PACK-LOAD-CONTAINER-BAD, EVT-SND-PACK-CONTAINER-VALID, EVT-SND-PACK-CHECK-FAILED, STATE-SND-PACK-LOAD-RECEIVED
    pub fn parse(data: &'a [u8]) -> Result<Self> {
        let mut r = Reader::new(data);
        let magic: [u8; 4] = r.array()?;
        // OHPR has its own layout (crate::ohpr), so from_magic does not name it
        let kind = Kind::from_magic(magic).ok_or(Error::BadMagic)?;
        let (major, minor) = read_version(&mut r)?;
        let count = r.count(MAX_CHUNKS, "chunk count")?;
        let total = r.u32()? as usize;
        let flags = r.u32()?;
        let _res0 = r.u32()?;
        let _res1 = r.u32()?;
        let hcrc = r.u32()?;
        let dir_end = HEADER_LEN + count * DIR_ENTRY_LEN;
        check_total(total, dir_end, data.len())?;
        let mut c = Crc32::new();
        c.update(&data[..0x1C]);
        c.update(&data[HEADER_LEN..dir_end]);
        if c.finish() != hcrc {
            return Err(Error::Checksum("container header"));
        }
        let bytes = &data[..total];
        let mut chunks = Vec::with_capacity(count);
        let mut prev_end = dir_end;
        for _ in 0..count {
            let ch = read_chunk(&mut r, bytes, prev_end)?;
            prev_end = ch.offset + ch.data.len();
            chunks.push(ch);
        }
        Ok(Container {
            kind,
            major,
            minor,
            flags,
            bytes,
            chunks,
        })
    }

    /// Parse, requiring a specific kind.
    // TRLC-LINKS: REQ-SND-301
    pub fn parse_kind(data: &'a [u8], kind: Kind) -> Result<Self> {
        let c = Self::parse(data)?;
        if c.kind != kind {
            return Err(Error::BadMagic);
        }
        Ok(c)
    }

    /// First chunk with `tag`.
    // TRLC-LINKS: REQ-SND-301, REQ-SND-302
    pub fn chunk(&self, tag: &[u8; 4]) -> Option<&'a [u8]> {
        self.chunks.iter().find(|c| &c.tag == tag).map(|c| c.data)
    }

    // TRLC-LINKS: REQ-SND-301, REQ-SND-315
    pub fn require(&self, tag: &[u8; 4]) -> Result<&'a [u8]> {
        self.chunk(tag).ok_or(Error::MissingChunk(*tag))
    }

    /// Refuses a chunk that comes twice, but for the tags in `many`: of two, a reader would silently use one.
    // TRLC-LINKS: REQ-SND-972
    pub fn check_once(&self, many: &[[u8; 4]]) -> Result<()> {
        let again = |(i, c): (usize, &Chunk<'_>)| {
            !many.contains(&c.tag) && self.chunks.iter().take(i).any(|o| o.tag == c.tag)
        };
        if self.chunks.iter().enumerate().any(again) {
            return Err(Error::Invalid("repeated chunk"));
        }
        Ok(())
    }

    /// All chunks with `tag`, in order.
    // TRLC-LINKS: REQ-SND-302
    pub fn chunks_with<'s>(&'s self, tag: &'s [u8; 4]) -> impl Iterator<Item = &'s Chunk<'a>> {
        self.chunks.iter().filter(move |c| &c.tag == tag)
    }
}

/// Builds a container from chunks.
#[derive(Debug, Clone)]
pub struct ContainerBuilder {
    kind: Kind,
    flags: u32,
    chunks: Vec<([u8; 4], Vec<u8>)>,
}

impl ContainerBuilder {
    // TRLC-LINKS: REQ-SND-300
    pub fn new(kind: Kind) -> Self {
        ContainerBuilder {
            kind,
            flags: 0,
            chunks: Vec::new(),
        }
    }
    // TRLC-LINKS: REQ-SND-300
    pub fn flags(mut self, flags: u32) -> Self {
        self.flags = flags;
        self
    }
    // TRLC-LINKS: REQ-SND-300
    pub fn chunk(mut self, tag: [u8; 4], data: Vec<u8>) -> Self {
        self.chunks.push((tag, data));
        self
    }
    // TRLC-LINKS: REQ-SND-300
    pub fn push(&mut self, tag: [u8; 4], data: Vec<u8>) {
        self.chunks.push((tag, data));
    }

    // TRLC-LINKS: REQ-SND-300
    // ENGMODEL-LINKS: IF-SND-PACK, DO-SND-CONTENT-ITEM
    pub fn build(self) -> Vec<u8> {
        let n = self.chunks.len();
        let dir_end = HEADER_LEN + n * DIR_ENTRY_LEN;
        let mut offsets = Vec::with_capacity(n);
        let mut pos = dir_end;
        for (_, d) in &self.chunks {
            pos = pos.div_ceil(CHUNK_ALIGN) * CHUNK_ALIGN;
            offsets.push(pos);
            pos += d.len();
        }
        let total = pos;
        let mut out = alloc::vec![0u8; total];
        out[0..4].copy_from_slice(&self.kind.magic());
        out[4..6].copy_from_slice(&MAJOR.to_le_bytes());
        out[6..8].copy_from_slice(&MINOR.to_le_bytes());
        out[8..12].copy_from_slice(&(n as u32).to_le_bytes());
        out[12..16].copy_from_slice(&(total as u32).to_le_bytes());
        out[16..20].copy_from_slice(&self.flags.to_le_bytes());
        for (i, ((tag, d), off)) in self.chunks.iter().zip(&offsets).enumerate() {
            let e = HEADER_LEN + i * DIR_ENTRY_LEN;
            out[e..e + 4].copy_from_slice(tag);
            out[e + 4..e + 8].copy_from_slice(&(*off as u32).to_le_bytes());
            out[e + 8..e + 12].copy_from_slice(&(d.len() as u32).to_le_bytes());
            out[e + 12..e + 16].copy_from_slice(&crc32(d).to_le_bytes());
            out[*off..*off + d.len()].copy_from_slice(d);
        }
        let mut c = Crc32::new();
        c.update(&out[..0x1C]);
        c.update(&out[HEADER_LEN..dir_end]);
        let h = c.finish();
        out[0x1C..0x20].copy_from_slice(&h.to_le_bytes());
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    fn sample() -> Vec<u8> {
        ContainerBuilder::new(Kind::Ir)
            .flags(FLAG_NOT_FOR_REDISTRIBUTION)
            .chunk(*b"AAAA", vec![1, 2, 3])
            .chunk(*b"BBBB", vec![9; 40])
            .chunk(*b"AAAA", vec![])
            .build()
    }

    /// The chunks of [`sample`]: tags, lookup and alignment.
    fn check_sample_chunks(c: &Container<'_>) {
        assert_eq!(c.chunk(b"AAAA").unwrap(), &[1, 2, 3]);
        assert_eq!(c.chunk(b"BBBB").unwrap().len(), 40);
        assert_eq!(c.chunks_with(b"AAAA").count(), 2);
        assert!(c.chunk(b"CCCC").is_none());
        assert!(c.chunks.iter().all(|ch| ch.offset % CHUNK_ALIGN == 0));
    }

    // TRLC-LINKS: REQ-SND-300
    #[test]
    fn round_trip() {
        let b = sample();
        let c = Container::parse(&b).unwrap();
        assert_eq!(c.kind, Kind::Ir);
        assert_eq!(c.flags, FLAG_NOT_FOR_REDISTRIBUTION);
        assert_eq!(c.chunks.len(), 3);
        check_sample_chunks(&c);
        // Sector padding after the container is ignored.
        let mut padded = b.clone();
        padded.resize(512, 0xFF);
        assert_eq!(Container::parse(&padded).unwrap().bytes.len(), b.len());
        assert!(Container::parse_kind(&b, Kind::Model).is_err());
    }

    /// Which bytes of `b` a checksum covers: the header, the directory and the chunks.
    fn covered_bytes(b: &[u8], c: &Container<'_>) -> Vec<bool> {
        let mut covered = vec![false; b.len()];
        covered[..HEADER_LEN + c.chunks.len() * DIR_ENTRY_LEN].fill(true);
        for ch in &c.chunks {
            covered[ch.offset..ch.offset + ch.data.len()].fill(true);
        }
        covered
    }

    // TRLC-LINKS: REQ-SND-301, REQ-SND-315
    #[test]
    fn every_single_byte_corruption_is_detected() {
        let b = sample();
        let ok = Container::parse(&b).unwrap();
        // Padding between chunks is the only part no checksum covers.
        let covered = covered_bytes(&b, &ok);
        for i in (0..b.len()).filter(|&i| covered[i]) {
            let mut m = b.clone();
            m[i] ^= 0x01;
            assert!(Container::parse(&m).is_err(), "byte {i} undetected");
        }
    }

    // TRLC-LINKS: REQ-SND-972
    #[test]
    fn a_chunk_comes_once() {
        let b = sample();
        let c = Container::parse(&b).unwrap();
        assert!(c.check_once(&[]).is_err());
        assert!(c.check_once(&[*b"BBBB"]).is_err());
        assert!(c.check_once(&[*b"AAAA"]).is_ok());
    }

    // TRLC-LINKS: REQ-SND-301, REQ-SND-302, REQ-SND-315
    #[test]
    fn truncation_and_version() {
        let b = sample();
        for n in 0..b.len() {
            assert!(Container::parse(&b[..n]).is_err());
        }
        let mut m = b.clone();
        m[4] = 2;
        assert_eq!(
            Container::parse(&m).unwrap_err(),
            Error::UnsupportedVersion { major: 2, minor: 0 }
        );
    }
}
