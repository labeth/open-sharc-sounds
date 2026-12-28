// ENGMODEL-OWNER-UNIT: FU-SND-PACK
//! Licence and provenance metadata, chunk `LICN` (docs/formats.md §3).
//!
//! ```text
//! flags u32       bit 0 redistributable, bit 1 personal use only
//! spdx            string: SPDX licence expression, or ""
//! licence_text    string: free-text licence or terms, or ""
//! author          string
//! source_url      string
//! title           string: the work's title as its author names it
//! copyright       string: copyright notice to keep with the content
//! notes           string
//! ```
//!
//! An item is *licensed* when `spdx` or `licence_text` is non-empty. An unlicensed item is only
//! accepted with the personal-use flag, which also clears the redistributable flag.

use crate::bytes::{Reader, Writer};
use crate::container::FLAG_NOT_FOR_REDISTRIBUTION;
use crate::{Error, Result};
use alloc::string::String;
use alloc::vec::Vec;

pub const TAG: [u8; 4] = *b"LICN";
pub const FLAG_REDISTRIBUTABLE: u32 = 1;
pub const FLAG_PERSONAL_USE: u32 = 2;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Provenance {
    pub spdx: String,
    pub licence_text: String,
    pub author: String,
    pub source_url: String,
    pub title: String,
    pub copyright: String,
    pub notes: String,
    pub redistributable: bool,
    pub personal_use: bool,
}

/// Why a provenance record is not acceptable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LicenceProblem {
    /// Neither an SPDX expression nor licence text, and not marked personal use.
    NoLicence,
    /// The SPDX expression is not syntactically valid.
    BadSpdx(String),
    /// Personal-use content claims to be redistributable.
    PersonalButRedistributable,
}

impl Provenance {
    // TRLC-LINKS: REQ-SND-303
    pub fn is_licensed(&self) -> bool {
        !self.spdx.trim().is_empty() || !self.licence_text.trim().is_empty()
    }

    /// The acceptance rule every writer and the unit apply.
    // TRLC-LINKS: REQ-SND-303
    // ENGMODEL-LINKS: DO-SND-LICENCE
    pub fn check(&self) -> core::result::Result<(), LicenceProblem> {
        if self.personal_use && self.redistributable {
            return Err(LicenceProblem::PersonalButRedistributable);
        }
        if !self.spdx.trim().is_empty() {
            validate_spdx(&self.spdx).map_err(LicenceProblem::BadSpdx)?;
        }
        if !self.is_licensed() && !self.personal_use {
            return Err(LicenceProblem::NoLicence);
        }
        Ok(())
    }

    /// The container flags of an item with this provenance.
    // TRLC-LINKS: REQ-SND-303
    pub(crate) fn container_flags(&self) -> u32 {
        if self.redistributable {
            0
        } else {
            FLAG_NOT_FOR_REDISTRIBUTION
        }
    }

    /// A read item: the licence is acceptable and the container's not-for-redistribution flag
    /// agrees with it.
    // TRLC-LINKS: REQ-SND-303
    pub(crate) fn check_container_flags(&self, container_flags: u32) -> Result<()> {
        self.check().map_err(|_| Error::Invalid("licence"))?;
        let nfr = container_flags & FLAG_NOT_FOR_REDISTRIBUTION != 0;
        if nfr == self.redistributable {
            return Err(Error::Invalid("redistribution flag disagrees with licence"));
        }
        Ok(())
    }

    // TRLC-LINKS: REQ-SND-303
    pub fn flags(&self) -> u32 {
        ((self.redistributable as u32) * FLAG_REDISTRIBUTABLE)
            | ((self.personal_use as u32) * FLAG_PERSONAL_USE)
    }

    // TRLC-LINKS: REQ-SND-303
    pub fn encode(&self) -> Vec<u8> {
        let mut w = Writer::new();
        w.u32(self.flags());
        for s in [
            &self.spdx,
            &self.licence_text,
            &self.author,
            &self.source_url,
            &self.title,
            &self.copyright,
            &self.notes,
        ] {
            w.string(s);
        }
        w.into_inner()
    }

    // TRLC-LINKS: REQ-SND-303
    pub fn decode(data: &[u8]) -> Result<Self> {
        let mut r = Reader::new(data);
        let flags = r.u32()?;
        if flags & !(FLAG_REDISTRIBUTABLE | FLAG_PERSONAL_USE) != 0 {
            return Err(Error::Invalid("licence flags"));
        }
        let p = Provenance {
            redistributable: flags & FLAG_REDISTRIBUTABLE != 0,
            personal_use: flags & FLAG_PERSONAL_USE != 0,
            spdx: r.string()?,
            licence_text: r.string()?,
            author: r.string()?,
            source_url: r.string()?,
            title: r.string()?,
            copyright: r.string()?,
            notes: r.string()?,
        };
        Ok(p)
    }
}

