// ENGMODEL-OWNER-UNIT: FU-SND-PACK
//! Sound modules from strangers (.ohx), past every checksum: a good module is changed word by word and
//! byte by byte, then gets right sizes and checksums again. The reader must not panic, and what it
//! takes must be safe to relocate and read back the same.
//!
//! The input is a list of changes of 9 bytes: the place (low 2 bits: image, header, parameters or text),
//! the offset and the new value; bit 2 of the place adds the value instead, bit 3 inserts it. Bit 4
//! makes the change in the image for the second DSP, which a module for the whole unit has.
#![no_main]
use libfuzzer_sys::fuzz_target;
use soundpack::container::{ContainerBuilder, Kind};
use soundpack::crc32::crc32;
use soundpack::dspx::{Base, Image, Reloc, HEADER_WORDS};
use soundpack::licence::{self, Provenance};
use soundpack::meta::{self, Meta};
use soundpack::{module, Module};

const UI: &str = r#"{"v":1,"name":"x","class":"drive","pages":[{"title":"","items":[{"p":0,"label":"a","widget":"knob"}]}]}"#;

/// Three functions, one parameter, an import, and a relocation of every kind.
// TRLC-LINKS: REQ-SND-601
fn image() -> Image {
    let mut data = vec![0u32; 16];
    data[..9].copy_from_slice(&[0, 1, 1, 1, 12, 10, 0, 1, 2]);
    data[13..].copy_from_slice(&[0x3F80_0000, 0x3F00_0000, 1]);
    let reloc = |ty, in_code, (base, offset)| Reloc {
        ty,
        base,
        in_code,
        offset,
    };
    Image {
        code: vec![0x1234_5678_9ABC, 0x0600_0000_0002, 0x0600_0000_0000],
        data,
        bss: 5,
        relocs: vec![
            reloc(4, true, (Base::Code, 1)),
            reloc(6, true, (Base::Import(0), 2)),
            reloc(1, false, (Base::Data, 4)),
            reloc(1, false, (Base::Code, 6)),
            reloc(1, false, (Base::Code, 7)),
            reloc(1, false, (Base::Code, 8)),
        ],
        imports: vec![1],
        state_int: 10,
        n_in: 1,
        n_out: 1,
        n_params: 1,
        ..Image::default()
    }
}

/// The chunks that a change can reach: the image, the header, the parameters, the text, and the
/// image for the second DSP.
struct Parts([Vec<u8>; 5]);

/// Where the header has the module's flags, and the size "unit" in them.
const FLAGS: usize = 48;
const UNIT: u8 = 4;

impl Parts {
    // TRLC-LINKS: REQ-SND-601
    fn new() -> Parts {
        let image = image().encode().expect("a good image");
        let header = [1u32, 1, 1, 1, 1, 0, 10, 0, 1000, 0, 3, 0, 0, 0, 0, 0];
        let param = [0.0f32, 1.0, 0.5, 0.0].map(f32::to_bits);
        let bytes = |w: &[u32]| w.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<u8>>();
        let params = [bytes(&param), bytes(&[1])].concat();
        Parts([image, bytes(&header), params, UI.into(), Vec::new()])
    }

    /// The module takes the whole unit, with the same image for the second DSP.
    // TRLC-LINKS: REQ-SND-601
    fn for_the_unit(&mut self) {
        self.0[4] = image().encode().expect("a good image");
        if let Some(flags) = self.0[1].get_mut(FLAGS) {
            *flags |= UNIT;
        }
    }

    // TRLC-LINKS: REQ-SND-601
    fn change(&mut self, place: u8, at: u32, value: u32) {
        if place & 16 != 0 && self.0[4].is_empty() {
            self.for_the_unit();
        }
        let place_of = if place & 16 != 0 { 4 } else { place & 3 };
        let part = &mut self.0[usize::from(place_of)];
        let at = at as usize % (part.len() / 4 + 1) * 4;
        if place & 8 != 0 {
            part.splice(at..at, value.to_le_bytes());
        } else if let Some(old) = part.get_mut(at..at + 4) {
            let was = u32::from_le_bytes([old[0], old[1], old[2], old[3]]);
            let new = if place & 4 != 0 {
                was.wrapping_add(value)
            } else {
                value
            };
            old.copy_from_slice(&new.to_le_bytes());
        }
    }

