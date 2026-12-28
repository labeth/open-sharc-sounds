// ENGMODEL-OWNER-UNIT: FU-SND-PACK
//! Pack container, kind `OHSP` (docs/formats.md §6): one file holding a manifest and complete
//! model/IR containers, so a pack can be dropped onto the unit (USB drive mode) or the editor
//! as a single file.
//!
//! Chunks, in order: `PKHD` pack header, `MANI` manifest, optional `LICN` (pack-level notes),
//! then one `ITEM` chunk per manifest entry, in manifest order. Each item is a complete
//! `OHSM`/`OHSI` container (extractable as a file as is). The manifest carries each item's
//! SHA-256; an item's identifier is the first 16 bytes of it, as 32 lowercase hex digits.

use crate::bytes::{Reader, Writer};
use crate::container::{Container, ContainerBuilder, Kind, FLAG_NOT_FOR_REDISTRIBUTION};
use crate::licence::{self, Provenance};
use crate::sha256::{hex, sha256};
use crate::{Error, Ir, Model, Result};
use alloc::string::String;
use alloc::vec::Vec;

pub const TAG_HEADER: [u8; 4] = *b"PKHD";
pub const TAG_MANIFEST: [u8; 4] = *b"MANI";
pub const TAG_ITEM: [u8; 4] = *b"ITEM";
pub const MAX_ITEMS: u32 = 1024;

/// Manifest entry flag: the item may be redistributed.
pub const ENTRY_REDISTRIBUTABLE: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PackHeader {
    pub name: String,
    /// Version of the pack's content, chosen by its author (semantic versioning recommended).
    pub version: String,
    pub author: String,
    pub description: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub kind: Kind,
    pub size: u32,
    pub flags: u32,
    pub sha256: [u8; 32],
    /// Display name.
    pub name: String,
    /// Library category, e.g. `amp`, `pedal`, `cab`; free text.
    pub category: String,
    /// Comma-separated tags.
    pub tags: String,
}

impl Entry {
    /// 32 hex digits: the first 16 bytes of the item's SHA-256.
    // TRLC-LINKS: REQ-SND-309
    pub fn id(&self) -> String {
        hex(&self.sha256[..16])
    }
    // TRLC-LINKS: REQ-SND-307
    pub fn redistributable(&self) -> bool {
        self.flags & ENTRY_REDISTRIBUTABLE != 0
    }
}

/// A parsed, fully verified pack (items borrowed from the input).
#[derive(Debug, Clone)]
pub struct Pack<'a> {
    pub header: PackHeader,
    pub entries: Vec<Entry>,
    pub items: Vec<&'a [u8]>,
    pub notes: Option<Provenance>,
    pub not_for_redistribution: bool,
}

/// Parse and check one item; returns its redistributable flag.
// TRLC-LINKS: REQ-SND-307
fn check_item(kind: Kind, bytes: &[u8]) -> Result<bool> {
    if kind == Kind::Patch {
        // a patch holds no content of its own, only references; the pack's licence covers it
        crate::ohpr::Patch::decode(bytes)?;
        return Ok(true);
    }
    let c = Container::parse(bytes)?;
    if c.kind != kind || c.bytes.len() != bytes.len() {
        return Err(Error::Invalid("pack item"));
    }
    Ok(item_provenance(&c)?.redistributable)
}

/// Read a content item container in full; its provenance.
// TRLC-LINKS: REQ-SND-307
fn item_provenance(c: &Container<'_>) -> Result<Provenance> {
    match c.kind {
        Kind::Model => Ok(Model::from_container(c)?.provenance),
        Kind::Ir => Ok(Ir::from_container(c)?.provenance),
        Kind::Kit => Ok(crate::kit::Kit::from_container(c)?.provenance),
        Kind::Wavetable => Ok(crate::wavetable::Wavetable::from_container(c)?.provenance),
        Kind::PresetBank => Ok(crate::presetbank::PresetBank::from_container(c)?.provenance),
        Kind::Module => Ok(crate::module::Module::from_bytes(c.bytes)?.provenance),
        Kind::Pack | Kind::Patch => Err(Error::Invalid("pack item kind")),
    }
}

