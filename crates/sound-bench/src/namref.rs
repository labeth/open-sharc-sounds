// ENGMODEL-OWNER-UNIT: FU-SND-BENCH
//! Cross-check of our WaveNet inference (sound_ref::nam) against neural-amp-modeler's own
//! implementation. For every model in models/, `tests/data/nam-ref/<model>.f32` holds NAM's
//! output (little-endian f32) for [`input`], with NAM's zero pre-padding of a receptive field
//! (`pad_start`). That equals our `warm_state` followed by `process`. The files are written by
//! `crates/sound-bench/gpu/nam_reference.py` (provenance: tests/data/nam-ref/README.md).

use sound_ref::di::{performance, Instrument};

/// Samples in the cross-check clip.
pub const LEN: usize = 4096;

/// The cross-check clip: 4096 samples of generated DI from 0.5 s into a 1 s performance
/// (seed 3), where notes are sounding.
// TRLC-LINKS: REQ-SND-002
pub fn input(inst: Instrument) -> Vec<f32> {
    performance(inst, 1.0, 3)[24000..24000 + LEN].to_vec()
}

/// The instrument a factory model is played with (bass models get bass DI).
// TRLC-LINKS: REQ-SND-002
pub fn instrument(model: &str) -> Instrument {
    if model.starts_with("bass") {
        Instrument::Bass
    } else {
        Instrument::Guitar
    }
}
