// ENGMODEL-OWNER-UNIT: FU-SND-PACK
//! Sound module, magic `OHSX`, item kind 8 (docs/sound-modules.md §2): one effect or
//! instrument as a relocatable DSP image, its parameters and its user interface.
//!
//! ```text
//! MXHD  u32 abi, n_in, n_out, n_params, class, events, state_int, state_ext, cycles,
//!       cycles_bound, code_words48, emits, flags, ir_samples, 2 reserved (zero)   (64 bytes)
//! PARM  per parameter: f32 min, max, default, step, u32 flags                    (20 bytes)
//! UIJS  UTF-8 JSON (§4)
//! DSPX  the DSP image (crate::dspx)
//! PRES  optional: the presets (JSON, §4)
//! SRCF  optional: the source
//! META, LICN as in every item
//! SIGN  optional, last: u8[32] Ed25519 public key, u8[64] signature of the digest
//! ```

use crate::bytes::{Reader, Writer};
use crate::container::{Container, ContainerBuilder, Kind};
use crate::dspx::{self, Image};
use crate::json::Json;
use crate::licence::{self, Provenance};
use crate::limits;
use crate::meta::{self, Meta};
use crate::sha256::Sha256;
use crate::{Error, Result};
use alloc::string::{String, ToString};
use alloc::{format, vec, vec::Vec};

pub const TAG_HEADER: [u8; 4] = *b"MXHD";
pub const TAG_PARAMS: [u8; 4] = *b"PARM";
pub const TAG_UI: [u8; 4] = *b"UIJS";
pub const TAG_IMAGE: [u8; 4] = *b"DSPX";
pub const TAG_PRESETS: [u8; 4] = *b"PRES";
pub const TAG_SOURCE: [u8; 4] = *b"SRCF";
pub const TAG_SIGN: [u8; 4] = *b"SIGN";

/// Parameter flags (PF_* of block.h, and tempo).
pub const PF_SMOOTH: u32 = 1;
pub const PF_INT: u32 = 2;
/// The engine writes the transport's tempo; on no page and in no preset.
pub const PF_TEMPO: u32 = 4;
/// The value is the resource id of a library item: an impulse response, a model.
pub const PF_IR: u32 = 8;
pub const PF_MODEL: u32 = 16;
/// A switch that lets the sound hold its level while it is on, such as a freeze.
pub const PF_HOLD: u32 = 32;
const PF_ALL: u32 = 63;
/// The most samples of an impulse response that a module may ask for: 3 s at 48 kHz. A limit of the
/// file format, so it is not in abi/limits.toml, the table of what a DSP can do.
pub const MAX_IR_SAMPLES: u32 = 144_000;
/// Header flags: experimental, the size in the two bits above it, and unfinished.
const MF_EXPERIMENTAL: u32 = 1;
const MF_SIZE: u32 = 1;
const MF_UNFINISHED: u32 = 8;
/// First bytes of the signed digest.
const SIGN_PREFIX: &[u8] = b"OHSX-SIGN-1";

/// Largest UI description and source, bytes.
pub const MAX_UI: usize = limits::UI_BYTES as usize;
pub const MAX_PRESETS: usize = limits::SETTINGS_BYTES as usize;
pub const MAX_SOURCE: usize = 1024 * 1024;
pub const MAX_METERS: usize = 4;

/// The class names of §3; the class code is the index + 1.
pub const CLASSES: [&str; 14] = [
    "drive",
    "amp",
    "cab",
    "dynamics",
    "eq",
    "modulation",
    "delay",
    "reverb",
    "pitch",
    "synth",
    "keys",
    "drums",
    "utility",
    "midi",
];

/// The code of a class name (`filter` is `eq`, `guitar-to-midi` is `midi`).
// TRLC-LINKS: REQ-SND-600
pub fn class_code(name: &str) -> Option<u32> {
    let name = match name {
        "filter" | "eq/filter" => "eq",
        "midi source" | "midi-source" | "guitar-to-midi" => "midi",
        n => n,
    };
    let mut numbered = CLASSES.iter().zip(1..);
    numbered.find(|(c, _)| **c == name).map(|(_, k)| k)
}

/// The name of a class code.
// TRLC-LINKS: REQ-SND-600
pub fn class_name(code: u32) -> Option<&'static str> {
    CLASSES.get((code as usize).checked_sub(1)?).copied()
}

/// Bytes of a `PARM` entry.
pub const PARAM_LEN: usize = 20;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Param {
    pub min: f32,
    pub max: f32,
    pub default: f32,
    pub step: f32,
    pub flags: u32,
}

/// How much of the unit a module may take (§6).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Size {
    /// It shares a DSP with others.
    #[default]
    Normal,
    /// It has a DSP to itself.
    Large,
    /// It has both DSPs, with an image for each.
    Unit,
}

impl Size {
    const ALL: [(Size, &'static str); 3] = [
        (Size::Normal, "normal"),
        (Size::Large, "large"),
        (Size::Unit, "unit"),
    ];

    /// The size that `declare helix_size` names.
    // TRLC-LINKS: REQ-SND-628
    pub fn named(name: &str) -> Option<Size> {
        Size::ALL.iter().find(|(_, n)| *n == name).map(|(s, _)| *s)
    }

    // TRLC-LINKS: REQ-SND-628
    pub fn name(self) -> &'static str {
        let [normal, large, unit] = Size::ALL;
        match self {
            Size::Normal => normal.1,
            Size::Large => large.1,
            Size::Unit => unit.1,
        }
    }
}

