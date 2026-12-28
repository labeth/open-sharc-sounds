// ENGMODEL-OWNER-UNIT: FU-SND-CONV
//! NAM model JSON from outside (a user's capture): import reports errors, never panics.
#![no_main]
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    if let Ok(text) = std::str::from_utf8(data) {
        let _ = soundconv::nam::import(text, soundpack::Provenance::default());
    }
});
