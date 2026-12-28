// ENGMODEL-OWNER-UNIT: FU-SND-PACK
//! Descriptive key/value metadata, chunk `META` (docs/formats.md §3.2).
//!
//! `count u32`, then `count` pairs of strings (key, value). Keys are lowercase ASCII; unknown
//! keys are kept and ignored. Defined keys: `name`, `description`, `gear_make`, `gear_model`,
//! `gear_type`, `tone_type`, `modeled_by`, `date`, `source_file`, `source_format`,
//! `source_version`, `source_hash`, `tags` (comma separated), `converter`.

use crate::bytes::{Reader, Writer};
use crate::{Error, Result};
use alloc::string::String;
use alloc::vec::Vec;

pub const TAG: [u8; 4] = *b"META";
const MAX_ENTRIES: u32 = 1024;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Meta {
    pub entries: Vec<(String, String)>,
}

impl Meta {
    // TRLC-LINKS: REQ-SND-304
    pub fn new() -> Self {
        Self::default()
    }
    // TRLC-LINKS: REQ-SND-304
    pub fn get(&self, key: &str) -> Option<&str> {
        self.entries
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }
    /// Set `key`, replacing an existing value. Empty values are not stored.
    // TRLC-LINKS: REQ-SND-304
    pub fn set(&mut self, key: &str, value: &str) {
        self.entries.retain(|(k, _)| k != key);
        if !value.is_empty() {
            self.entries.push((key.into(), value.into()));
        }
    }
    // TRLC-LINKS: REQ-SND-304
    pub fn encode(&self) -> Vec<u8> {
        let mut w = Writer::new();
        w.u32(self.entries.len() as u32);
        for (k, v) in &self.entries {
            w.string(k);
            w.string(v);
        }
        w.into_inner()
    }
    // TRLC-LINKS: REQ-SND-304
    pub fn decode(data: &[u8]) -> Result<Self> {
        let mut r = Reader::new(data);
        let n = r.count(MAX_ENTRIES, "metadata count")?;
        let mut entries = Vec::with_capacity(n);
        for _ in 0..n {
            let k = r.string()?;
            if k.is_empty()
                || !k
                    .bytes()
                    .all(|c| c.is_ascii_lowercase() || c == b'_' || c.is_ascii_digit())
            {
                return Err(Error::Invalid("metadata key"));
            }
            entries.push((k, r.string()?));
        }
        Ok(Meta { entries })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // TRLC-LINKS: REQ-SND-304
    #[test]
    fn round_trip() {
        let mut m = Meta::new();
        m.set("name", "Clean test");
        m.set("tags", "clean,test");
        m.set("name", "Clean");
        m.set("empty", "");
        assert_eq!(m.entries.len(), 2);
        let d = Meta::decode(&m.encode()).unwrap();
        assert_eq!(d.get("name"), Some("Clean"));
        assert_eq!(d, m);
    }
}