// TRLC-LINKS: REQ-SND-307
fn read_header(bytes: &[u8]) -> Result<PackHeader> {
    let mut r = Reader::new(bytes);
    Ok(PackHeader {
        name: r.string()?,
        version: r.string()?,
        author: r.string()?,
        description: r.string()?,
    })
}

/// One manifest entry.
// TRLC-LINKS: REQ-SND-307
fn read_entry(m: &mut Reader<'_>) -> Result<Entry> {
    let kind = Kind::item(m.u32()?).ok_or(Error::Invalid("item kind"))?;
    let size = m.u32()?;
    let flags = m.u32()?;
    if flags & !ENTRY_REDISTRIBUTABLE != 0 {
        return Err(Error::Invalid("entry flags"));
    }
    let _res = m.u32()?;
    let sha = m.array::<32>()?;
    Ok(Entry {
        kind,
        size,
        flags,
        sha256: sha,
        name: m.string()?,
        category: m.string()?,
        tags: m.string()?,
    })
}

// TRLC-LINKS: REQ-SND-307
fn read_manifest(bytes: &[u8]) -> Result<Vec<Entry>> {
    let mut m = Reader::new(bytes);
    let n = m.count(MAX_ITEMS, "item count")?;
    let mut entries = Vec::with_capacity(n);
    for _ in 0..n {
        entries.push(read_entry(&mut m)?);
    }
    Ok(entries)
}

/// Check one item against its manifest entry; returns its redistributable flag.
// TRLC-LINKS: REQ-SND-307
// ENGMODEL-LINKS: TR-SND-PACK-LOAD-ITEM-OK, EVT-SND-PACK-ITEM-VALID
fn verify_item(e: &Entry, it: &[u8]) -> Result<bool> {
    if it.len() != e.size as usize {
        return Err(Error::Invalid("item size"));
    }
    if sha256(it) != e.sha256 {
        return Err(Error::Checksum("item SHA-256"));
    }
    let redist = check_item(e.kind, it)?;
    if redist != e.redistributable() {
        return Err(Error::Invalid("entry redistribution flag"));
    }
    Ok(redist)
}

impl<'a> Pack<'a> {
    /// Parse and verify: container checksums, every item's SHA-256, size and kind, and every
    /// item's own container and licence.
    // TRLC-LINKS: REQ-SND-307
    // ENGMODEL-LINKS: SM-SND-PACK-LOAD, FLOW-SND-PACK-LOAD, DO-SND-PACK, STATE-SND-PACK-LOAD-CONTAINER-VALID, TR-SND-PACK-LOAD-MANIFEST-OK, TR-SND-PACK-LOAD-MANIFEST-BAD, EVT-SND-PACK-MANIFEST-VALID, STATE-SND-PACK-LOAD-ITEMS, TR-SND-PACK-LOAD-FLAG-OK, TR-SND-PACK-LOAD-ITEMS-BAD, EVT-SND-PACK-FLAG-AGREES, STATE-SND-PACK-LOAD-ACCEPTED, STATE-SND-PACK-LOAD-REJECTED
    pub fn parse(data: &'a [u8]) -> Result<Self> {
        let c = Container::parse_kind(data, Kind::Pack)?;
        let header = read_header(c.require(&TAG_HEADER)?)?;
        let entries = read_manifest(c.require(&TAG_MANIFEST)?)?;
        let items: Vec<&[u8]> = c.chunks_with(&TAG_ITEM).map(|ch| ch.data).collect();
        if items.len() != entries.len() {
            return Err(Error::Invalid("item count does not match manifest"));
        }
        let mut all_redist = true;
        for (e, it) in entries.iter().zip(&items) {
            all_redist &= verify_item(e, it)?;
        }
        let nfr = c.flags & FLAG_NOT_FOR_REDISTRIBUTION != 0;
        if nfr == all_redist {
            return Err(Error::Invalid("pack redistribution flag"));
        }
        let notes = c.chunk(&licence::TAG).map(Provenance::decode).transpose()?;
        Ok(Pack {
            header,
            entries,
            items,
            notes,
            not_for_redistribution: nfr,
        })
    }
}

