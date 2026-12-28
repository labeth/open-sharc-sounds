// ENGMODEL-OWNER-UNIT: FU-SND-PACK
//! Little-endian field encoding shared by all chunks.
//!
//! Every field is a multiple of 4 bytes and 4-byte aligned, because the SHARC addresses memory
//! in 32-bit words and the host copies chunks to it unchanged. Strings are `u32 length` + UTF-8
//! bytes + zero padding to a multiple of 4.

use crate::{Error, Result};
use alloc::string::String;
use alloc::vec::Vec;

/// Bounds-checked little-endian reader.
#[derive(Debug, Clone)]
pub struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    // TRLC-LINKS: REQ-SND-301
    pub fn new(data: &'a [u8]) -> Self {
        Reader { data, pos: 0 }
    }
    // TRLC-LINKS: REQ-SND-301
    pub fn pos(&self) -> usize {
        self.pos
    }
    // TRLC-LINKS: REQ-SND-301
    pub fn remaining(&self) -> usize {
        self.data.len() - self.pos
    }
    // TRLC-LINKS: REQ-SND-301
    pub fn bytes(&mut self, n: usize) -> Result<&'a [u8]> {
        let end = self.pos.checked_add(n).ok_or(Error::Truncated)?;
        if end > self.data.len() {
            return Err(Error::Truncated);
        }
        let s = &self.data[self.pos..end];
        self.pos = end;
        Ok(s)
    }
    // TRLC-LINKS: REQ-SND-301
    pub fn array<const N: usize>(&mut self) -> Result<[u8; N]> {
        let mut a = [0u8; N];
        a.copy_from_slice(self.bytes(N)?);
        Ok(a)
    }
    // TRLC-LINKS: REQ-SND-301
    pub fn u16(&mut self) -> Result<u16> {
        Ok(u16::from_le_bytes(self.array()?))
    }
    // TRLC-LINKS: REQ-SND-301
    pub fn u32(&mut self) -> Result<u32> {
        Ok(u32::from_le_bytes(self.array()?))
    }
    // TRLC-LINKS: REQ-SND-301
    pub fn u64(&mut self) -> Result<u64> {
        Ok(u64::from_le_bytes(self.array()?))
    }
    // TRLC-LINKS: REQ-SND-301
    pub fn i32(&mut self) -> Result<i32> {
        Ok(i32::from_le_bytes(self.array()?))
    }
    // TRLC-LINKS: REQ-SND-301
    pub fn f32(&mut self) -> Result<f32> {
        Ok(f32::from_le_bytes(self.array()?))
    }
    /// `n` consecutive `f32` values.
    // TRLC-LINKS: REQ-SND-301
    pub fn f32_vec(&mut self, n: usize) -> Result<Vec<f32>> {
        let mut v = Vec::with_capacity(n);
        for _ in 0..n {
            v.push(self.f32()?);
        }
        Ok(v)
    }
    /// A `u32` used as a count or size, checked against `max`.
    // TRLC-LINKS: REQ-SND-301
    pub fn count(&mut self, max: u32, what: &'static str) -> Result<usize> {
        let v = self.u32()?;
        if v > max {
            return Err(Error::Invalid(what));
        }
        Ok(v as usize)
    }
    // TRLC-LINKS: REQ-SND-301
    pub fn bool(&mut self) -> Result<bool> {
        match self.u32()? {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err(Error::Invalid("boolean")),
        }
    }
    /// Length-prefixed, 4-byte padded UTF-8 string.
    // TRLC-LINKS: REQ-SND-301
    pub fn string(&mut self) -> Result<String> {
        let n = self.u32()? as usize;
        let s = self.bytes(n)?;
        let pad = (4 - n % 4) % 4;
        self.bytes(pad)?;
        core::str::from_utf8(s)
            .map(String::from)
            .map_err(|_| Error::Utf8)
    }
}

/// Little-endian writer into a growing buffer.
#[derive(Debug, Default, Clone)]
pub struct Writer {
    pub buf: Vec<u8>,
}