    /// The images with the right sizes and checksums.
    // TRLC-LINKS: REQ-SND-601
    fn sealed_images(&self) -> Vec<Vec<u8>> {
        let images = [&self.0[0], &self.0[4]];
        images
            .into_iter()
            .filter(|i| !i.is_empty())
            .map(|i| sealed(i))
            .collect()
    }

    // TRLC-LINKS: REQ-SND-601
    fn file(&self, images: &[Vec<u8>]) -> Vec<u8> {
        let entry = |(k, v): (&str, &str)| (k.to_string(), v.to_string());
        let entries = [
            ("module", "org.example.x"),
            ("version", "1.0.0"),
            ("name", "x"),
        ];
        let meta = Meta {
            entries: entries.map(entry).into(),
        };
        let provenance = Provenance {
            spdx: "MIT".into(),
            redistributable: true,
            ..Provenance::default()
        };
        let mut b = ContainerBuilder::new(Kind::Module);
        b.push(module::TAG_HEADER, self.0[1].clone());
        b.push(module::TAG_PARAMS, self.0[2].clone());
        b.push(module::TAG_UI, self.0[3].clone());
        for image in images {
            b.push(module::TAG_IMAGE, image.clone());
        }
        b.push(meta::TAG, meta.encode());
        b.push(licence::TAG, provenance.encode());
        b.build()
    }
}

// TRLC-LINKS: REQ-SND-601
fn sealed(image: &[u8]) -> Vec<u8> {
    let mut image = image.to_vec();
    let words = (image.len() / 4) as u32;
    let crc = crc32(&image[HEADER_WORDS * 4..]);
    image[8..12].copy_from_slice(&words.to_le_bytes());
    image[12..16].copy_from_slice(&crc.to_le_bytes());
    image
}

/// An image that was taken: what the loader relies on.
// TRLC-LINKS: REQ-SND-601
fn check_image(i: &Image) {
    let (code, data) = i
        .relocate(0x8_C100, 0xE_0000, &|_| Some(0xA_C000))
        .expect("it relocates");
    assert_eq!(
        (code.len(), data.len()),
        (i.code.len(), i.data.len() + i.bss as usize)
    );
    let class = &data[i.class_off as usize..][..12];
    for f in class[6..].iter().filter(|f| **f != 0) {
        assert!(
            (0x8_C100..0x8_C100 + code.len() as u32).contains(f),
            "a function outside"
        );
    }
    let table = class[4].wrapping_sub(0xE_0000) as usize;
    assert!(
        i.n_params == 0 || table + 4 * i.n_params as usize <= i.data.len(),
        "the table outside"
    );
    assert_eq!(
        Image::parse(&i.encode().expect("it encodes")).as_ref(),
        Ok(i)
    );
}

fuzz_target!(|input: &[u8]| {
    let mut parts = Parts::new();
    for c in input.chunks_exact(9) {
        let word = |k: usize| u32::from_le_bytes([c[k], c[k + 1], c[k + 2], c[k + 3]]);
        parts.change(c[0], word(1), word(5));
    }
    let images = parts.sealed_images();
    let module = Module::from_bytes(&parts.file(&images));
    if input.is_empty() {
        module.as_ref().expect("the module without changes is good");
        parts.for_the_unit();
        let unit = Module::from_bytes(&parts.file(&parts.sealed_images()));
        assert!(unit.expect("so is the one for the unit").second.is_some());
    }
    for image in images.iter().filter_map(|i| Image::parse(i).ok()) {
        check_image(&image);
    }
    if let Ok(m) = module {
        let again = m.to_bytes().expect("a module that was read can be written");
        assert_eq!(Module::from_bytes(&again).as_ref(), Ok(&m));
    }
});
