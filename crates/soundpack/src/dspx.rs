// ENGMODEL-OWNER-UNIT: FU-SND-PACK
//! The DSP image of a sound module, chunk `DSPX` (docs/sound-modules.md §5): relocatable
//! ADSP-21469 code and data with the engine's `blk_class` structure in it.
//!
//! [`Image::parse`] applies the same rules as the loader on the DSP (open-helixlt-firmware
//! dsp/engine/module.c); [`Image::relocate`] is its reference implementation.

use crate::bytes::Reader;
use crate::crc32::crc32;
use crate::{Error, Result};
use alloc::vec::Vec;

/// "OHX1".
pub const MAGIC: u32 = 0x4F48_5831;
pub const ABI: u32 = 1;
pub const HEADER_WORDS: usize = 16;
/// Words of `blk_class` (block.h).
pub const CLASS_WORDS: u32 = 12;
/// The largest value of a parameter, with either sign: no control needs more, and the span of two is still a number.
const LARGEST: f32 = 1.0e30;
/// The one with the table of parameters.
const TABLE_WORD: usize = 4;
/// The one with the function for events.
const EVENT_WORD: usize = 9;

/// Most words of an image: one bank of the engine's resource store.
pub const MAX_WORDS: usize = 0x1_0000;
/// Most 48-bit instructions of a module.
pub const MAX_CODE: u32 = 16384;
/// Most words of initialised and zeroed data together.
pub const MAX_DATA: u32 = 16384;
pub const MAX_IMPORTS: u32 = 256;
pub const MAX_STATE_INT: u32 = 28672;
pub const MAX_STATE_EXT: u32 = 0x10_0000;
pub const MAX_IO: u32 = 4;
pub const MAX_PARAMS: u32 = 40;

/// The import table: symbol of id k (the C name). Append only: ids are part of the ABI. The
/// firmware's table (dsp/tools/gen_imports.py) is generated from it.
pub const IMPORTS: &str = include_str!("../abi/imports.txt");

/// The C names of the import table, in id order.
// TRLC-LINKS: REQ-SND-605
pub fn import_names() -> impl Iterator<Item = &'static str> {
    IMPORTS
        .lines()
        .map(|l| l.split('#').next().unwrap_or("").trim())
        .filter(|l| !l.is_empty())
}

/// What a relocation adds to its field, and where the field is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Base {
    Code,
    Data,
    /// The address of the k-th entry of the image's import list.
    Import(u16),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Reloc {
    /// Relocation type code of open-sharc-toolchain's object format.
    pub ty: u8,
    pub base: Base,
    /// The field is in the code (offset in instructions) or in the data (in words).
    pub in_code: bool,
    pub offset: u32,
}

impl Reloc {
    /// Adds an address to the field.
    // TRLC-LINKS: REQ-SND-604
    fn apply(&self, code: &mut [u64], data: &mut [u32], add: u32) -> Result<()> {
        let mask = field_mask(self.ty, self.in_code).ok_or(Error::Invalid("relocation type"))?;
        let at = self.offset as usize;
        if let Some(w) = code.get_mut(at).filter(|_| self.in_code) {
            *w = *w & !mask | w.wrapping_add(add as u64) & mask;
        } else if let Some(w) = data.get_mut(at).filter(|_| !self.in_code) {
            *w = w.wrapping_add(add);
        } else {
            return Err(Error::Invalid("relocation offset"));
        }
        Ok(())
    }
}