/// Syntax check of an SPDX licence expression (SPDX spec v2.3 annex D): license ids and
/// `LicenseRef-` / `DocumentRef-` references, `+`, `AND`, `OR`, `WITH`, parentheses.
/// It does not check the ids against the SPDX list (the list changes; see [`known_spdx`]).
// TRLC-LINKS: REQ-SND-303
pub fn validate_spdx(text: &str) -> core::result::Result<(), String> {
    let toks = tokenize(text)?;
    if toks.is_empty() {
        return Err("empty expression".into());
    }
    let mut p = 0;
    expr(&toks, &mut p, 0)?;
    if p != toks.len() {
        return Err("trailing tokens".into());
    }
    Ok(())
}

/// Tokens of an SPDX expression.
#[derive(PartialEq, Clone, Copy)]
enum Tok<'a> {
    Id(&'a str),
    And,
    Or,
    With,
    L,
    R,
}

/// Characters of a licence id or an operator word.
// TRLC-LINKS: REQ-SND-303
fn is_id_byte(c: u8) -> bool {
    c.is_ascii_alphanumeric() || b"-.:+".contains(&c)
}

// TRLC-LINKS: REQ-SND-303
fn word_token(w: &str) -> Tok<'_> {
    match w {
        "AND" | "and" => Tok::And,
        "OR" | "or" => Tok::Or,
        "WITH" | "with" => Tok::With,
        _ => Tok::Id(w),
    }
}

/// A one-character token: whitespace (none), or a parenthesis.
// TRLC-LINKS: REQ-SND-303
fn punct_token(c: u8) -> core::result::Result<Option<Tok<'static>>, String> {
    match c {
        b' ' | b'\t' => Ok(None),
        b'(' => Ok(Some(Tok::L)),
        b')' => Ok(Some(Tok::R)),
        _ => Err(alloc::format!("unexpected character {:?}", c as char)),
    }
}

// TRLC-LINKS: REQ-SND-303
fn tokenize(text: &str) -> core::result::Result<Vec<Tok<'_>>, String> {
    let b = text.as_bytes();
    let mut toks = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if is_id_byte(b[i]) {
            let len = b[i..].iter().take_while(|&&x| is_id_byte(x)).count();
            toks.push(word_token(&text[i..i + len]));
            i += len;
        } else {
            toks.extend(punct_token(b[i])?);
            i += 1;
        }
    }
    Ok(toks)
}

// Recursive descent: expr := term (("AND"|"OR") term)*; term := id ["WITH" id] | "(" expr ")"

// TRLC-LINKS: REQ-SND-303
fn id_ok(s: &str) -> bool {
    let core = s.strip_suffix('+').unwrap_or(s);
    let plain = !core.is_empty() && !core.contains('+');
    plain && colons_ok(core)
}

/// Only a `DocumentRef-` reference has a colon, exactly one.
// TRLC-LINKS: REQ-SND-303
fn colons_ok(core: &str) -> bool {
    let colons = core.matches(':').count();
    colons == 0 || (core.starts_with("DocumentRef-") && colons == 1)
}