/// A signature: who made the file, not that it is safe.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Signature {
    pub key: [u8; 32],
    pub signature: [u8; 64],
}

#[derive(Debug, Clone, PartialEq)]
pub struct Module {
    pub class: u32,
    /// Bit k: the module sends events of kind k (EV_ of block.h).
    pub emits: u32,
    /// Measured and proven worst-case cycles of a 32-sample block (0: not known).
    pub cycles: u32,
    pub cycles_bound: u32,
    /// Built over the limits, or without a measurement, because its author said so.
    pub experimental: bool,
    /// Its author says that it does not reach its goals yet, and in the description what does not work. It
    /// is checked like any other.
    pub unfinished: bool,
    pub size: Size,
    /// The most samples of an impulse response it plays; 0: all, or it plays none.
    pub ir_samples: u32,
    /// Samples per process() block (0 or 32 = default 32; 16 for 16-sample hosts).
    pub block_size: u32,
    pub params: Vec<Param>,
    /// The UI tree (JSON text, §4).
    pub ui: String,
    /// What runs on the module's DSP; on DSP 1, if it has both.
    pub image: Image,
    /// What a module of the size [`Size::Unit`] runs on DSP 2, on the outputs of `image`.
    pub second: Option<Image>,
    pub presets: Option<String>,
    pub source: Option<Vec<u8>>,
    pub meta: Meta,
    pub provenance: Provenance,
    pub signature: Option<Signature>,
}

// TRLC-LINKS: REQ-SND-601
fn check(ok: bool, what: &'static str) -> Result<()> {
    if ok {
        Ok(())
    } else {
        Err(Error::Invalid(what))
    }
}

/// The three numbers of a version `x.y.z`, which decide what is newer. What follows them after a `-` or `+` does
/// not count. None: no version, or a number above [`limits::VERSION_MOST`].
// TRLC-LINKS: REQ-SND-971
pub fn version(text: &str) -> Option<[u16; 3]> {
    let (core, rest) = text.split_at(text.find(['-', '+']).unwrap_or(text.len()));
    let plain = |c: u8| c.is_ascii_alphanumeric() || b".-+".contains(&c);
    let mut parts = core.split('.');
    let mut out = [0; 3];
    for n in &mut out {
        *n = version_number(parts.next()?)?;
    }
    (parts.next().is_none() && rest.bytes().all(plain)).then_some(out)
}

// TRLC-LINKS: REQ-SND-971
fn version_number(text: &str) -> Option<u16> {
    let digits = (1..=5).contains(&text.len()) && text.bytes().all(|c| c.is_ascii_digit());
    let number = text.parse::<u32>().ok().filter(|_| digits)?;
    u16::try_from(number)
        .ok()
        .filter(|_| number <= limits::VERSION_MOST)
}

/// A dotted name of lower-case letters, digits, `-` and `_`.
// TRLC-LINKS: REQ-SND-601
fn is_module_name(v: &str) -> bool {
    v.len() <= 96
        && v.split('.').count() >= 2
        && v.split('.').all(|p| {
            !p.is_empty()
                && p.bytes()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || b"-_".contains(&c))
        })
}

impl Param {
    /// The figures are numbers that the screen, the engine and the studio can calculate with: in their 32-bit
    /// floats every value, position and step of the control stays a finite number.
    // TRLC-LINKS: REQ-SND-601, REQ-SND-969
    pub fn check(&self) -> Result<()> {
        let most = limits::CONTROL_MOST as f32;
        let least = 1.0 / limits::CONTROL_PARTS as f32;
        // (a NaN fails every comparison)
        let all = [self.min, self.max, self.default, self.step];
        let sized = all.iter().all(|x| x.abs() <= most);
        check(sized, "parameter value")?;
        // (the lowest value may be negative, the step may not)
        for x in [self.min.abs(), self.step] {
            check(x == 0.0 || x >= least, "parameter value")?;
        }
        let span = self.max - self.min;
        let inside = (self.min..=self.max).contains(&self.default);
        check(span >= least && inside, "parameter range")?;
        let steps = self.step == 0.0 || span / self.step <= most;
        check(steps, "parameter range")?;
        self.check_flags()
    }

    // TRLC-LINKS: REQ-SND-601
    fn check_flags(&self) -> Result<()> {
        let item = self.flags & (PF_IR | PF_MODEL);
        let one_kind = [0, PF_IR, PF_MODEL].contains(&item);
        check(self.flags & !PF_ALL == 0 && one_kind, "parameter flags")?;
        let is_number = self.flags & PF_INT != 0;
        check(item == 0 || is_number, "parameter flags")?;
        let is_switch = is_number && item == 0 && [self.min, self.max] == [0.0, 1.0];
        check(self.flags & PF_HOLD == 0 || is_switch, "parameter flags")
    }

    /// Reads and checks the entries of a `PARM` chunk. Every reader of the format uses this one.
    // TRLC-LINKS: REQ-SND-601, REQ-SND-969
    pub fn table(data: &[u8]) -> Result<Vec<Param>> {
        check(data.len().is_multiple_of(PARAM_LEN), "parameter table size")?;
        let mut r = Reader::new(data);
        (0..data.len() / PARAM_LEN)
            .map(|_| {
                let p = Param {
                    min: r.f32()?,
                    max: r.f32()?,
                    default: r.f32()?,
                    step: r.f32()?,
                    flags: r.u32()?,
                };
                p.check().map(|()| p)
            })
            .collect()
    }
}