impl Writer {
    // TRLC-LINKS: REQ-SND-300
    pub fn new() -> Self {
        Writer { buf: Vec::new() }
    }
    // TRLC-LINKS: REQ-SND-300
    pub fn len(&self) -> usize {
        self.buf.len()
    }
    // TRLC-LINKS: REQ-SND-300
    pub fn is_empty(&self) -> bool {
        self.buf.is_empty()
    }
    // TRLC-LINKS: REQ-SND-300
    pub fn bytes(&mut self, b: &[u8]) {
        self.buf.extend_from_slice(b);
    }
    // TRLC-LINKS: REQ-SND-300
    pub fn u16(&mut self, v: u16) {
        self.bytes(&v.to_le_bytes());
    }
    // TRLC-LINKS: REQ-SND-300
    pub fn u32(&mut self, v: u32) {
        self.bytes(&v.to_le_bytes());
    }
    // TRLC-LINKS: REQ-SND-300
    pub fn u64(&mut self, v: u64) {
        self.bytes(&v.to_le_bytes());
    }
    // TRLC-LINKS: REQ-SND-300
    pub fn i32(&mut self, v: i32) {
        self.bytes(&v.to_le_bytes());
    }
    // TRLC-LINKS: REQ-SND-300
    pub fn f32(&mut self, v: f32) {
        self.bytes(&v.to_le_bytes());
    }
    // TRLC-LINKS: REQ-SND-300
    pub fn bool(&mut self, v: bool) {
        self.u32(v as u32);
    }
    // TRLC-LINKS: REQ-SND-300
    pub fn string(&mut self, s: &str) {
        self.u32(s.len() as u32);
        self.bytes(s.as_bytes());
        self.align(4);
    }
    /// Zero-pad to a multiple of `a`.
    // TRLC-LINKS: REQ-SND-300
    pub fn align(&mut self, a: usize) {
        while !self.buf.len().is_multiple_of(a) {
            self.buf.push(0);
        }
    }
    // TRLC-LINKS: REQ-SND-300
    pub fn into_inner(self) -> Vec<u8> {
        self.buf
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The fields `round_trip` writes, read back in order.
    fn check_fields(r: &mut Reader<'_>) {
        assert_eq!(r.u32().unwrap(), 7);
        assert_eq!(r.string().unwrap(), "héllo");
        assert_eq!(r.f32().unwrap(), -1.5);
        assert!(r.bool().unwrap());
    }

    // TRLC-LINKS: REQ-SND-300
    #[test]
    fn round_trip() {
        let mut w = Writer::new();
        w.u32(7);
        w.string("héllo");
        w.f32(-1.5);
        w.bool(true);
        assert_eq!(w.len() % 4, 0);
        let b = w.into_inner();
        let mut r = Reader::new(&b);
        check_fields(&mut r);
        assert_eq!(r.remaining(), 0);
        assert_eq!(r.u32(), Err(Error::Truncated));
    }
    // TRLC-LINKS: REQ-SND-301, REQ-SND-315
    #[test]
    fn hostile_lengths() {
        let b = [0xFF, 0xFF, 0xFF, 0xFF];
        assert_eq!(Reader::new(&b).string(), Err(Error::Truncated));
        let b = [2, 0, 0, 0, 0xC3, 0x28, 0, 0];
        assert_eq!(Reader::new(&b).string(), Err(Error::Utf8));
    }
}

/// Kani proof of the field reader every chunk parser uses: a length-prefixed string read from
/// any short input never panics, never moves past the input and keeps the 4-byte alignment.
#[cfg(kani)]
mod verification {
    use super::Reader;

    // TRLC-LINKS: REQ-SND-030
    #[kani::proof]
    #[kani::unwind(9)]
    fn reader_string_stays_in_bounds() {
        let buf: [u8; 8] = kani::any();
        let len: usize = kani::any();
        kani::assume(len <= buf.len());
        let mut r = Reader::new(&buf[..len]);
        match r.string() {
            Ok(s) => {
                assert!(r.pos() <= len && r.pos() % 4 == 0);
                assert!(r.pos() == 4 + s.len() + (4 - s.len() % 4) % 4);
                kani::cover!(!s.is_empty());
            }
            Err(_) => assert!(r.pos() <= len),
        }
    }
}