// TRLC-LINKS: REQ-SND-303
fn expr(t: &[Tok<'_>], p: &mut usize, depth: u32) -> core::result::Result<(), String> {
    if depth > 32 {
        return Err("nesting too deep".into());
    }
    term(t, p, depth)?;
    while *p < t.len() && (t[*p] == Tok::And || t[*p] == Tok::Or) {
        *p += 1;
        term(t, p, depth)?;
    }
    Ok(())
}

// TRLC-LINKS: REQ-SND-303
fn term(t: &[Tok<'_>], p: &mut usize, depth: u32) -> core::result::Result<(), String> {
    match t.get(*p) {
        Some(Tok::L) => paren_term(t, p, depth),
        Some(Tok::Id(s)) => id_term(t, p, s),
        _ => Err("expected a licence id or '('".into()),
    }
}

// TRLC-LINKS: REQ-SND-303
fn paren_term(t: &[Tok<'_>], p: &mut usize, depth: u32) -> core::result::Result<(), String> {
    *p += 1;
    expr(t, p, depth + 1)?;
    if t.get(*p) != Some(&Tok::R) {
        return Err("missing ')'".into());
    }
    *p += 1;
    Ok(())
}

/// A licence id `s` at `t[*p]`, with an optional `WITH exception-id`.
// TRLC-LINKS: REQ-SND-303
fn id_term(t: &[Tok<'_>], p: &mut usize, s: &str) -> core::result::Result<(), String> {
    if !id_ok(s) {
        return Err(alloc::format!("bad licence id {s:?}"));
    }
    *p += 1;
    if t.get(*p) == Some(&Tok::With) {
        *p += 1;
        exception_id(t, p)?;
    }
    Ok(())
}

// TRLC-LINKS: REQ-SND-303
fn exception_id(t: &[Tok<'_>], p: &mut usize) -> core::result::Result<(), String> {
    match t.get(*p) {
        Some(Tok::Id(e)) if !e.ends_with('+') => {
            *p += 1;
            Ok(())
        }
        _ => Err("WITH needs an exception id".into()),
    }
}

/// What the converter knows about a licence id, for warnings only (the user's statement is
/// recorded as given).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LicenceClass {
    /// Permits redistribution and modification.
    Free,
    /// Permits redistribution with a non-commercial or no-derivatives restriction.
    Restricted,
    /// Not in our short list (may still be a valid SPDX id).
    Unknown,
}

/// Classify one SPDX id from a short list of licences used for audio content.
// TRLC-LINKS: REQ-SND-303
pub fn known_spdx(id: &str) -> LicenceClass {
    let id = id.strip_suffix('+').unwrap_or(id);
    const FREE: &[&str] = &[
        "CC0-1.0",
        "CC-BY-3.0",
        "CC-BY-4.0",
        "CC-BY-SA-3.0",
        "CC-BY-SA-4.0",
        "MIT",
        "BSD-2-Clause",
        "BSD-3-Clause",
        "Apache-2.0",
        "GPL-2.0-or-later",
        "GPL-3.0-only",
        "GPL-3.0-or-later",
        "LGPL-3.0-or-later",
        "MPL-2.0",
        "Unlicense",
        "0BSD",
        "ISC",
        "Zlib",
    ];
    if FREE.contains(&id) {
        LicenceClass::Free
    } else if id.starts_with("CC-BY-NC") || id.starts_with("CC-BY-ND") {
        LicenceClass::Restricted
    } else {
        LicenceClass::Unknown
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // TRLC-LINKS: REQ-SND-303
    #[test]
    fn spdx_syntax() {
        for ok in [
            "MIT",
            "CC-BY-4.0",
            "GPL-2.0-or-later WITH Classpath-exception-2.0",
            "(MIT OR Apache-2.0) AND CC0-1.0",
            "LicenseRef-my-terms",
            "DocumentRef-x:LicenseRef-y",
            "GPL-2.0+",
        ] {
            assert_eq!(validate_spdx(ok), Ok(()), "{ok}");
        }
        for bad in [
            "", "MIT OR", "(MIT", "MIT)", "AND MIT", "MIT WITH", "a+b", "MIT; rm", "MIT MIT",
        ] {
            assert!(validate_spdx(bad).is_err(), "{bad}");
        }
    }

    // TRLC-LINKS: REQ-SND-303
    #[test]
    fn acceptance_rule() {
        let mut p = Provenance::default();
        assert_eq!(p.check(), Err(LicenceProblem::NoLicence));
        p.personal_use = true;
        assert_eq!(p.check(), Ok(()));
        p.redistributable = true;
        assert_eq!(p.check(), Err(LicenceProblem::PersonalButRedistributable));
        let p = Provenance {
            licence_text: "Free to use and share, credit the author.".into(),
            redistributable: true,
            ..Default::default()
        };
        assert_eq!(p.check(), Ok(()));
        let p = Provenance {
            spdx: "MIT OR".into(),
            ..Default::default()
        };
        assert!(matches!(p.check(), Err(LicenceProblem::BadSpdx(_))));
    }

    // TRLC-LINKS: REQ-SND-303
    #[test]
    fn round_trip() {
        let p = Provenance {
            spdx: "CC-BY-4.0".into(),
            author: "Test Author".into(),
            source_url: "https://example.org/x".into(),
            title: "Test".into(),
            copyright: "(c) 2026 Test Author".into(),
            redistributable: true,
            ..Default::default()
        };
        let b = p.encode();
        assert_eq!(b.len() % 4, 0);
        assert_eq!(Provenance::decode(&b).unwrap(), p);
        let mut bad = b.clone();
        bad[0] = 0x80;
        assert!(Provenance::decode(&bad).is_err());
        assert_eq!(known_spdx("CC-BY-NC-4.0"), LicenceClass::Restricted);
        assert_eq!(known_spdx("CC0-1.0"), LicenceClass::Free);
    }
}