impl Module {
    /// Default block size in samples when header word 14 is 0.
    pub const DEFAULT_BLOCK: u32 = 32;

    /// Samples per process() block (32 by default, or 16 when built with `--block 16`).
    // TRLC-LINKS: REQ-SND-076
    pub fn block_size(&self) -> u32 {
        match self.block_size {
            0 => Self::DEFAULT_BLOCK,
            n => n,
        }
    }

    /// The images, in the order of the DSPs.
    // TRLC-LINKS: REQ-SND-076
    pub fn parts(&self) -> impl Iterator<Item = &Image> {
        core::iter::once(&self.image).chain(&self.second)
    }

    /// The meters of the UI (widget `meter`), in index order.
    // TRLC-LINKS: REQ-SND-606
    fn check_ui(&self) -> Result<()> {
        check(self.ui.len() <= MAX_UI, "UI size")?;
        let ui = Json::parse(&self.ui)?;
        check(ui.get("v").and_then(Json::num) == Some(1.0), "UI version")?;
        let class = ui.get("class").and_then(Json::str);
        check(class == class_name(self.class), "UI class")?;
        check(ui.get("name").and_then(Json::str).is_some(), "UI name")?;
        let pages = ui.get("pages").ok_or(Error::Invalid("UI pages"))?;
        check(matches!(pages, Json::Arr(_)), "UI pages")?;
        for it in pages
            .items()
            .iter()
            .flat_map(|p| p.get("items").map_or(&[][..], Json::items))
        {
            let widget = it.get("widget").and_then(Json::str);
            let label = it.get("label").and_then(Json::str);
            check(widget.is_some() && label.is_some(), "UI item")?;
            let p = it.get("p").and_then(Json::num).unwrap_or(-1.0);
            let n = if widget == Some("meter") {
                MAX_METERS
            } else {
                self.params.len()
            };
            check(
                p >= 0.0 && p < n as f64 && p == (p as u32) as f64,
                "UI item index",
            )?;
        }
        Ok(())
    }

    /// A whole-unit module has a second image, which takes what the first gives and the same controls.
    // TRLC-LINKS: REQ-SND-076
    fn check_second(&self) -> Result<()> {
        let expected = self.size == Size::Unit;
        check(self.second.is_some() == expected, "module images")?;
        let Some(second) = &self.second else {
            return Ok(());
        };
        check(second.n_in == self.image.n_out, "channels between the DSPs")?;
        let same = second.n_params == self.image.n_params;
        check(same, "parameters of the second image")
    }

    // TRLC-LINKS: REQ-SND-601
    fn validate(&self) -> Result<()> {
        self.parts().try_for_each(Image::validate)?;
        self.check_second()?;
        check(class_name(self.class).is_some(), "module class")?;
        check(
            self.params.len() == self.image.n_params as usize,
            "parameter count",
        )?;
        self.params.iter().try_for_each(Param::check)?;
        self.parts().try_for_each(|i| self.check_table(i))?;
        let plays = self.params.iter().any(|p| p.flags & PF_IR != 0);
        check(
            self.ir_samples == 0 || plays && self.ir_samples <= MAX_IR_SAMPLES,
            "impulse response samples",
        )?;
        check(matches!(self.block_size, 0 | 16 | 32), "block size")?;
        check(
            self.meta.get("module").is_some_and(is_module_name),
            "module name",
        )?;
        check(
            self.meta.get("version").and_then(version).is_some(),
            "module version",
        )?;
        check(self.meta.get("name").is_some(), "name")?;
        // (the host adds up the cycles of a preset: only an experimental module may lack them)
        check(self.cycles > 0 || self.experimental, "module not measured")?;
        check(
            self.source.as_ref().is_none_or(|s| s.len() <= MAX_SOURCE),
            "source size",
        )?;
        self.check_ui()?;
        if let Some(p) = &self.presets {
            check(self.preset_faults(p).is_empty(), "presets")?;
        }
        Ok(())
    }

    /// The engine limits a value by the table in the image; the studio and the unit's screen show the one of the
    /// file. The mark for smoothing may differ: it changes nothing that a player sees.
    // TRLC-LINKS: REQ-SND-977
    fn check_table(&self, image: &Image) -> Result<()> {
        let rows = image.params();
        let same = |(row, p): (&[u32; 4], &Param)| {
            let [min, max, default] = [row[0], row[1], row[2]].map(f32::from_bits);
            [min, max, default] == [p.min, p.max, p.default] && (row[3] ^ p.flags) & !PF_SMOOTH == 0
        };
        let all = rows.len() == self.params.len() && rows.iter().zip(&self.params).all(same);
        check(all, "parameters differ from the DSP image")
    }

    /// The label and index of every parameter on a page.
    // TRLC-LINKS: REQ-SND-603
    pub fn labels(&self) -> Vec<(String, usize)> {
        let Ok(ui) = Json::parse(&self.ui) else {
            return Vec::new();
        };
        let pages = ui.get("pages").map_or(&[][..], Json::items);
        pages
            .iter()
            .filter_map(|p| p.get("items"))
            .flat_map(Json::items)
            .filter(|i| i.get("widget").and_then(Json::str) != Some("meter"))
            .filter_map(|i| {
                let p = i.get("p")?.num()? as usize;
                (p < self.params.len()).then_some((i.get("label")?.str()?.into(), p))
            })
            .collect()
    }

