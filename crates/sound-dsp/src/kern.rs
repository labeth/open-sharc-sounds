// ENGMODEL-OWNER-UNIT: FU-SND-DSP
//! Shared kernel pieces emitted into generated code.

use crate::asm::Asm;
use sound_ref::act::{TANH_C, TANH_WN_C};

/// Constant tables of [`tanh_loop`]: `c` (reloaded every iteration, in load order) and `f`
/// (held in registers).
// TRLC-LINKS: REQ-SND-002, REQ-SND-210
pub fn tanh_tables(a: &mut Asm, c: &str, f: &str) {
    a.floats(
        ".data",
        c,
        &[
            TANH_C[4], TANH_C[7], TANH_C[3], TANH_C[6], TANH_C[1], 1.0, 2.0,
        ],
    );
    a.floats(".data", f, &[TANH_C[2], TANH_C[5], TANH_C[0]]);
}

/// One tanh loop of [`tanh_loop`] / [`tanh_loop_wn`]: `count` pairs (an immediate or a data
/// register), the optional `head` buffer, and the constant tables `c` and `f`.
#[derive(Clone, Copy, Debug)]
pub struct TanhLoop<'a> {
    pub count: &'a str,
    pub head: Option<&'a str>,
    pub c: &'a str,
    pub f: &'a str,
}

/// Emits each instruction of `body` in order.
// TRLC-LINKS: REQ-SND-002, REQ-SND-210
fn emit_all(a: &mut Asm, body: &[&str]) {
    for s in body {
        a.i(s);
    }
}

/// Loop setup shared by both tanh loops: the registers loaded from `f` (`held`), the
/// circular constant table, the head pointer; returns the loop's end label.
// TRLC-LINKS: REQ-SND-002, REQ-SND-210
fn loop_open(a: &mut Asm, l: &TanhLoop, held: &[&str]) -> String {
    a.i(format!("I1 = {}", l.f));
    a.i("L1 = 0");
    a.i("M1 = 1");
    for r in held {
        a.i(format!("{r} = DM(I1, M1)"));
    }
    a.i(format!("B1 = {}", l.c));
    a.i("L1 = 7");
    a.i("M10 = 2");
    if let Some(h) = l.head {
        a.i(format!("I0 = {h}"));
        a.i("L0 = 0");
        a.i("M4 = 2");
    }
    let end = a.fresh("tanh");
    a.i(format!("LCNTR = {}, DO {end} UNTIL LCE", l.count));
    end
}

/// SIMD tanh loop (`sound_ref::act::tanh_dsp`) over `count` pairs (an immediate or a data
/// register): reads pairs through I10, writes through I11 (both set by the caller, M10 = 2 is
/// set here), and with `head` also adds each result pair to the buffer `head` (I0).
///
/// One pair per iteration, 20 instructions: the rational function with both Horner chains
/// interleaved as multiplier/ALU multifunctions (operand groups F0-3 x F4-7, F8-11 +- F12-15,
/// PGR 12-14), the division as RECIPS plus two Newton steps, and the constants that do not fit
/// in registers reloaded through free DM move slots from a circular table (I1, L1 = 7,
/// broadcast). Uses F0-F5, F8-F14, I0, I1, L0, L1, M1, M4, M10; needs MODE1 PEYEN | BDCST1.
// TRLC-LINKS: REQ-SND-002, REQ-SND-210
pub fn tanh_loop(a: &mut Asm, l: &TanhLoop) {
    let end = loop_open(a, l, &["F10", "F11", "F14"]);
    emit_all(
        a,
        &[
            "F12 = PM(I10, M10), F1 = DM(I1, M1)",            // z; p3
            "F0 = CLIP F12 BY F14, F2 = DM(I1, M1)",          // x; q3
            "F4 = F0 * F0, F8 = DM(I1, M1)",                  // x2; p2
            "F12 = F1 * F4, F9 = DM(I1, M1)",                 // p3 x2; q2
            "F13 = F2 * F4, F3 = F8 + F12",                   // q3 x2; P1
            "F12 = F3 * F4, F2 = F9 + F13, F8 = DM(I1, M1)",  // P1 x2; Q1; p0
            "F13 = F2 * F4, F3 = F10 + F12, F9 = DM(I1, M1)", // Q1 x2; P2; 1
            "F12 = F3 * F4, F2 = F11 + F13",                  // P2 x2; Q2
            "F13 = F2 * F4, F5 = F8 + F12",                   // Q2 x2; P
            "F3 = F0 * F5, F2 = F9 + F13, F8 = DM(I1, M1)",   // num = x P; Q; 2
            "F4 = RECIPS F2",                                 // r0
            "F13 = F2 * F4",
            "F1 = F8 - F13",
            "F4 = F1 * F4", // r1
            "F13 = F2 * F4",
        ],
    );
    match l.head {
        Some(_) => {
            emit_all(
                a,
                &[
                    "F1 = F8 - F13, F9 = DM(I0, M5)",
                    "F4 = F1 * F4",
                    "F12 = F3 * F4",
                    "F9 = F9 + F12, PM(I11, M10) = F12",
                ],
            );
            a.label(&end);
            a.i("DM(I0, M4) = F9");
        }
        None => {
            emit_all(a, &["F1 = F8 - F13", "F4 = F1 * F4", "F12 = F3 * F4"]);
            a.label(&end);
            a.i("PM(I11, M10) = F12");
        }
    }
    a.i("L1 = 0");
}

