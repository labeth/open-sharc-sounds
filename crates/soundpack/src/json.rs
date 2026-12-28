// ENGMODEL-OWNER-UNIT: FU-SND-PACK
//! A small JSON reader and writer (RFC 8259) for the UI tree of a sound module and Faust's UI
//! description. `no_std`, bounded nesting, no panic on malformed input.

use crate::{Error, Result};
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

/// Deepest nesting read.
const MAX_DEPTH: u32 = 64;

/// A JSON value; object members keep their order.
#[derive(Debug, Clone, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<Json>),
    Obj(Vec<(String, Json)>),
}

impl Json {
    // TRLC-LINKS: REQ-SND-606
    pub fn parse(text: &str) -> Result<Json> {
        let mut p = Parser {
            b: text.as_bytes(),
            i: 0,
        };
        let v = p.value(0)?;
        p.space();
        if p.i != p.b.len() {
            return Err(Error::Invalid("JSON: text after the value"));
        }
        Ok(v)
    }
    /// The member `key` of an object.
    // TRLC-LINKS: REQ-SND-606
    pub fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Json::Obj(m) => m.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }
    // TRLC-LINKS: REQ-SND-606
    pub fn str(&self) -> Option<&str> {
        match self {
            Json::Str(s) => Some(s),
            _ => None,
        }
    }
    // TRLC-LINKS: REQ-SND-606
    pub fn num(&self) -> Option<f64> {
        match self {
            Json::Num(n) => Some(*n),
            _ => None,
        }
    }
    /// The items of an array; none for any other value.
    // TRLC-LINKS: REQ-SND-606
    pub fn items(&self) -> &[Json] {
        match self {
            Json::Arr(a) => a,
            _ => &[],
        }
    }
    /// The members of an object; none for any other value.
    // TRLC-LINKS: REQ-SND-606
    pub fn members(&self) -> &[(String, Json)] {
        match self {
            Json::Obj(m) => m,
            _ => &[],
        }
    }
    // TRLC-LINKS: REQ-SND-606
    fn write(&self, out: &mut String) {
        match self {
            Json::Null => out.push_str("null"),
            Json::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
            Json::Num(n) => write_num(*n, out),
            Json::Str(s) => write_str(s, out),
            Json::Arr(a) => {
                out.push('[');
                list(out, a, |v, out| v.write(out));
                out.push(']');
            }
            Json::Obj(m) => {
                out.push('{');
                list(out, m, |(n, v), out| {
                    write_str(n, out);
                    out.push(':');
                    v.write(out);
                });
                out.push('}');
            }
        }
    }
}

/// Writes `items` with commas between them.
// TRLC-LINKS: REQ-SND-606
fn list<T>(out: &mut String, items: &[T], item: impl Fn(&T, &mut String)) {
    for (k, x) in items.iter().enumerate() {
        out.push_str(if k > 0 { "," } else { "" });
        item(x, out);
    }
}

impl core::fmt::Display for Json {
    // TRLC-LINKS: REQ-SND-606
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        let mut s = String::new();
        self.write(&mut s);
        f.write_str(&s)
    }
}

impl From<&str> for Json {
    // TRLC-LINKS: REQ-SND-606
    fn from(s: &str) -> Json {
        Json::Str(s.into())
    }
}

/// An `f32` as the shortest decimal that names it (0.1, not 0.10000000149).
// TRLC-LINKS: REQ-SND-606
pub fn num32(x: f32) -> Json {
    Json::Num(x.to_string().parse().unwrap_or(0.0))
}

/// JSON has no infinities and no NaN: they become null.
// TRLC-LINKS: REQ-SND-606
fn write_num(n: f64, out: &mut String) {
    if n.is_finite() {
        out.push_str(&n.to_string());
    } else {
        out.push_str("null");
    }
}

// TRLC-LINKS: REQ-SND-606
fn write_str(s: &str, out: &mut String) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}

struct Parser<'a> {
    b: &'a [u8],
    i: usize,
}

const BAD: Error = Error::Invalid("JSON syntax");