    /// Every fault of the presets `text` (§4: size, number, names, labels, ranges); empty when they are good.
    // ENGMODEL-LINKS: IF-SND-MODULE-PRESETS
    // TRLC-LINKS: REQ-SND-603, REQ-SND-970
    pub fn preset_faults(&self, text: &str) -> Vec<String> {
        if text.len() > MAX_PRESETS {
            let size = text.len();
            return vec![format!(
                "{size} bytes of text; a sound can have {MAX_PRESETS}"
            )];
        }
        let j = match Json::parse(text) {
            Ok(j) => j,
            Err(e) => return vec![e.to_string()],
        };
        let labels = self.labels();
        let mut bad = Vec::new();
        if j.get("v").and_then(Json::num) != Some(1.0) {
            bad.push("\"v\" must be 1".into());
        }
        let id = self.meta.get("module");
        if j.get("module").and_then(Json::str) != id {
            bad.push(format!("\"module\" must be {}", id.unwrap_or("")));
        }
        let presets = j.get("presets").map_or(&[][..], Json::items);
        let (n, most) = (presets.len(), limits::SETTINGS_MOST);
        if n > most as usize {
            bad.push(format!("{n} of them; a sound can have {most}"));
        }
        bad.extend(presets.iter().flat_map(|p| self.one_faults(p, &labels)));
        bad
    }

    /// The faults of one preset.
    // TRLC-LINKS: REQ-SND-603
    fn one_faults(&self, p: &Json, labels: &[(String, usize)]) -> Vec<String> {
        let name = p.get("name").and_then(Json::str).unwrap_or("");
        let nameless = name.is_empty().then(|| "a preset has no name".into());
        let values = p.get("params").map_or(&[][..], Json::members);
        let faults = values
            .iter()
            .filter_map(|(k, v)| self.value_fault((labels, k), v));
        let faults = faults.map(|f| format!("{name}: {f}"));
        nameless.into_iter().chain(faults).collect()
    }

    /// Why the preset value `v` of the control `label` (of `labels`) is wrong.
    // TRLC-LINKS: REQ-SND-603
    fn value_fault(&self, (labels, label): (&[(String, usize)], &str), v: &Json) -> Option<String> {
        let control = labels.iter().find(|(l, _)| l == label);
        let Some(q) = control.and_then(|(_, k)| self.params.get(*k)) else {
            let end = format!(" {label}");
            let longer = labels.iter().filter(|(l, _)| l.ends_with(&end));
            let longer: Vec<&str> = longer.map(|(l, _)| l.as_str()).collect();
            let hint = match longer.is_empty() {
                true => String::new(),
                false => format!("; there is {}", longer.join(", ")),
            };
            return Some(format!("no control {label}{hint}"));
        };
        let good = v
            .num()
            .is_some_and(|x| (q.min..=q.max).contains(&(x as f32)));
        (!good).then(|| format!("{label} must be {}..{}", q.min, q.max))
    }

    /// `MXHD`
    // TRLC-LINKS: REQ-SND-600
    fn header(&self) -> Vec<u8> {
        let i = ImageWords::of(&self.image, self.second.as_ref());
        let mut h = Writer::new();
        for x in [
            dspx::ABI,
            i.n_in,
            i.n_out,
            i.n_params,
            self.class,
            i.events,
            i.state_int,
            i.state_ext,
            self.cycles,
            self.cycles_bound,
            i.code,
            self.emits,
            self.flags(),
            self.ir_samples,
            if self.block_size == 0 || self.block_size == Self::DEFAULT_BLOCK {
                0
            } else {
                self.block_size
            },
            0,
        ] {
            h.u32(x);
        }
        h.into_inner()
    }

    /// `PARM`
    // TRLC-LINKS: REQ-SND-600
    fn param_table(&self) -> Vec<u8> {
        let mut p = Writer::new();
        for x in &self.params {
            for v in [x.min, x.max, x.default, x.step] {
                p.f32(v);
            }
            p.u32(x.flags);
        }
        p.into_inner()
    }

    /// The chunks before `SIGN`, in file order.
    // TRLC-LINKS: REQ-SND-600
    fn chunks(&self) -> Result<Vec<([u8; 4], Vec<u8>)>> {
        self.validate()?;
        if self.provenance.check().is_err() {
            return Err(Error::Invalid("licence"));
        }
        let mut c = alloc::vec![
            (TAG_HEADER, self.header()),
            (TAG_PARAMS, self.param_table()),
            (TAG_UI, self.ui.clone().into_bytes()),
        ];
        for image in self.parts() {
            c.push((TAG_IMAGE, image.encode()?));
        }
        if let Some(s) = &self.presets {
            c.push((TAG_PRESETS, s.clone().into_bytes()));
        }
        if let Some(s) = &self.source {
            c.push((TAG_SOURCE, s.clone()));
        }
        c.push((meta::TAG, self.meta.encode()));
        c.push((licence::TAG, self.provenance.encode()));
        Ok(c)
    }

    // TRLC-LINKS: REQ-SND-628, REQ-SND-084
    fn flags(&self) -> u32 {
        let unfinished = if self.unfinished { MF_UNFINISHED } else { 0 };
        self.experimental as u32 | (self.size as u32) << MF_SIZE | unfinished
    }