/// What the pack index shows of an added item: its name, category and comma-separated tags.
#[derive(Debug, Clone, Copy)]
pub struct ItemMeta<'a> {
    pub name: &'a str,
    pub category: &'a str,
    pub tags: &'a str,
}

/// Builds a pack; every added item is parsed and checked first.
#[derive(Debug, Clone, Default)]
pub struct PackBuilder {
    pub header: PackHeader,
    pub notes: Option<Provenance>,
    entries: Vec<(Entry, Vec<u8>)>,
}

impl PackBuilder {
    // TRLC-LINKS: REQ-SND-308
    // ENGMODEL-LINKS: SM-SND-PACK-BUILD, STATE-SND-PACK-BUILD-OPEN
    pub fn new(header: PackHeader) -> Self {
        PackBuilder {
            header,
            notes: None,
            entries: Vec::new(),
        }
    }

    /// Add an item: a model, IR, kit, wavetable set or preset bank container, or a patch
    /// (OHPR file), listed as `meta` says. Returns the item id.
    // TRLC-LINKS: REQ-SND-308, REQ-SND-309
    // ENGMODEL-LINKS: TR-SND-PACK-BUILD-ADD-REDIST, TR-SND-PACK-BUILD-ADD-NFR, TR-SND-PACK-BUILD-FULL-REDIST, TR-SND-PACK-BUILD-FULL-NFR, TR-SND-PACK-BUILD-REFUSE-DUP, EVT-SND-PACK-ITEM-REDIST, EVT-SND-PACK-ITEM-NFR, EVT-SND-PACK-ITEM-DUP
    pub fn add(&mut self, bytes: Vec<u8>, meta: ItemMeta<'_>) -> Result<String> {
        let ItemMeta {
            name,
            category,
            tags,
        } = meta;
        let kind = if bytes.starts_with(&crate::ohpr::MAGIC) {
            Kind::Patch
        } else {
            Container::parse(&bytes)?.kind
        };
        let redist = check_item(kind, &bytes)?;
        if self.entries.len() as u32 >= MAX_ITEMS {
            return Err(Error::Invalid("item count"));
        }
        let e = Entry {
            kind,
            size: bytes.len() as u32,
            flags: if redist { ENTRY_REDISTRIBUTABLE } else { 0 },
            sha256: sha256(&bytes),
            name: name.into(),
            category: category.into(),
            tags: tags.into(),
        };
        if self.entries.iter().any(|(x, _)| x.sha256 == e.sha256) {
            return Err(Error::Invalid("duplicate item"));
        }
        let id = e.id();
        self.entries.push((e, bytes));
        Ok(id)
    }

    // TRLC-LINKS: REQ-SND-308
    pub fn entries(&self) -> impl Iterator<Item = &Entry> {
        self.entries.iter().map(|(e, _)| e)
    }

