// ENGMODEL-OWNER-UNIT: FU-SND-CONV
//! AIDA-X / RTNeural model JSON from outside: import reports errors, never panics.
#![no_main]
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    if let Ok(text) = std::str::from_utf8(data) {
        let _ = soundconv::rtneural::import(text, soundpack::Provenance::default(), 48_000.0);
    }
});
