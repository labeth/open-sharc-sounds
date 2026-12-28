// ENGMODEL-OWNER-UNIT: FU-SND-BENCH
//! Runs the `sound-dsp` kernels in the simulated ADSP-21469 (`sharc` crate of
//! open-helixlt-sim), checks their output against `sound-ref` and reports cycles per sample,
//! memory and the share of one DSP at 48 kHz.

pub mod budget;
pub mod namref;
pub mod periph;
pub mod sim;