/// Constant tables of [`tanh_loop_wn`]: `c` (reloaded every iteration, in load order) and `f`
/// (held in a register: the clip bound).
// TRLC-LINKS: REQ-SND-002
pub fn tanh_tables_wn(a: &mut Asm, c: &str, f: &str) {
    let k = &TANH_WN_C;
    a.floats(".data", c, &[k[3], k[5], k[2], k[4], k[1], 1.0, 2.0]);
    a.floats(".data", f, &[k[0]]);
}

/// SIMD WaveNet tanh loop (`sound_ref::act::tanh_wn`) over `count` pairs, with the same
/// interface, registers and modes as [`tanh_loop`] (tables from [`tanh_tables_wn`]).
///
/// One pair per iteration, 14 instructions with `head` (13 without): the clipped 2/2 rational
/// function with both Horner chains interleaved as multiplier/ALU multifunctions, RECIPS and
/// one Newton step folded into the result, `y = (2 - q r0) (num r0)`. The seven constants are
/// reloaded through free DM slots from the circular table (I1, L1 = 7, broadcast); only the
/// clip bound stays in a register (F14). The head value is carried in F10.
// TRLC-LINKS: REQ-SND-002
pub fn tanh_loop_wn(a: &mut Asm, l: &TanhLoop) {
    let end = loop_open(a, l, &["F14"]);
    emit_all(
        a,
        &[
            "F12 = PM(I10, M10), F1 = DM(I1, M1)",           // z; p2
            "F0 = CLIP F12 BY F14, F2 = DM(I1, M1)",         // x; q2
            "F4 = F0 * F0, F8 = DM(I1, M1)",                 // x2; p1
            "F12 = F1 * F4, F9 = DM(I1, M1)",                // p2 x2; q1
            "F13 = F2 * F4, F3 = F8 + F12, F8 = DM(I1, M1)", // q2 x2; P1; p0
            "F12 = F3 * F4, F2 = F9 + F13, F9 = DM(I1, M1)", // P1 x2; Q1; 1
            "F13 = F2 * F4, F5 = F8 + F12, F8 = DM(I1, M1)", // Q1 x2; P; 2
            "F3 = F0 * F5, F2 = F9 + F13",                   // num = x P; Q
        ],
    );
    match l.head {
        Some(_) => {
            emit_all(
                a,
                &[
                    "F4 = RECIPS F2, F10 = DM(I0, M5)", // r0; head
                    "F13 = F2 * F4",                    // q r0
                    "F5 = F3 * F4, F1 = F8 - F13",      // num r0; 2 - q r0
                    "F12 = F1 * F5",                    // y
                    "F10 = F10 + F12, PM(I11, M10) = F12",
                ],
            );
            a.label(&end);
            a.i("DM(I0, M4) = F10");
        }
        None => {
            emit_all(
                a,
                &[
                    "F4 = RECIPS F2",
                    "F13 = F2 * F4",
                    "F5 = F3 * F4, F1 = F8 - F13",
                    "F12 = F1 * F5",
                ],
            );
            a.label(&end);
            a.i("PM(I11, M10) = F12");
        }
    }
    a.i("L1 = 0");
}