/// The bits of a relocation type's field, from bit 0. Only absolute fields occur: branches
/// inside a module are relative or relocated against its code.
// TRLC-LINKS: REQ-SND-604
pub const fn field_mask(ty: u8, in_code: bool) -> Option<u64> {
    match (ty, in_code) {
        (1, false) | (6, true) => Some(0xFFFF_FFFF),
        (4, true) => Some(0xFF_FFFF),
        _ => None,
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Image {
    /// 48-bit instructions.
    pub code: Vec<u64>,
    pub data: Vec<u32>,
    pub bss: u32,
    pub relocs: Vec<Reloc>,
    pub imports: Vec<u32>,
    /// Offset of the `blk_class` in the data.
    pub class_off: u32,
    pub state_int: u32,
    pub state_ext: u32,
    pub n_in: u32,
    pub n_out: u32,
    pub n_params: u32,
    pub events: u32,
}

/// Whether minimum, maximum and default of a parameter are numbers of a sensible size in their order. The engine
/// goes by them without another check, and refuses an image with others.
// TRLC-LINKS: REQ-SND-601
fn values_ok(row: &[u32; 4]) -> bool {
    let [min, max, default, _] = row.map(f32::from_bits);
    [-LARGEST, min, default, max, LARGEST].is_sorted() // not for what is no number either
}

// TRLC-LINKS: REQ-SND-601
fn check(ok: bool, what: &'static str) -> Result<()> {
    if ok {
        Ok(())
    } else {
        Err(Error::Invalid(what))
    }
}

/// Words of `n` packed instructions.
// TRLC-LINKS: REQ-SND-604
fn code_words(n: u32) -> usize {
    (n as usize).saturating_mul(3).div_ceil(2)
}

impl Image {
    /// The image as bytes (little-endian words).
    // TRLC-LINKS: REQ-SND-604
    pub fn encode(&self) -> Result<Vec<u8>> {
        self.validate()?;
        let mut w: Vec<u32> = Vec::new();
        let shorts: Vec<u32> = self
            .code
            .iter()
            .flat_map(|i| [*i as u16, (*i >> 16) as u16, (*i >> 32) as u16])
            .map(u32::from)
            .collect();
        let pair = |c: &[u32]| c.iter().rev().fold(0, |w, s| w << 16 | s);
        w.extend(shorts.chunks(2).map(pair));
        w.extend(&self.data);
        for r in &self.relocs {
            let (t, k) = match r.base {
                Base::Code => (0, 0),
                Base::Data => (1, 0),
                Base::Import(k) => (2, k as u32),
            };
            w.push((r.ty as u32) << 24 | t << 20 | (!r.in_code as u32) << 16 | k);
            w.push(r.offset);
        }
        w.extend(&self.imports);
        let body: Vec<u8> = w.iter().flat_map(|x| x.to_le_bytes()).collect();
        let words = w.len().saturating_add(HEADER_WORDS);
        check(words <= MAX_WORDS, "DSPX size")?;
        let head = [
            MAGIC,
            ABI,
            words as u32,
            crc32(&body),
            self.code.len() as u32,
            self.data.len() as u32,
            self.bss,
            self.relocs.len() as u32,
            self.imports.len() as u32,
            self.class_off,
            self.state_int,
            self.state_ext,
            self.n_in,
            self.n_out,
            self.n_params,
            self.events,
        ];
        let mut out: Vec<u8> = head.iter().flat_map(|x| x.to_le_bytes()).collect();
        out.extend(body);
        Ok(out)
    }

    /// Reads and checks an image (all of `bytes`).
    // ENGMODEL-LINKS: IF-SND-MODULE-ABI, DO-SND-MODULE-IMAGE
    // TRLC-LINKS: REQ-SND-601
    pub fn parse(bytes: &[u8]) -> Result<Image> {
        let (head, words) = read_parts(bytes)?;
        let mut body = Words(&words);
        let [_, _, _, _, code, data, bss, relocs, imports, class_off, state_int, state_ext, n_in, n_out, n_params, events] =
            head;
        check(code <= MAX_CODE, "DSPX code size")?;
        let i = Image {
            code: read_code(body.take(code_words(code))?, code as usize),
            data: body.take(data as usize)?.to_vec(),
            bss,
            relocs: body
                .take((relocs as usize).saturating_mul(2))?
                .chunks_exact(2)
                .map(read_reloc)
                .collect::<Result<_>>()?,
            imports: body.take(imports as usize)?.to_vec(),
            class_off,
            state_int,
            state_ext,
            n_in,
            n_out,
            n_params,
            events,
        };
        check(body.0.is_empty(), "DSPX size")?;
        i.validate()?;
        Ok(i)
    }

    /// Every rule of the loader.
    // TRLC-LINKS: REQ-SND-601
    pub fn validate(&self) -> Result<()> {
        let (n, d) = (self.code.len() as u32, self.data.len() as u32);
        check(
            n > 0 && self.code.len() <= MAX_CODE as usize,
            "DSPX code size",
        )?;
        check(
            self.data.len() <= MAX_DATA as usize && self.bss <= MAX_DATA.saturating_sub(d),
            "DSPX data size",
        )?;
        check(self.imports.len() <= MAX_IMPORTS as usize, "DSPX imports")?;
        check(self.state_int <= MAX_STATE_INT, "DSPX internal state")?;
        check(self.state_ext <= MAX_STATE_EXT, "DSPX external state")?;
        check(self.n_in <= MAX_IO && self.n_out <= MAX_IO, "DSPX channels")?;
        check(self.n_params <= MAX_PARAMS, "DSPX parameters")?;
        let known = import_names().count() as u32;
        check(self.imports.iter().all(|&k| k < known), "import id")?;
        // each field once: the code's in ascending order, then the data's
        let place = |r: &Reloc| (!r.in_code, r.offset);
        let ascending = self.relocs.is_sorted_by(|a, b| place(a) < place(b));
        check(ascending, "relocation order")?;
        for r in &self.relocs {
            check(field_mask(r.ty, r.in_code).is_some(), "relocation type")?;
            check(
                r.offset < if r.in_code { n } else { d },
                "relocation offset",
            )?;
            if let Base::Import(k) = r.base {
                check((k as usize) < self.imports.len(), "relocation import")?;
            }
        }
        self.validate_class()
    }

    /// The base a data word is relocated against (none: a plain number).
    // TRLC-LINKS: REQ-SND-601
    fn word_base(&self, off: u32) -> Option<Base> {
        self.relocs
            .iter()
            .find(|r| !r.in_code && r.offset == off)
            .map(|r| r.base)
    }

    /// The words of the class with what each is relocated against.
    // TRLC-LINKS: REQ-SND-601
    fn class(&self) -> Option<[(u32, Option<Base>); CLASS_WORDS as usize]> {
        let words = self.data.get(self.class_off as usize..)?.first_chunk()?;
        let mut offsets = self.class_off..;
        Some(words.map(|w| (w, offsets.next().and_then(|o| self.word_base(o)))))
    }

    /// The table of parameters: min, max and default (the bits of floats) and flags of each.
    // TRLC-LINKS: REQ-SND-087
    pub fn params(&self) -> Vec<[u32; 4]> {
        let table = self.class().map_or(0, |c| c[TABLE_WORD].0 as usize);
        let words = self.data.get(table..).unwrap_or_default();
        let rows = words.chunks_exact(4).take(self.n_params as usize);
        rows.filter_map(|r| r.first_chunk().copied()).collect()
    }

    /// Whether the class has a function for events.
    // TRLC-LINKS: REQ-SND-078
    pub fn has_event_function(&self) -> bool {
        self.class().is_some_and(|c| c[EVENT_WORD].1.is_some())
    }

    /// The class lies in the data, agrees with the header and points into the module.
    // TRLC-LINKS: REQ-SND-601
    fn validate_class(&self) -> Result<()> {
        let class = self.class().ok_or(Error::Invalid("class offset"))?;
        let [ty, n_in, n_out, n_params, table, state, need @ .., event, reset, idle] = class;
        let numbers = [n_in, n_out, n_params, state].map(|w| w.0);
        check(
            numbers == [self.n_in, self.n_out, self.n_params, self.state_int],
            "class fields",
        )?;
        // a relocation would add an address to these numbers
        let plain = [ty, n_in, n_out, n_params, state].map(|w| w.1);
        check(plain == [None; 5], "class numbers")?;
        let table_end = self.n_params.saturating_mul(4).saturating_add(table.0);
        let inside = table.1 == Some(Base::Data) && table_end as usize <= self.data.len();
        check(self.n_params == 0 || inside, "class parameters")?;
        check(self.params().iter().all(values_ok), "parameter values")?;
        let func =
            |w: &(u32, Option<Base>)| w.1 == Some(Base::Code) && (w.0 as usize) < self.code.len();
        let mut optional = [event, reset, idle].into_iter();
        check(
            need.iter().all(func) && optional.all(|w| func(&w) || w == (0, None)),
            "class functions",
        )
    }

    /// The code and data (with the zeroed part) for their addresses: `code_base` in the
    /// 48-bit view, `data_base` in the 32-bit view, `import` the address of an import id.
    // TRLC-LINKS: REQ-SND-604
    pub fn relocate(
        &self,
        code_base: u32,
        data_base: u32,
        import: &dyn Fn(u32) -> Option<u32>,
    ) -> Result<(Vec<u64>, Vec<u32>)> {
        let mut code = self.code.clone();
        let mut data = self.data.clone();
        data.resize(data.len().saturating_add(self.bss as usize), 0);
        for r in &self.relocs {
            let add = match r.base {
                Base::Code => Some(code_base),
                Base::Data => Some(data_base),
                Base::Import(k) => self.imports.get(k as usize).and_then(|&id| import(id)),
            };
            let add = add.ok_or(Error::Invalid("import id"))?;
            r.apply(&mut code, &mut data, add)?;
        }
        Ok((code, data))
    }
}

/// The words of an image that are still to be read.
struct Words<'a>(&'a [u32]);

impl<'a> Words<'a> {
    /// The next `n` words.
    // TRLC-LINKS: REQ-SND-601
    fn take(&mut self, n: usize) -> Result<&'a [u32]> {
        let (part, rest) = self
            .0
            .split_at_checked(n)
            .ok_or(Error::Invalid("DSPX size"))?;
        self.0 = rest;
        Ok(part)
    }
}

