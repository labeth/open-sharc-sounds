// ENGMODEL-OWNER-UNIT: FU-SND-PACK
//! On-unit content formats of open-helixlt-sounds.
//!
//! Seven file kinds share one chunked container ([`container`]); an eighth, the
//! patch, is the host firmware's preset file `OHPR` ([`ohpr`]):
//!
//! | kind | magic | module | content |
//! |---|---|---|---|
//! | neural model | `OHSM` | [`model`] | architecture descriptor, tensor table, weights (f32 or quantised) |
//! | impulse response | `OHSI` | [`ir`] | 48 kHz samples, length, normalisation, phase |
//! | pack | `OHSP` | [`pack`] | manifest + complete model/IR/kit containers as items |
//! | drum kit | `OHSK` | [`kit`] | one-shot samples with MIDI notes + the engine block's preset |
//! | wavetable set | `OHSW` | [`wavetable`] | band-limited frames × mip levels in the engine synth's layout |
//! | block preset bank | `OHSB` | [`presetbank`] | named parameter sets for one engine block type |
//! | sound module (pack item kind 8) | `OHSX` | [`module`] | relocatable DSP image, parameters, user interface |
//! | patch (pack item kind 7) | `OHPR` | [`ohpr`] | a complete chain: blocks, synth, drums, mixer |
//!
//! Every item carries licence and provenance metadata ([`licence`]). The normative description
//! is `docs/formats.md`; this crate is its reference implementation.
//!
//! The crate is `no_std` + `alloc` so the host firmware can use the same readers; all reads are
//! bounds-checked and never panic on malformed input.

#![no_std]

extern crate alloc;
#[cfg(feature = "std")]
extern crate std;

pub mod bytes;
pub mod container;
pub mod crc32;
pub mod dspx;
pub mod ir;
pub mod json;
pub mod kit;
pub mod licence;
pub mod limits;
pub mod meta;
pub mod model;
pub mod module;
pub mod ohpr;
pub mod pack;
pub mod presetbank;
pub mod sha256;
pub mod wavetable;

pub use container::{Chunk, Container, ContainerBuilder, Kind};
pub use ir::Ir;
pub use kit::Kit;
pub use licence::Provenance;
pub use model::Model;
pub use module::Module;
pub use pack::Pack;
pub use presetbank::PresetBank;
pub use wavetable::Wavetable;

use core::fmt;

/// Errors from parsing or validating a container. Every reader returns these instead of
/// panicking, so a corrupt file on the unit is reported, never executed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// The input ended before a structure was complete.
    Truncated,
    /// Magic is not one of ours, or not the expected kind.
    BadMagic,
    /// Major format version not supported by this reader.
    UnsupportedVersion { major: u16, minor: u16 },
    /// A CRC-32 or SHA-256 did not match.
    Checksum(&'static str),
    /// A chunk's data does not match its checksum.
    ChunkChecksum([u8; 4]),
    /// A required chunk is absent.
    MissingChunk([u8; 4]),
    /// A field has a value outside its documented range.
    Invalid(&'static str),
    /// A string is not valid UTF-8.
    Utf8,
}

impl Error {
    /// The message of an error that carries no detail.
    // TRLC-LINKS: REQ-SND-315
    fn plain(&self) -> &'static str {
        match self {
            Error::Truncated => "truncated data",
            Error::BadMagic => "bad magic",
            _ => "invalid UTF-8",
        }
    }
}

/// A chunk's tag as text.
// TRLC-LINKS: REQ-SND-315
fn tag(t: &[u8; 4]) -> &str {
    core::str::from_utf8(t).unwrap_or("????")
}

impl fmt::Display for Error {
    // TRLC-LINKS: REQ-SND-315
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::UnsupportedVersion { major, minor } => {
                write!(f, "unsupported format version {major}.{minor}")
            }
            Error::Checksum(what) => write!(f, "checksum mismatch: {what}"),
            Error::ChunkChecksum(t) => write!(f, "checksum mismatch: chunk {}", tag(t)),
            Error::MissingChunk(t) => write!(f, "missing chunk {}", tag(t)),
            Error::Invalid(what) => write!(f, "invalid field: {what}"),
            Error::Truncated | Error::BadMagic | Error::Utf8 => f.write_str(self.plain()),
        }
    }
}

#[cfg(feature = "std")]
impl std::error::Error for Error {}

pub type Result<T> = core::result::Result<T, Error>;