    /// What `SIGN` signs: SHA-256 over `OHSX-SIGN-1` and each chunk before it (tag, u32 size, data).
    // TRLC-LINKS: REQ-SND-602
    pub fn digest(&self) -> Result<[u8; 32]> {
        let c = self.chunks()?;
        Ok(digest(c.iter().map(|(t, d)| (*t, d.as_slice()))))
    }

    // TRLC-LINKS: REQ-SND-600
    pub fn to_bytes(&self) -> Result<Vec<u8>> {
        let mut b = ContainerBuilder::new(Kind::Module).flags(self.provenance.container_flags());
        for (t, d) in self.chunks()? {
            b.push(t, d);
        }
        if let Some(s) = &self.signature {
            b.push(TAG_SIGN, [&s.key[..], &s.signature[..]].concat());
        }
        Ok(b.build())
    }

    /// Reads and checks a module. A signature is read, not verified (see [`Module::digest`]).
    // ENGMODEL-LINKS: IF-SND-MODULE-FILE, DO-SND-MODULE
    // TRLC-LINKS: REQ-SND-064, REQ-SND-972
    pub fn from_bytes(data: &[u8]) -> Result<Module> {
        let c = Container::parse_kind(data, Kind::Module)?;
        c.check_once(&[TAG_IMAGE])?;
        let (image, second) = read_images(&c)?;
        let words = ImageWords::of(&image, second.as_ref());
        let w = read_module_header(c.require(&TAG_HEADER)?, &words)?;
        let signature = read_signature(&c)?;
        let provenance = Provenance::decode(c.require(&licence::TAG)?)?;
        provenance.check_container_flags(c.flags)?;
        let ui = core::str::from_utf8(c.require(&TAG_UI)?).map_err(|_| Error::Utf8)?;
        let presets = match c.chunk(&TAG_PRESETS) {
            None => None,
            Some(p) => Some(core::str::from_utf8(p).map_err(|_| Error::Utf8)?.into()),
        };
        let m = Module {
            class: w[4],
            emits: w[11],
            cycles: w[8],
            cycles_bound: w[9],
            experimental: w[12] & MF_EXPERIMENTAL != 0,
            unfinished: w[12] & MF_UNFINISHED != 0,
            size: read_size(w[12])?,
            ir_samples: w[13],
            block_size: if w[14] == 0 {
                Self::DEFAULT_BLOCK
            } else {
                w[14]
            },
            params: read_params(c.require(&TAG_PARAMS)?, w[3])?,
            ui: ui.into(),
            image,
            second,
            presets,
            source: c.chunk(&TAG_SOURCE).map(<[u8]>::to_vec),
            meta: Meta::decode(c.require(&meta::TAG)?)?,
            provenance,
            signature,
        };
        m.validate()?;
        Ok(m)
    }

    /// The item id: the first 16 bytes of the file's SHA-256.
    // TRLC-LINKS: REQ-SND-600
    pub fn id(file: &[u8]) -> [u8; 16] {
        let mut id = [0; 16];
        id.copy_from_slice(&crate::sha256::sha256(file)[..16]);
        id
    }
}

/// What `MXHD` says of the images: the inputs of the first and the outputs of the last, all events
/// they take, and of each amount the larger one.
struct ImageWords {
    n_in: u32,
    n_out: u32,
    n_params: u32,
    events: u32,
    state_int: u32,
    state_ext: u32,
    code: u32,
}

impl ImageWords {
    // TRLC-LINKS: REQ-SND-600, REQ-SND-076
    fn of(first: &Image, second: Option<&Image>) -> ImageWords {
        let last = second.unwrap_or(first);
        let most = |amount: fn(&Image) -> u32| amount(first).max(amount(last));
        ImageWords {
            n_in: first.n_in,
            n_out: last.n_out,
            n_params: most(|i| i.n_params),
            events: first.events | last.events,
            state_int: most(|i| i.state_int),
            state_ext: most(|i| i.state_ext),
            code: most(|i| i.code.len() as u32),
        }
    }
}

/// The image, and the second one of a whole-unit module.
// TRLC-LINKS: REQ-SND-076
fn read_images(c: &Container<'_>) -> Result<(Image, Option<Image>)> {
    let first = Image::parse(c.require(&TAG_IMAGE)?)?;
    let mut others = c.chunks_with(&TAG_IMAGE).skip(1);
    let second = others.next().map(|i| Image::parse(i.data)).transpose()?;
    check(others.next().is_none(), "repeated chunk")?;
    Ok((first, second))
}

/// The words of `MXHD`, which must agree with the images.
// TRLC-LINKS: REQ-SND-601
fn read_module_header(h: &[u8], image: &ImageWords) -> Result<[u32; 16]> {
    check(h.len() == 64, "module header size")?;
    let mut r = Reader::new(h);
    let mut w = [0u32; 16];
    for x in &mut w {
        *x = r.u32()?;
    }
    check(w[0] == dspx::ABI, "module abi")?;
    let same = [w[1], w[2], w[3], w[5], w[6], w[7], w[10]]
        == [
            image.n_in,
            image.n_out,
            image.n_params,
            image.events,
            image.state_int,
            image.state_ext,
            image.code,
        ];
    check(same, "module header disagrees with the image")?;
    check(
        matches!(w[14], 0 | 16 | 32) && w[15] == 0,
        "module header reserved words",
    )?;
    Ok(w)
}

/// The size in the header's flags; a bit without a meaning is refused.
// TRLC-LINKS: REQ-SND-628
fn read_size(flags: u32) -> Result<Size> {
    Size::ALL
        .get(((flags & !MF_UNFINISHED) >> MF_SIZE) as usize)
        .map(|(s, _)| *s)
        .ok_or(Error::Invalid("module flags"))
}

