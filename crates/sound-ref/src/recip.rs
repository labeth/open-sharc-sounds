// ENGMODEL-OWNER-UNIT: FU-SND-REF
//! Divisions that DSP kernels compute as RECIPS (`Fn = RECIPS Fx`, PGR 11-41: a seed of 8-bit
//! accuracy) plus two Newton steps (the firmware engine's envelope filter `fwenv`, the VA bank's
//! filter design `synth::va`).
//!
//! [`div`] is exact division, which those kernels match to about one ulp whatever the seed. To
//! check that the hardware's unpublished seed table cannot matter, a test can make [`div`]
//! evaluate the kernel's sequence with a chosen seed error ([`with_seed_error`],
//! tests/recips_seed.rs).

use std::cell::RefCell;

type SeedErr = Box<dyn FnMut() -> f64>;

thread_local! {
    static SEED_ERR: RefCell<Option<SeedErr>> = const { RefCell::new(None) };
}

/// The kernels' sequence for a / b: r0 = RECIPS b, then r <- r (2 - b r) twice, then a r, in
/// f32, with the seed r0 = (1 / b)(1 + e).
// TRLC-LINKS: REQ-SND-101, REQ-SND-102
pub fn div_newton2(a: f32, b: f32, e: f64) -> f32 {
    let mut r = ((1.0 + e) / f64::from(b)) as f32;
    for _ in 0..2 {
        r *= 2.0 - b * r;
    }
    a * r
}

/// a / b: exact, or the kernels' sequence with the seed error set by [`with_seed_error`].
// TRLC-LINKS: REQ-SND-101
pub fn div(a: f32, b: f32) -> f32 {
    SEED_ERR.with(|s| match s.borrow_mut().as_mut() {
        None => a / b,
        Some(f) => div_newton2(a, b, f()),
    })
}

/// Runs `body` with every [`div`] on this thread evaluated with a seed of relative error
/// `err()` (called once per division).
// TRLC-LINKS: REQ-SND-102
pub fn with_seed_error<T>(err: impl FnMut() -> f64 + 'static, body: impl FnOnce() -> T) -> T {
    SEED_ERR.with(|s| *s.borrow_mut() = Some(Box::new(err)));
    let r = body();
    SEED_ERR.with(|s| *s.borrow_mut() = None);
    r
}
