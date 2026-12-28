// ENGMODEL-OWNER-UNIT: FU-SND-DSP
//! SHARC (ADSP-2146x) implementations of the sound blocks: hand-written assembly under `asm/`,
//! C under `c/`, and generators that emit model-specific assembly (NAM WaveNet). Everything is
//! exposed as source text; `sound-bench` assembles, links and runs it in the simulator.
//!
//! Register conventions follow the `sharc-cc` ABI (open-sharc-toolchain `docs/abi.md`); the
//! macros in `asm/abi.inc` save every callee-saved register so kernels may use all of them.

pub mod asm;
pub mod blocks;
pub mod conv;
pub mod drm;
pub mod fir;
pub mod gru;
pub mod kern;
pub mod lstm;
mod mac;
pub mod plate;
mod rnn;
pub mod synth;
pub mod wavenet;
pub mod wload;