    // TRLC-LINKS: REQ-SND-308
    // ENGMODEL-LINKS: TR-SND-PACK-BUILD-BUILD, STATE-SND-PACK-BUILD-BUILT, DO-SND-PACK
    pub fn build(self) -> Vec<u8> {
        let mut h = Writer::new();
        h.string(&self.header.name);
        h.string(&self.header.version);
        h.string(&self.header.author);
        h.string(&self.header.description);
        let mut m = Writer::new();
        m.u32(self.entries.len() as u32);
        let mut all_redist = true;
        for (e, _) in &self.entries {
            m.u32(e.kind.code());
            m.u32(e.size);
            m.u32(e.flags);
            m.u32(0);
            m.bytes(&e.sha256);
            m.string(&e.name);
            m.string(&e.category);
            m.string(&e.tags);
            all_redist &= e.redistributable();
        }
        let mut b = ContainerBuilder::new(Kind::Pack)
            .flags(if all_redist {
                0
            } else {
                FLAG_NOT_FOR_REDISTRIBUTION
            })
            .chunk(TAG_HEADER, h.into_inner())
            .chunk(TAG_MANIFEST, m.into_inner());
        if let Some(n) = &self.notes {
            b.push(licence::TAG, n.encode());
        }
        for (_, bytes) in self.entries {
            b.push(TAG_ITEM, bytes);
        }
        b.build()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ir::IrHeader;
    use crate::meta::Meta;
    use crate::model::tests::{prng_weights, small_wavenet, test_provenance};
    use crate::model::{ModelHeader, ModelInfo};
    use alloc::vec;

    fn model_bytes(p: Provenance) -> Vec<u8> {
        let a = small_wavenet();
        let w = prng_weights(&a.expected_tensors(), 3);
        Model::from_f32(
            ModelInfo {
                header: ModelHeader::default(),
                meta: Meta::new(),
                provenance: p,
            },
            a,
            w,
        )
        .unwrap()
        .to_bytes()
        .unwrap()
    }
    fn ir_bytes() -> Vec<u8> {
        Ir {
            header: IrHeader::default(),
            channels: vec![vec![1.0, 0.5, 0.25, 0.125]],
            meta: Meta::new(),
            provenance: test_provenance(),
        }
        .to_bytes()
        .unwrap()
    }

    /// The pack's items are the model and the IR, each readable on its own.
    fn check_items_read(p: &Pack<'_>) {
        assert!(Model::from_bytes(p.items[0]).is_ok());
        assert!(Ir::from_bytes(p.items[1]).is_ok());
    }

    /// The index entry of the test IR.
    const IR_CAB: ItemMeta<'static> = ItemMeta {
        name: "IR",
        category: "cab",
        tags: "",
    };

    // TRLC-LINKS: REQ-SND-307, REQ-SND-308, REQ-SND-309
    #[test]
    fn build_parse_verify() {
        let mut b = PackBuilder::new(PackHeader {
            name: "Test pack".into(),
            version: "1.0.0".into(),
            ..Default::default()
        });
        let id = b
            .add(
                model_bytes(test_provenance()),
                ItemMeta {
                    name: "Model",
                    category: "amp",
                    tags: "a,b",
                },
            )
            .unwrap();
        assert_eq!(id.len(), 32);
        b.add(ir_bytes(), IR_CAB).unwrap();
        assert!(b
            .add(
                ir_bytes(),
                ItemMeta {
                    name: "IR again",
                    ..IR_CAB
                }
            )
            .is_err());
        let bytes = b.build();
        let p = Pack::parse(&bytes).unwrap();
        assert_eq!(p.entries.len(), 2);
        assert_eq!(p.entries[0].id(), id);
        assert!(!p.not_for_redistribution);
        check_items_read(&p);

        // Swap an item's content for another valid container: the SHA-256 catches it, even
        // though all CRCs are recomputed.
        let mut b2 = PackBuilder::new(PackHeader::default());
        b2.add(ir_bytes(), IR_CAB).unwrap();
        let good = b2.build();
        let parsed = Pack::parse(&good).unwrap();
        let mut e = parsed.entries[0].clone();
        e.sha256[0] ^= 1;
        let mut b3 = PackBuilder::new(PackHeader::default());
        b3.entries.push((e, ir_bytes()));
        let bad = b3.build();
        assert_eq!(
            Pack::parse(&bad).unwrap_err(),
            Error::Checksum("item SHA-256")
        );
    }

    // TRLC-LINKS: REQ-SND-303, REQ-SND-308
    #[test]
    fn personal_use_marks_pack() {
        let mut b = PackBuilder::new(PackHeader::default());
        b.add(
            model_bytes(Provenance {
                personal_use: true,
                ..Default::default()
            }),
            ItemMeta {
                name: "Mine",
                category: "amp",
                tags: "",
            },
        )
        .unwrap();
        b.add(ir_bytes(), IR_CAB).unwrap();
        let p_bytes = b.build();
        let p = Pack::parse(&p_bytes).unwrap();
        assert!(p.not_for_redistribution);
        assert!(!p.entries[0].redistributable());
        assert!(p.entries[1].redistributable());
    }
}