/// `SIGN`, which must be the last chunk.
// TRLC-LINKS: REQ-SND-602
fn read_signature(c: &Container<'_>) -> Result<Option<Signature>> {
    let Some(s) = c.chunk(&TAG_SIGN) else {
        return Ok(None);
    };
    let last = c.chunks.last().is_some_and(|l| l.tag == TAG_SIGN);
    check(s.len() == 96 && last, "signature chunk")?;
    let mut r = Reader::new(s);
    Ok(Some(Signature {
        key: r.array()?,
        signature: r.array()?,
    }))
}

// TRLC-LINKS: REQ-SND-601
fn read_params(data: &[u8], n: u32) -> Result<Vec<Param>> {
    check(
        (n as usize).checked_mul(PARAM_LEN) == Some(data.len()),
        "parameter table size",
    )?;
    Param::table(data)
}

/// The digest of [`Module::digest`] for the chunks of a parsed container.
// TRLC-LINKS: REQ-SND-602
pub fn container_digest(c: &Container<'_>) -> [u8; 32] {
    digest(
        c.chunks
            .iter()
            .filter(|c| c.tag != TAG_SIGN)
            .map(|c| (c.tag, c.data)),
    )
}

// TRLC-LINKS: REQ-SND-602
fn digest<'a>(chunks: impl Iterator<Item = ([u8; 4], &'a [u8])>) -> [u8; 32] {
    let mut h = Sha256::new();
    h.update(SIGN_PREFIX);
    for (t, d) in chunks {
        h.update(&t);
        h.update(&(d.len() as u32).to_le_bytes());
        h.update(d);
    }
    h.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    // TRLC-LINKS: REQ-SND-600
    fn sample() -> Module {
        let mut meta = Meta::new();
        meta.set("name", "Test Drive");
        meta.set("module", "org.openhelix.test.drive");
        meta.set("version", "1.0.0");
        Module {
            class: 1,
            emits: 0,
            cycles: 1234,
            cycles_bound: 0,
            experimental: false,
            unfinished: false,
            size: Size::Normal,
            ir_samples: 0,
            block_size: Module::DEFAULT_BLOCK,
            params: vec![Param {
                min: 0.0,
                max: 1.0,
                default: 0.5,
                step: 0.01,
                flags: PF_SMOOTH,
            }],
            ui: r#"{"v":1,"name":"Test Drive","class":"drive","pages":[{"title":"","items":[{"p":0,"label":"Gain","widget":"knob"},{"p":0,"label":"Out","widget":"meter"}]}]}"#.into(),
            image: dspx::tests::sample(),
            second: None,
            presets: Some(
                r#"{"v":1,"module":"org.openhelix.test.drive","presets":[{"name":"A","params":{"Gain":0.25}}]}"#.into(),
            ),
            source: Some(b"process = _;".to_vec()),
            meta,
            provenance: Provenance {
                spdx: "GPL-3.0-or-later".into(),
                author: "Test".into(),
                redistributable: true,
                ..Provenance::default()
            },
            signature: None,
        }
    }

    #[test]
    // TRLC-LINKS: REQ-SND-600
    fn round_trip() {
        let mut m = sample();
        let b = m.to_bytes().unwrap();
        assert_eq!(Module::from_bytes(&b).unwrap(), m);
        let c = Container::parse(&b).unwrap();
        assert_eq!(container_digest(&c), m.digest().unwrap());
        m.signature = Some(Signature {
            key: [7; 32],
            signature: [9; 64],
        });
        let s = m.to_bytes().unwrap();
        assert_eq!(Module::from_bytes(&s).unwrap(), m);
        assert_eq!(
            container_digest(&Container::parse(&s).unwrap()),
            m.digest().unwrap()
        );
        assert_ne!(Module::id(&b), Module::id(&s));
    }

    #[test]
    // TRLC-LINKS: REQ-SND-076
    fn round_trip_block_16() {
        let mut m = sample();
        m.block_size = 16;
        let b = m.to_bytes().unwrap();
        let parsed = Module::from_bytes(&b).unwrap();
        assert_eq!(parsed.block_size(), 16);
        assert_eq!(parsed, m);
        m.block_size = 24;
        assert!(m.to_bytes().is_err());
    }

    #[test]
    // TRLC-LINKS: REQ-SND-076
    fn a_whole_unit_module_has_an_image_for_each_dsp() {
        let mut m = sample();
        let mut second = m.image.clone();
        second.n_in = m.image.n_out;
        second.state_ext += 9;
        second.events = 6;
        (m.size, m.second) = (Size::Unit, Some(second.clone()));
        let b = m.to_bytes().unwrap();
        assert_eq!(Module::from_bytes(&b).unwrap(), m);
        // the header has the larger state, and the events of both
        let words = m.header();
        assert_eq!(words[28..32], second.state_ext.to_le_bytes());
        assert_eq!(words[20..24], (m.image.events | 6).to_le_bytes());

        let refused = |change: &dyn Fn(&mut Module)| {
            let mut bad = m.clone();
            change(&mut bad);
            bad.to_bytes().is_err()
        };
        assert!(refused(&|m| m.size = Size::Large), "two images for one DSP");
        assert!(refused(&|m| m.second = None), "one image for two DSPs");
        let input = |m: &mut Module| m.second.as_mut().unwrap().n_in += 1;
        assert!(refused(&input), "channels that nothing feeds");
        let mut c = ContainerBuilder::new(Kind::Module).flags(m.provenance.container_flags());
        for (tag, data) in m.chunks().unwrap() {
            if tag == TAG_IMAGE {
                c.push(tag, data.clone());
            }
            c.push(tag, data);
        }
        assert!(Module::from_bytes(&c.build()).is_err(), "four images");
    }

    #[test]
    // TRLC-LINKS: REQ-SND-607
    fn an_unmeasured_module_is_experimental() {
        let mut m = sample();
        m.cycles = 0;
        m.experimental = true;
        assert!(m.to_bytes().is_ok());
    }

    #[test]
    // TRLC-LINKS: REQ-SND-628, REQ-SND-084
    fn flags_hold_the_marks_and_the_size() {
        let mut m = sample();
        m.size = Size::Large;
        for (marks, word) in [
            ([false, false], 2),
            ([true, false], 3),
            ([false, true], 10),
            ([true, true], 11),
        ] {
            [m.experimental, m.unfinished] = marks;
            assert_eq!(m.header()[48..52], [word, 0, 0, 0]);
            assert_eq!(Module::from_bytes(&m.to_bytes().unwrap()).unwrap(), m);
        }
        for bad in [6, 14, 16, 1 << 31] {
            assert!(read_size(bad).is_err(), "flags {bad}");
        }
    }

    #[test]
    // TRLC-LINKS: REQ-SND-070
    fn the_header_holds_the_samples_of_a_response() {
        let mut m = sample();
        m.ir_samples = MAX_IR_SAMPLES;
        assert!(m.to_bytes().is_err(), "plays no response");
        let p = Param {
            step: 1.0,
            default: 0.0,
            flags: PF_INT | PF_IR,
            ..m.params[0]
        };
        put(&mut m, p);
        m.presets = None;
        assert_eq!(m.header()[52..56], MAX_IR_SAMPLES.to_le_bytes());
        assert_eq!(Module::from_bytes(&m.to_bytes().unwrap()).unwrap(), m);
        m.ir_samples += 1;
        assert!(m.to_bytes().is_err(), "longer than any");
    }

    #[test]
    // TRLC-LINKS: REQ-SND-603
    fn many_preset_values_are_checked_in_one_pass() {
        let mut m = sample();
        let values = vec![r#""Gain":0.5"#; 1_500].join(",");
        let presets =
            r#"{"v":1,"module":"org.openhelix.test.drive","presets":[{"name":"A","params":{V}}]}"#;
        m.presets = Some(presets.replace('V', &values));
        // a UI of the largest size: 1 500 readings of it would take minutes
        let tip = "x".repeat(MAX_UI - m.ui.len() - 20);
        m.ui =
            m.ui.replacen("\"p\":0", &format!("\"tip\":\"{tip}\",\"p\":0"), 1);
        assert!(m.to_bytes().is_ok());
    }

    /// Gives the control of the sample other figures, in the file and in the image.
    // TRLC-LINKS: REQ-SND-977
    fn put(m: &mut Module, p: Param) {
        m.params[0] = p;
        let row = [
            p.min.to_bits(),
            p.max.to_bits(),
            p.default.to_bits(),
            p.flags,
        ];
        m.image.data[12..].copy_from_slice(&row);
    }

    /// The cases that the studio's reader is tested with too.
    // TRLC-LINKS: REQ-SND-969, REQ-SND-971
    fn shared(key: &str) -> Vec<Json> {
        let all = Json::parse(include_str!("../../../protocol/figures.json")).unwrap();
        let cases = all.get(key).unwrap().items().to_vec();
        assert!(cases.len() > 9, "{key}");
        cases
    }

    #[test]
    // TRLC-LINKS: REQ-SND-969
    fn a_control_has_figures_that_can_be_calculated_with() {
        for c in shared("controls") {
            let v = |i: usize| c.items()[i].num().unwrap() as f32;
            let mut m = sample();
            m.presets = None;
            let p = Param {
                min: v(0),
                max: v(1),
                default: v(2),
                step: v(3),
                flags: 0,
            };
            put(&mut m, p);
            let good = c.items()[4] == Json::Bool(true);
            assert_eq!(m.to_bytes().is_ok(), good, "{c}");
            assert_eq!(Param::table(&m.param_table()).is_ok(), good, "{c}");
        }
        for at in 0..4 {
            for x in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
                let mut table = sample().param_table();
                table[4 * at..4 * at + 4].copy_from_slice(&x.to_le_bytes());
                assert!(Param::table(&table).is_err(), "word {at}: {x}");
            }
        }
        assert!(Param::table(&sample().param_table()[..19]).is_err());
    }

    #[test]
    // TRLC-LINKS: REQ-SND-971
    fn a_version_has_three_numbers_that_every_reader_takes() {
        for c in shared("versions") {
            let text = c.items()[0].str().unwrap();
            let read = version(text).map(|v| v.map(f64::from).to_vec());
            let numbers = c.items()[1].items().iter().filter_map(Json::num);
            let want = Some(numbers.collect::<Vec<_>>()).filter(|n| !n.is_empty());
            assert_eq!(read, want, "{text}");
            let mut m = sample();
            m.meta.set("version", text);
            assert_eq!(m.to_bytes().is_ok(), want.is_some(), "{text}");
        }
    }

    #[test]
    // TRLC-LINKS: REQ-SND-970
    fn more_presets_than_the_unit_lists_are_refused_in_words() {
        let mut m = sample();
        let some = |n: usize, name: &str| {
            let all = vec![format!(r#"{{"name":"{name}"}}"#); n].join(",");
            format!(r#"{{"v":1,"module":"org.openhelix.test.drive","presets":[{all}]}}"#)
        };
        for (text, says) in [
            (some(128, "a"), None),
            (some(129, "a"), Some("129 of them; a sound can have 128")),
            (
                some(1, &"a".repeat(MAX_PRESETS)),
                Some("a sound can have 24576"),
            ),
        ] {
            let faults = m.preset_faults(&text);
            assert_eq!(faults.is_empty(), says.is_none(), "{faults:?}");
            assert!(says.is_none_or(|s| faults[0].contains(s)), "{faults:?}");
            m.presets = Some(text);
            assert_eq!(m.to_bytes().is_ok(), says.is_none());
        }
        let mut m = sample();
        m.ui += &" ".repeat(MAX_UI - m.ui.len());
        assert!(m.to_bytes().is_ok());
        m.ui.push(' ');
        assert_eq!(m.to_bytes(), Err(Error::Invalid("UI size")));
    }

    /// The file of the sample, whole, with another table of parameters.
    // TRLC-LINKS: REQ-SND-977
    fn with_table(table: &[u8]) -> Vec<u8> {
        let good = sample().to_bytes().unwrap();
        let c = Container::parse(&good).unwrap();
        let mut file = ContainerBuilder::new(c.kind).flags(c.flags);
        for x in &c.chunks {
            let data = if x.tag == TAG_PARAMS { table } else { x.data };
            file.push(x.tag, data.to_vec());
        }
        file.build()
    }

    #[test]
    // TRLC-LINKS: REQ-SND-977
    fn the_parameters_are_those_of_the_image() {
        let differ = Err(Error::Invalid("parameters differ from the DSP image"));
        let changes: [fn(&mut Param); 4] = [
            |p| p.min = -1.0,
            |p| p.max = 2.0,
            |p| p.default = 0.25,
            |p| (p.flags, p.step) = (PF_INT, 1.0),
        ];
        for change in changes {
            let mut m = sample();
            change(&mut m.params[0]);
            assert_eq!(m.to_bytes(), differ);
            let made = Module::from_bytes(&with_table(&m.param_table()));
            assert_eq!(made.map(|_| Vec::new()), differ);
        }
        // the step is the screen's alone, and the smoothing the engine's
        let mut m = sample();
        (m.params[0].step, m.params[0].flags) = (0.5, 0);
        assert!(m.to_bytes().is_ok());
        let mut m = sample();
        (m.size, m.second) = (Size::Unit, Some(m.image.clone()));
        assert!(m.to_bytes().is_ok());
        m.second.as_mut().unwrap().data[13] = 2f32.to_bits();
        assert_eq!(m.to_bytes(), differ);
    }

    #[test]
    // TRLC-LINKS: REQ-SND-972
    fn no_part_comes_twice() {
        let b = sample().to_bytes().unwrap();
        let c = Container::parse(&b).unwrap();
        for tag in c.chunks.iter().map(|c| c.tag).filter(|t| *t != TAG_IMAGE) {
            let mut twice = ContainerBuilder::new(c.kind).flags(c.flags);
            for x in &c.chunks {
                twice.push(x.tag, x.data.to_vec());
            }
            twice.push(tag, c.chunk(&tag).unwrap().to_vec());
            let bad = Err(Error::Invalid("repeated chunk"));
            assert_eq!(Module::from_bytes(&twice.build()), bad, "{tag:?}");
        }
    }

    #[test]
    // TRLC-LINKS: REQ-SND-601, REQ-SND-064
    fn damaged_files_are_refused() {
        let b = sample().to_bytes().unwrap();
        for n in 0..b.len() {
            assert!(Module::from_bytes(&b[..n]).is_err(), "truncated to {n}");
        }
        for n in (0..b.len()).step_by(3) {
            let mut x = b.clone();
            x[n] ^= 0x10;
            // (padding between chunks carries no meaning)
            if let Ok(m) = Module::from_bytes(&x) {
                assert_eq!(m, sample(), "byte {n}");
            }
        }
        type Change = fn(&mut Module);
        let bad: [Change; 15] = [
            |m| m.class = 0,
            |m| m.class = 15,
            |m| m.params.clear(),
            |m| m.params[0].default = 2.0,
            |m| m.params[0].min = f32::NAN,
            |m| m.ui = m.ui.replace("\"p\":0", "\"p\":7"),
            |m| m.meta.set("module", "Not A Name"),
            |m| m.meta.set("version", "1"),
            |m| m.cycles = 0,
            |m| m.presets = m.presets.take().map(|p| p.replace("0.25", "1.25")),
            |m| m.presets = m.presets.take().map(|p| p.replace("Gain", "Vain")),
            |m| m.params[0].flags = PF_INT | PF_IR | PF_MODEL,
            |m| m.params[0].flags = PF_SMOOTH | PF_HOLD,
            |m| m.params[0].flags = PF_INT | PF_IR | PF_HOLD,
            |m| m.params[0].flags = 64,
        ];
        for (k, f) in bad.iter().enumerate() {
            let mut m = sample();
            f(&mut m);
            assert!(m.to_bytes().is_err(), "case {k}");
        }
    }
}
