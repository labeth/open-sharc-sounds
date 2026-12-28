// ENGMODEL-OWNER-UNIT: FU-SND-CONV
//! WAV files from outside (impulse responses, samples): the reader reports errors, never panics.
#![no_main]
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let _ = soundconv::wav::parse(data);
});