impl Parser<'_> {
    // TRLC-LINKS: REQ-SND-606
    fn space(&mut self) {
        while matches!(self.b.get(self.i), Some(b' ' | b'\t' | b'\n' | b'\r')) {
            self.i += 1;
        }
    }
    // TRLC-LINKS: REQ-SND-606
    fn eat(&mut self, c: u8) -> bool {
        self.space();
        let hit = self.b.get(self.i) == Some(&c);
        self.i += hit as usize;
        hit
    }
    // TRLC-LINKS: REQ-SND-606
    fn word(&mut self) -> Result<Json> {
        let words = [
            ("true", Json::Bool(true)),
            ("false", Json::Bool(false)),
            ("null", Json::Null),
        ];
        let rest = &self.b[self.i..];
        let hit = words
            .into_iter()
            .find(|(w, _)| rest.starts_with(w.as_bytes()));
        let (w, v) = hit.ok_or(BAD)?;
        self.i += w.len();
        Ok(v)
    }
    // TRLC-LINKS: REQ-SND-606
    fn value(&mut self, depth: u32) -> Result<Json> {
        if depth > MAX_DEPTH {
            return Err(Error::Invalid("JSON nesting"));
        }
        self.space();
        match self.b.get(self.i).ok_or(Error::Truncated)? {
            b'{' => Ok(Json::Obj(self.items(b'}', |p| p.member(depth))?)),
            b'[' => Ok(Json::Arr(self.items(b']', |p| p.value(depth + 1))?)),
            b'"' => Ok(Json::Str(self.string()?)),
            b't' | b'f' | b'n' => self.word(),
            _ => self.number(),
        }
    }
    /// Items separated by commas, from the opening bracket at the cursor to `close`.
    // TRLC-LINKS: REQ-SND-606
    fn items<T>(&mut self, close: u8, item: impl Fn(&mut Self) -> Result<T>) -> Result<Vec<T>> {
        self.i += 1;
        let mut v = Vec::new();
        if self.eat(close) {
            return Ok(v);
        }
        loop {
            v.push(item(self)?);
            if self.eat(close) {
                return Ok(v);
            }
            self.need(b',')?;
        }
    }
    // TRLC-LINKS: REQ-SND-606
    fn need(&mut self, c: u8) -> Result<()> {
        if self.eat(c) {
            Ok(())
        } else {
            Err(BAD)
        }
    }
    /// `"name": value`
    // TRLC-LINKS: REQ-SND-606
    fn member(&mut self, depth: u32) -> Result<(String, Json)> {
        self.space();
        let k = self.string()?;
        self.need(b':')?;
        Ok((k, self.value(depth + 1)?))
    }
    // TRLC-LINKS: REQ-SND-606
    fn number(&mut self) -> Result<Json> {
        let a = self.i;
        while matches!(
            self.b.get(self.i),
            Some(b'0'..=b'9' | b'-' | b'+' | b'.' | b'e' | b'E')
        ) {
            self.i += 1;
        }
        core::str::from_utf8(&self.b[a..self.i])
            .ok()
            .and_then(|s| s.parse::<f64>().ok())
            .filter(|n| n.is_finite())
            .map(Json::Num)
            .ok_or(BAD)
    }
    // TRLC-LINKS: REQ-SND-606
    fn hex4(&mut self) -> Result<u32> {
        let s = self.b.get(self.i..self.i + 4).ok_or(Error::Truncated)?;
        self.i += 4;
        s.iter().try_fold(0u32, |v, &c| {
            Ok(v << 4 | (c as char).to_digit(16).ok_or(BAD)?)
        })
    }
    // TRLC-LINKS: REQ-SND-606
    fn escape(&mut self) -> Result<char> {
        let c = *self.b.get(self.i).ok_or(Error::Truncated)?;
        self.i += 1;
        if c == b'u' {
            return self.unicode();
        }
        const ESCAPES: [(u8, char); 8] = [
            (b'"', '"'),
            (b'\\', '\\'),
            (b'/', '/'),
            (b'b', '\u{8}'),
            (b'f', '\u{c}'),
            (b'n', '\n'),
            (b'r', '\r'),
            (b't', '\t'),
        ];
        let e = ESCAPES.iter().find(|(k, _)| *k == c);
        e.map(|(_, x)| *x).ok_or(BAD)
    }
    /// The character of `\uXXXX`, or of a surrogate pair of them.
    // TRLC-LINKS: REQ-SND-606
    fn unicode(&mut self) -> Result<char> {
        let mut u = self.hex4()?;
        if (0xD800..0xDC00).contains(&u) {
            if self.b.get(self.i..self.i + 2) != Some(b"\\u") {
                return Err(BAD);
            }
            self.i += 2;
            let lo = self.hex4()?;
            if !(0xDC00..0xE000).contains(&lo) {
                return Err(BAD);
            }
            u = 0x10000 + ((u - 0xD800) << 10) + (lo - 0xDC00);
        }
        char::from_u32(u).ok_or(BAD)
    }
    // TRLC-LINKS: REQ-SND-606
    fn string(&mut self) -> Result<String> {
        if self.b.get(self.i) != Some(&b'"') {
            return Err(BAD);
        }
        self.i += 1;
        let mut s = String::new();
        loop {
            let a = self.i;
            while !matches!(self.b.get(self.i), Some(b'"' | b'\\') | None) {
                self.i += 1;
            }
            s.push_str(core::str::from_utf8(&self.b[a..self.i]).map_err(|_| Error::Utf8)?);
            match self.b.get(self.i).ok_or(Error::Truncated)? {
                b'"' => {
                    self.i += 1;
                    return Ok(s);
                }
                _ => {
                    self.i += 1;
                    s.push(self.escape()?);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    // TRLC-LINKS: REQ-SND-606
    fn round_trip() {
        let t = r#"{"a":[1,-2.5,true,null,"x\"\\\u00e5\ud83d\ude00\n"],"b":{},"c":[]}"#;
        let v = Json::parse(t).unwrap();
        assert_eq!(Json::parse(&v.to_string()).unwrap(), v);
        assert_eq!(v.get("a").unwrap().items()[1].num(), Some(-2.5));
        assert_eq!(num32(0.1).to_string(), "0.1");
    }

    #[test]
    // TRLC-LINKS: REQ-SND-606
    fn malformed_is_an_error() {
        for t in [
            "",
            "{",
            "[1,",
            "\"\\u12",
            "{\"a\"1}",
            "1 2",
            "nul",
            "\"\\ud800x\"",
            "--",
        ] {
            assert!(Json::parse(t).is_err(), "{t}");
        }
        assert!(Json::parse(&"[".repeat(100_000)).is_err());
    }
}
