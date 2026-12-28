// ENGMODEL-OWNER-UNIT: FU-SND-BENCH
//! sound_ref's RECIPS seed (`act::recips_seed`, used by the WaveNet tanh reference) against
//! the toolchain's shared seed model (`sharc_isa::seed`, which the simulator uses): bit for bit
//! at both ends of every table interval, over several exponents.
use sound_ref::act::recips_seed;

/// The seeds of quotient fraction `frac23` at exponent `e` (table interval `k`) agree.
fn check_seed(e: i32, k: u32, frac23: u32) {
    let q = f32::from_bits(((e + 127) as u32) << 23 | frac23);
    let (se, sf) = sharc_isa::seed::recips(e, u64::from(frac23) << 8).expect("normal seed");
    assert_eq!(sf & 0xff, 0, "a 23-bit seed fraction");
    let want = f32::from_bits(((se + 127) as u32) << 23 | (sf >> 8) as u32);
    assert_eq!(recips_seed(q).to_bits(), want.to_bits(), "q = {q}, k = {k}");
}

/// Both ends and the middle of every table interval at exponent `e`.
fn check_exponent(e: i32) {
    for k in 0u32..128 {
        for frac23 in [k << 16, (k << 16) | 0x7fff, (k << 16) | 0xffff] {
            check_seed(e, k, frac23);
        }
    }
    assert_eq!(
        sharc_isa::seed::RECIPS_FRAC.len(),
        128,
        "table indexed by the 7 fraction MSBs"
    );
}

// TRLC-LINKS: REQ-SND-001
#[test]
fn recips_seed_matches_the_shared_model() {
    for e in -3i32..=5 {
        check_exponent(e);
    }
}