/// The instructions packed in `words`, three half-words each.
// TRLC-LINKS: REQ-SND-604
fn read_code(words: &[u32], n: usize) -> Vec<u64> {
    let shorts: Vec<u64> = words
        .iter()
        .flat_map(|w| [*w as u16 as u64, (*w >> 16) as u64])
        .collect();
    let packed = |c: &[u64]| c.iter().rev().fold(0, |i, s| i << 16 | s);
    shorts.chunks_exact(3).take(n).map(packed).collect()
}

/// The header and the words after it, of an image with the right size and checksum.
// TRLC-LINKS: REQ-SND-601
fn read_parts(bytes: &[u8]) -> Result<([u32; HEADER_WORDS], Vec<u32>)> {
    let (head, body) = bytes
        .split_first_chunk::<{ HEADER_WORDS * 4 }>()
        .ok_or(Error::Truncated)?;
    let mut r = Reader::new(head);
    let mut h = [0u32; HEADER_WORDS];
    for x in &mut h {
        *x = r.u32()?;
    }
    let [magic, abi, words, crc, ..] = h;
    if magic != MAGIC {
        return Err(Error::BadMagic);
    }
    check(abi == ABI, "DSPX abi")?;
    let size = (words as usize).checked_mul(4);
    check(
        size == Some(bytes.len()) && words as usize <= MAX_WORDS,
        "DSPX size",
    )?;
    if crc32(body) != crc {
        return Err(Error::Checksum("DSPX"));
    }
    let word = |c: &[u8]| c.iter().rev().fold(0, |w, b| w << 8 | *b as u32);
    Ok((h, body.chunks_exact(4).map(word).collect()))
}

