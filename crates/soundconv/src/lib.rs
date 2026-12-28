// ENGMODEL-OWNER-UNIT: FU-SND-CONV
//! soundconv: converts user content into soundpack containers.
//!
//! - `.nam` (Neural Amp Modeler) and RTNeural/AIDA-X JSON models → `OHSM` ([`nam`], [`rtneural`])
//! - IR WAVs of any rate and bit depth → `OHSI` ([`irconv`], [`wav`], [`dsp`])
//! - items → `OHSP` packs, licence checks, DSP budget estimates ([`budget`])
//!
//! See `docs/formats.md` and `crates/soundconv/README.md`.

pub mod budget;
pub mod cli;
pub mod dsp;
pub mod irconv;
pub mod nam;
pub mod patches;
pub mod rtneural;
pub mod wav;
