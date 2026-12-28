// ENGMODEL-OWNER-UNIT: FU-SND-PACK
//! CRC-32 (IEEE 802.3 / zlib: reflected polynomial `0xEDB88320`, init and final XOR `0xFFFFFFFF`).
//!
//! Chosen because the host firmware already uses the zlib CRC for the slot file system
//! (spec 09 §3), so one routine serves both.

/// The table entry of byte value `i`: eight reflected shift-and-XOR steps.
// TRLC-LINKS: REQ-SND-300, REQ-SND-301
const fn table_entry(i: u32) -> u32 {
    let mut c = i;
    let mut k = 0;
    while k < 8 {
        c = if c & 1 != 0 {
            0xEDB8_8320 ^ (c >> 1)
        } else {
            c >> 1
        };
        k += 1;
    }
    c
}

// TRLC-LINKS: REQ-SND-300, REQ-SND-301
const fn make_table() -> [u32; 256] {
    let mut t = [0u32; 256];
    let mut i = 0;
    while i < 256 {
        t[i] = table_entry(i as u32);
        i += 1;
    }
    t
}

static TABLE: [u32; 256] = make_table();

/// Incremental CRC-32.
#[derive(Clone, Copy, Debug)]
pub struct Crc32(u32);

impl Default for Crc32 {
    // TRLC-LINKS: REQ-SND-300, REQ-SND-301
    fn default() -> Self {
        Self::new()
    }
}

impl Crc32 {
    // TRLC-LINKS: REQ-SND-300, REQ-SND-301
    pub const fn new() -> Self {
        Crc32(0xFFFF_FFFF)
    }
    // TRLC-LINKS: REQ-SND-300, REQ-SND-301
    pub fn update(&mut self, data: &[u8]) {
        let mut c = self.0;
        for &b in data {
            c = TABLE[((c ^ b as u32) & 0xFF) as usize] ^ (c >> 8);
        }
        self.0 = c;
    }
    // TRLC-LINKS: REQ-SND-300, REQ-SND-301
    pub fn finish(self) -> u32 {
        self.0 ^ 0xFFFF_FFFF
    }
}

/// CRC-32 of `data` in one call.
// TRLC-LINKS: REQ-SND-300, REQ-SND-301
pub fn crc32(data: &[u8]) -> u32 {
    let mut c = Crc32::new();
    c.update(data);
    c.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    // TRLC-LINKS: REQ-SND-300, REQ-SND-301
    #[test]
    fn check_value() {
        // The standard check value of CRC-32/ISO-HDLC.
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        assert_eq!(crc32(b""), 0);
        let mut c = Crc32::new();
        c.update(b"1234");
        c.update(b"56789");
        assert_eq!(c.finish(), 0xCBF4_3926);
    }
}

/// Kani proof that the incremental CRC equals the one-shot CRC for any split of the input
/// (the container parser feeds the header and the directory in two parts).
#[cfg(kani)]
mod verification {
    use super::{crc32, Crc32};

    // TRLC-LINKS: REQ-SND-030
    #[kani::proof]
    #[kani::unwind(10)]
    fn crc_any_split_matches_one_shot() {
        let data: [u8; 8] = kani::any();
        let whole = crc32(&data);
        for cut in 0..=data.len() {
            let mut c = Crc32::new();
            c.update(&data[..cut]);
            c.update(&data[cut..]);
            assert_eq!(c.finish(), whole);
        }
        kani::cover!(data[0] != data[7]);
    }
}
