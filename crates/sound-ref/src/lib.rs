// ENGMODEL-OWNER-UNIT: FU-SND-REF
//! Reference implementations (architecture: docs/architecture.md) (f32, f64 where noted) of the sound blocks of open Helix LT
//! firmware. They are the ground truth the SHARC kernels of `sound-dsp` are compared with in
//! the simulator (`sound-bench`), and they run on a PC for offline rendering.
//!
//! No content is bundled: models and IRs in tests are generated (random initialisation,
//! analytic responses) by this crate.

// Index loops mirror the equations of the cited sources; iterator rewrites would obscure them.
#![allow(clippy::needless_range_loop)]

pub mod act;
pub mod cabs;
pub mod conv;
pub mod di;
pub mod fw;
pub mod fwdrums;
pub mod fx;
pub mod fxpresets;
pub mod nam;
pub mod patch;
pub mod port;
pub mod recip;
pub mod rng;
pub mod synth;
pub mod synthpresets;
pub mod train;
pub mod wavetables;