/// One relocation entry (two words).
// TRLC-LINKS: REQ-SND-601
fn read_reloc(p: &[u32]) -> Result<Reloc> {
    let &[what, offset] = p else {
        return Err(Error::Truncated);
    };
    let base = match what >> 20 & 0xF {
        0 => Base::Code,
        1 => Base::Data,
        2 => Base::Import(what as u16),
        _ => return Err(Error::Invalid("relocation target")),
    };
    let in_code = match what >> 16 & 0xF {
        0 => true,
        1 => false,
        _ => return Err(Error::Invalid("relocation section")),
    };
    Ok(Reloc {
        ty: (what >> 24) as u8,
        base,
        in_code,
        offset,
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use alloc::vec;

    /// A class with three functions and one parameter.
    // TRLC-LINKS: REQ-SND-604
    pub(crate) fn sample() -> Image {
        let mut data = vec![0u32; 16];
        data[..9].copy_from_slice(&[0, 1, 1, 1, 12, 10, 0, 1, 2]);
        data[12..].copy_from_slice(&[0, 0x3F80_0000, 0x3F00_0000, 1]);
        let rel = |base, offset| Reloc {
            ty: 1,
            base,
            in_code: false,
            offset,
        };
        let code = |base, offset| Reloc {
            ty: 4,
            base,
            in_code: true,
            offset,
        };
        Image {
            code: vec![0x1234_5678_9ABC, 0x0600_0000_0002, 0x0600_0000_0000],
            data,
            bss: 5,
            relocs: vec![
                code(Base::Code, 1),
                code(Base::Import(0), 2),
                rel(Base::Data, 4),
                rel(Base::Code, 6),
                rel(Base::Code, 7),
                rel(Base::Code, 8),
            ],
            imports: vec![1],
            class_off: 0,
            state_int: 10,
            n_in: 1,
            n_out: 1,
            n_params: 1,
            ..Image::default()
        }
    }

    #[test]
    // TRLC-LINKS: REQ-SND-604
    fn round_trip_and_relocate() {
        let i = sample();
        let b = i.encode().unwrap();
        assert_eq!(Image::parse(&b).unwrap(), i);
        let (c, d) = i
            .relocate(0x8C100, 0xE0000, &|k| (k == 1).then_some(0xAC000))
            .unwrap();
        assert_eq!(c, [0x1234_5678_9ABC, 0x0600_0008_C102, 0x0600_000A_C000]);
        assert_eq!((d[4], d[8], d.len()), (0xE000C, 0x8C102, 21));
    }

    #[test]
    // TRLC-LINKS: REQ-SND-601
    fn bad_images_are_refused() {
        let b = sample().encode().unwrap();
        for n in 0..b.len() {
            assert!(Image::parse(&b[..n]).is_err(), "truncated to {n}");
            let mut x = b.clone();
            x[n] ^= 0x55;
            // (state_ext and events, bytes 44..48 and 60..64, are free values: the
            // container's own CRC covers them)
            if !(44..48).contains(&n) && !(60..64).contains(&n) && !(24..28).contains(&n) {
                assert!(Image::parse(&x).is_err(), "byte {n} changed");
            }
        }
        type Change = fn(&mut Image);
        let bad: [Change; 11] = [
            |i| i.relocs[1].offset = 3,
            |i| i.relocs[5].offset = 16,
            |i| i.relocs[0].ty = 5,
            |i| i.relocs[1].base = Base::Import(1),
            // two relocations of one field, in the code and in the class
            |i| i.relocs.insert(1, i.relocs[0]),
            |i| i.relocs.push(i.relocs[5]),
            |i| i.imports[0] = 60000,
            |i| i.class_off = 5,
            |i| i.data[4] = 13,
            |i| i.data[8] = 3,
            |i| i.bss = MAX_DATA,
        ];
        for (k, f) in bad.iter().enumerate() {
            let mut i = sample();
            f(&mut i);
            assert!(i.encode().is_err(), "case {k}");
        }
    }

    /// The engine computes with the minimum, maximum and default of a parameter as they are.
    #[test]
    // TRLC-LINKS: REQ-SND-601
    fn the_values_of_a_parameter_are_numbers_in_their_order() {
        let with = |values: [f32; 3]| {
            let mut i = sample();
            i.data[12..15].copy_from_slice(&values.map(f32::to_bits));
            i.encode().is_ok()
        };
        for good in [[-1.0, 1.0, 1.0], [2.0, 2.0, 2.0], [-1.0e30, 1.0e30, 0.0]] {
            assert!(with(good), "{good:?}");
        }
        for wrong in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 1.1e30, -1.1e30] {
            for place in 0..3 {
                let mut values = [0.0; 3];
                values[place] = wrong;
                assert!(!with(values), "{values:?}");
            }
        }
        assert!(!with([0.0, 1.0, 2.0]) && !with([0.0, 1.0, -1.0]) && !with([1.0, 0.0, 0.5]));
    }

    /// A relocation of a number of the class would add an address to it.
    #[test]
    // TRLC-LINKS: REQ-SND-601
    fn the_numbers_of_the_class_take_no_relocation() {
        for offset in [0, 1, 2, 3, 5] {
            let mut i = sample();
            let at = i.relocs.partition_point(|r| r.in_code || r.offset < offset);
            let number = Reloc {
                ty: 1,
                base: Base::Data,
                in_code: false,
                offset,
            };
            i.relocs.insert(at, number);
            assert!(i.encode().is_err(), "word {offset}");
        }
    }
}
