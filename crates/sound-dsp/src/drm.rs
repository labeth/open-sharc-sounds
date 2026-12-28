// ENGMODEL-OWNER-UNIT: FU-SND-DSP
//! Software-pipelined replacements for the firmware's drum kernels (open-helixlt-firmware
//! dsp/lib/drm_kern.h): the same argument blocks, the same floating-point operations in the
//! same order per sample (bit-exact with drm_kern.s), fewer instructions per sample through
//! multiplier/ALU multifunctions and parallel moves (PGR ch. 12 multifunction operand groups:
//! multiplier F0-3 x F4-7, ALU F8-11 +- F12-15). Entry points `_dkf_<kernel>`; `drm_fast_asm(p)`
//! with prefix "dk" gives drop-in names.
//!
//! The loops read at most the elements the reference reads, store each output once, and
//! handle n = 0. dk_squares requires scale >= 0 (as every caller uses). dk_zero is not
//! replaced (one store per sample already).

use crate::asm::Asm;

/// A pipelined loop of [`Pipe::emit`]: labels from `tag`, the count in the integer register
/// `c` (n on entry; a register the body does not use as Fn), or, with `m`, kept in the M
/// register `m` across the bodies (for kernels whose bodies use every data register; `c` is
/// reloaded from `m` for each check).
#[derive(Clone, Copy)]
struct Pipe<'a> {
    tag: &'a str,
    c: &'a str,
    m: Option<&'a str>,
}

/// A loop body `body(a, store_prev, load_next)`.
type Body = dyn Fn(&mut Asm, bool, bool);

/// Emits the instructions of `t` with the label `lp` before the last one (a hardware loop
/// ending there).
// TRLC-LINKS: REQ-SND-202
fn loop_text(a: &mut Asm, lp: &str, t: &Asm) {
    let lines: Vec<&str> = t.text.lines().collect();
    let (last, head) = lines.split_last().unwrap();
    for l in head {
        a.raw(l);
    }
    a.label(lp);
    a.raw(last);
}

impl Pipe<'_> {
    // TRLC-LINKS: REQ-SND-202
    fn new<'a>(tag: &'a str, c: &'a str) -> Pipe<'a> {
        Pipe { tag, c, m: None }
    }

    /// Decrements the count, setting the flags.
    // TRLC-LINKS: REQ-SND-202
    fn dec(self, a: &mut Asm) {
        let c = self.c;
        if let Some(m) = self.m {
            a.i(format!("{c} = {m}"));
        }
        a.i(format!("{c} = {c} - 1"));
        if let Some(m) = self.m {
            a.i(format!("{m} = {c}"));
            a.i(format!("{c} = PASS {c}"));
        }
    }

    /// Emits `n` iterations of a software-pipelined body: first without the pending store,
    /// last without the look-ahead loads.
    // TRLC-LINKS: REQ-SND-202
    fn emit(self, a: &mut Asm, body: &Body) {
        let tag = self.tag;
        let one = a.fresh(&format!("{tag}1"));
        let fin = a.fresh(&format!("{tag}f"));
        let lp = a.fresh(&format!("{tag}l"));
        self.dec(a);
        a.i(format!("IF EQ JUMP {one}"));
        body(a, false, true);
        self.dec(a);
        a.i(format!("IF EQ JUMP {lp}_last"));
        a.i(format!("LCNTR = {}, DO {lp} UNTIL LCE", self.c));
        let mut t = Asm::new();
        body(&mut t, true, true);
        loop_text(a, &lp, &t);
        a.label(&format!("{lp}_last"));
        body(a, true, false);
        a.i(format!("JUMP {fin}"));
        a.label(&one);
        body(a, false, false);
        a.label(&fin);
        a.i("NOP");
    }
}

/// Pushes the callee-saved registers a kernel uses (sharc-cc ABI: R0-R2, R4, R8, R12, I4, I12,
/// I13, M4, M12 are scratch); `leave` restores them and returns like ENTER/LEAVE do. A DAG1
/// register is never the data of an access through I7/I6 (same DAG, PGR 6-15, 9-13): it moves
/// through R2, free on entry and exit.
// TRLC-LINKS: REQ-SND-202, REQ-SND-204
fn save(a: &mut Asm, regs: &[&str]) {
    for r in regs {
        if dag1(r) {
            a.i(format!("R2 = {r}"));
            a.i("DM(I7, M7) = R2");
        } else {
            a.i(format!("DM(I7, M7) = {r}"));
        }
    }
}

/// I0-I7, M0-M7, L0-L7, B0-B7.
// TRLC-LINKS: REQ-SND-202, REQ-SND-204
fn dag1(r: &str) -> bool {
    let (k, n) = r.split_at(1);
    "IMLB".contains(k) && n.parse::<u32>().is_ok_and(|n| n < 8)
}

// TRLC-LINKS: REQ-SND-202, REQ-SND-204
fn leave(a: &mut Asm, regs: &[&str]) {
    // the return address first: no DAG register load stall at the JUMP (PGR 4-114)
    a.i("I12 = DM(-1, I6)");
    for (k, r) in regs.iter().enumerate() {
        let off = -2 - k as i32;
        if dag1(r) {
            a.i(format!("R2 = DM({off}, I6)"));
            a.i(format!("{r} = R2"));
        } else {
            a.i(format!("{r} = DM({off}, I6)"));
        }
    }
    a.i("JUMP (M14, I12) (DB)");
    a.i("NOP");
    a.i("RFRAME");
}

// TRLC-LINKS: REQ-SND-202
fn guard(a: &mut Asm, c: &str, done: &str) {
    a.i(format!("{c} = PASS {c}"));
    a.i(format!("IF EQ JUMP {done}"));
}

/// The fast drum kernels with entry names `_<prefix>_osc` etc. ("dkf" for the bench, "dk" as
/// a drop-in).
// TRLC-LINKS: REQ-SND-202
// ENGMODEL-LINKS: IF-SND-DSP-DRUM-KERNELS, FLOW-SND-DSP-BLOCK-PROCESS, DO-SND-DSP-DRUM-ARGS
pub fn drm_fast_asm(prefix: &str) -> String {
    let mut a = Asm::new();
    a.i(".section .text");
    bq(&mut a, prefix);
    envmix(&mut a, prefix);
    pan(&mut a, prefix);
    squares(&mut a, prefix);
    noise(&mut a, prefix);
    osc(&mut a, prefix);
    a.text
}

/// The entry label `_<prefix>_<name>`.
// TRLC-LINKS: REQ-SND-202
// ENGMODEL-LINKS: IF-SND-DSP-DRUM-KERNELS, DO-SND-DSP-DRUM-ARGS
fn entry(a: &mut Asm, prefix: &str, name: &str) {
    a.i(format!(".global _{prefix}_{name}"));
    a.label(&format!("_{prefix}_{name}"));
}

const BQ: [&str; 9] = ["R3", "R5", "R6", "R9", "R10", "R11", "R13", "R14", "R15"];

/// bq {f, x, y, n}; f = {b0, b1, b2, a1, a2, z1, z2}: 5 instructions per sample.
/// F0 b0, F2 b1, F3 b2 | F4 x, F5 a1, F6 a2 | F12 z1, F15 z2; F10 - F14 is z2 pending.
// TRLC-LINKS: REQ-SND-202, REQ-SND-204
fn bq(a: &mut Asm, prefix: &str) {
    entry(a, prefix, "bq");
    save(a, &BQ);
    a.i("I13 = R4");
    a.i("I4 = PM(1, I13)");
    // I12, I13 (DAG2) are not loaded through I13: through R2 (PGR 6-15)
    a.i("R2 = PM(2, I13)");
    a.i("I12 = R2");
    a.i("R11 = PM(3, I13)");
    a.i("R2 = PM(0, I13)");
    a.i("I13 = R2");
    let done = a.fresh("bqd");
    guard(a, "R11", &done);
    a.i("F0 = PM(0, I13)");
    a.i("F2 = PM(1, I13)");
    a.i("F3 = PM(2, I13)");
    a.i("F5 = PM(3, I13)");
    a.i("F6 = PM(4, I13)");
    a.i("F12 = PM(5, I13)");
    a.i("F10 = PM(6, I13)");
    a.i("R14 = 0");
    a.i("F4 = DM(I4, M6)");
    let one = a.fresh("bq1");
    let lp = a.fresh("bql");
    a.i("R11 = R11 - 1");
    a.i(format!("IF EQ JUMP {one}"));
    a.i(format!("LCNTR = R11, DO {lp} UNTIL LCE"));
    let mut t = Asm::new();
    bq_body(&mut t, true);
    loop_text(a, &lp, &t);
    a.label(&one);
    bq_body(a, false);
    a.i("F15 = F10 - F14");
    a.i("PM(5, I13) = F12");
    a.i("PM(6, I13) = F15");
    a.label(&done);
    leave(a, &BQ);
}

// TRLC-LINKS: REQ-SND-202
fn bq_body(a: &mut Asm, load: bool) {
    a.i("F8 = F0 * F4, F15 = F10 - F14");
    a.i("F9 = F2 * F4, F1 = F8 + F12");
    a.i("F13 = F1 * F5, PM(I12, M14) = F1");
    a.i("F14 = F1 * F6, F9 = F9 - F13");
    if load {
        a.i("F10 = F3 * F4, F12 = F9 + F15, F4 = DM(I4, M6)");
    } else {
        a.i("F10 = F3 * F4, F12 = F9 + F15");
    }
}

const EM: [&str; 4] = ["R3", "R5", "R9", "I5"];

/// envmix {src, out, n, env, dec, gain}: 3 instructions per sample.
/// F0 src, F3 dec | F4 env, F5 gain | F8 out, F12 s; F9 result pending.
// TRLC-LINKS: REQ-SND-202, REQ-SND-204
fn envmix(a: &mut Asm, prefix: &str) {
    entry(a, prefix, "envmix");
    save(a, &EM);
    a.i("I13 = R4");
    a.i("R2 = PM(0, I13)"); // I12 through R2 (not through its own DAG, PGR 6-15)
    a.i("I12 = R2");
    a.i("I4 = PM(1, I13)");
    a.i("I5 = I4");
    a.i("R2 = PM(2, I13)");
    a.i("F4 = PM(3, I13)");
    a.i("F3 = PM(4, I13)");
    a.i("F5 = PM(5, I13)");
    let done = a.fresh("emd");
    guard(a, "R2", &done);
    a.i("F0 = PM(I12, M14)");
    a.i("F8 = DM(I4, M6)");
    Pipe::new("em", "R2").emit(a, &envmix_body);
    a.i("DM(I5, M6) = F9");
    a.i("PM(3, I13) = F4");
    a.label(&done);
    leave(a, &EM);
}

// TRLC-LINKS: REQ-SND-202
fn envmix_body(a: &mut Asm, st: bool, ld: bool) {
    match (st, ld) {
        (true, true) => a.i("F1 = F0 * F4, DM(I5, M6) = F9, F0 = PM(I12, M14)"),
        (true, false) => a.i("F1 = F0 * F4, DM(I5, M6) = F9"),
        (false, true) => a.i("F1 = F0 * F4, F0 = PM(I12, M14)"),
        (false, false) => a.i("F1 = F0 * F4"),
    }
    a.i("F12 = F1 * F5");
    if ld {
        a.i("F4 = F3 * F4, F9 = F8 + F12, F8 = DM(I4, M6)");
    } else {
        a.i("F4 = F3 * F4, F9 = F8 + F12");
    }
}

const PN: [&str; 7] = ["R5", "R9", "R10", "R11", "R13", "I0", "I5"];

/// pan {src, L, R, n, gl, gr}: 3 instructions per sample.
/// F0 src | F4 gl, F5 gr | F8 L, F9 R, F12 / F13 products; F10 / F11 results pending.
// TRLC-LINKS: REQ-SND-202, REQ-SND-204
fn pan(a: &mut Asm, prefix: &str) {
    entry(a, prefix, "pan");
    save(a, &PN);
    a.i("I4 = R4");
    // I0, I5 through R1 (not through I4, their own DAG, PGR 6-15)
    a.i("R1 = DM(0, I4)");
    a.i("I0 = R1");
    a.i("I12 = DM(2, I4)");
    a.i("I13 = I12");
    a.i("R2 = DM(3, I4)");
    a.i("F5 = DM(5, I4)");
    a.i("R1 = DM(1, I4)");
    a.i("I5 = R1");
    a.i("F4 = DM(4, I4)");
    a.i("I4 = I5");
    let done = a.fresh("pnd");
    guard(a, "R2", &done);
    a.i("F0 = DM(I0, M6)");
    a.i("F8 = DM(I4, M6), F9 = PM(I12, M14)");
    Pipe::new("pn", "R2").emit(a, &pan_body);
    a.i("DM(I5, M6) = F10");
    a.i("PM(I13, M14) = F11");
    a.label(&done);
    leave(a, &PN);
}

// TRLC-LINKS: REQ-SND-202
fn pan_body(a: &mut Asm, st: bool, ld: bool) {
    if st {
        a.i("F12 = F0 * F4, DM(I5, M6) = F10");
    } else {
        a.i("F12 = F0 * F4");
    }
    match (st, ld) {
        (true, true) => a.i("F13 = F0 * F5, F10 = F8 + F12, F0 = DM(I0, M6), PM(I13, M14) = F11"),
        (true, false) => a.i("F13 = F0 * F5, F10 = F8 + F12, PM(I13, M14) = F11"),
        (false, true) => a.i("F13 = F0 * F5, F10 = F8 + F12, F0 = DM(I0, M6)"),
        (false, false) => a.i("F13 = F0 * F5, F10 = F8 + F12"),
    }
    if ld {
        a.i("F11 = F9 + F13, F8 = DM(I4, M6), F9 = PM(I12, M14)");
    } else {
        a.i("F11 = F9 + F13");
    }
}

const SQ: [&str; 8] = ["R3", "R6", "R7", "R10", "R11", "R13", "R14", "I5"];

/// squares {out, n, ph*, inc*, k, scale}: 6 instructions per oscillator and sample.
/// s = -(|scale| COPYSIGN (ph - 0.5)) subtracted: the same value as adding +-scale.
// TRLC-LINKS: REQ-SND-202, REQ-SND-204
fn squares(a: &mut Asm, prefix: &str) {
    entry(a, prefix, "squares");
    save(a, &SQ);
    a.i("I13 = R4");
    a.i("R7 = PM(0, I13)");
    a.i("R14 = PM(1, I13)");
    // I12, I13 through R2 (not through I13, their own DAG, PGR 6-15)
    a.i("R2 = PM(2, I13)");
    a.i("I12 = R2");
    a.i("R3 = PM(4, I13)");
    a.i("F6 = PM(5, I13)");
    a.i("R2 = PM(3, I13)");
    a.i("I13 = R2");
    a.i("F10 = 1.0");
    a.i("F11 = 0.5");
    let done = a.fresh("sqd");
    guard(a, "R14", &done);
    a.i("R3 = PASS R3");
    a.i(format!("IF EQ JUMP {done}"));
    a.i("R13 = PASS R14"); // n, kept
    let osc = a.fresh("sqo");
    a.label(&osc);
    a.i("I4 = R7");
    a.i("I5 = R7");
    a.i("F0 = PM(0, I12)");
    a.i("F1 = PM(I13, M14)");
    a.i("R14 = PASS R13");
    Pipe::new("sq", "R14").emit(a, &squares_body);
    a.i("DM(I5, M6) = F8");
    a.i("PM(I12, M14) = F0");
    a.i("R3 = R3 - 1");
    a.i(format!("IF NE JUMP {osc}"));
    a.label(&done);
    leave(a, &SQ);
}

// TRLC-LINKS: REQ-SND-202
fn squares_body(a: &mut Asm, st: bool, _ld: bool) {
    a.i("F0 = F0 + F1, F4 = DM(I4, M6)");
    if st {
        a.i("COMP(F0, F10), DM(I5, M6) = F8");
    } else {
        a.i("COMP(F0, F10)");
    }
    a.i("IF GE F0 = F0 - F10");
    a.i("F2 = F0 - F11");
    a.i("F2 = F6 COPYSIGN F2");
    a.i("F8 = F4 - F2");
}

const NZ: [&str; 6] = ["R3", "R5", "R9", "R10", "R13", "I5"];

/// noise {out, n, rng*, env, dec, gain}: 9 instructions per sample.
/// xorshift32 in R8 (6 shifter/ALU instructions), FLOAT R8 BY -31 (= FLOAT then * 2^-31,
/// exact), * env, * gain; the output add and the env update of sample k ride in sample k+1.
/// F0 / F1 products, F3 dec | F4 env, F5 gain | F9 out, F10 result | R12 = -31, F13 s.
// TRLC-LINKS: REQ-SND-202, REQ-SND-204
fn noise(a: &mut Asm, prefix: &str) {
    entry(a, prefix, "noise");
    save(a, &NZ);
    a.i("I13 = R4");
    a.i("I4 = PM(0, I13)");
    a.i("I5 = I4");
    a.i("R2 = PM(1, I13)");
    a.i("R8 = PM(2, I13)"); // I12 through R8 (not through its own DAG, PGR 6-15)
    a.i("I12 = R8");
    a.i("F4 = PM(3, I13)");
    a.i("F3 = PM(4, I13)");
    a.i("F5 = PM(5, I13)");
    a.i("R8 = PM(0, I12)");
    a.i("R12 = -31");
    let done = a.fresh("nzd");
    guard(a, "R2", &done);
    Pipe::new("nz", "R2").emit(a, &noise_body);
    a.i("F4 = F3 * F4, F10 = F9 + F13");
    a.i("DM(I5, M6) = F10");
    a.i("PM(0, I12) = R8");
    a.i("PM(3, I13) = F4");
    a.label(&done);
    leave(a, &NZ);
}

// TRLC-LINKS: REQ-SND-202
fn noise_body(a: &mut Asm, st: bool, _ld: bool) {
    a.i("R1 = LSHIFT R8 BY 13");
    a.i("R8 = R8 XOR R1");
    a.i("R1 = LSHIFT R8 BY -17");
    a.i("R8 = R8 XOR R1");
    a.i("R1 = LSHIFT R8 BY 5");
    a.i("R8 = R8 XOR R1");
    if st {
        a.i("F4 = F3 * F4, F0 = FLOAT R8 BY R12");
        a.i("F1 = F0 * F4, F10 = F9 + F13, F9 = DM(I4, M6)");
        a.i("F13 = F1 * F5, DM(I5, M6) = F10");
    } else {
        a.i("F0 = FLOAT R8 BY R12");
        a.i("F1 = F0 * F4, F9 = DM(I4, M6)");
        a.i("F13 = F1 * F5");
    }
}

const OS: [&str; 12] = [
    "R3", "R5", "R6", "R7", "R9", "R10", "R11", "R13", "R14", "R15", "I5", "M3",
];

/// osc {out, n, ph, inc, ib, penv, pdec, amp, adec, gain}: 13 instructions per sample.
/// Iteration k shapes sample k (phase ph_k, amp_k) while it advances the phase to k + 1;
/// the fold `u > 1 ? 2 - u : u` is MIN(u, 2 - u) (equal for every u, 2 - u >= 1 >= u
/// when u <= 1). The constants 4 and 0.5 are reloaded through move slots (all 16
/// registers are in use). Same operations per sample as the firmware's loop.
/// F0 penv, F1 amp, F2 gain, F3 u' | F4 ib, F5 pdec, F6 adec, F7 w3 / s / s2 |
/// F8 inc, F9 q / v / HALF / f / s3 / o, F10 2.0, F11 1.5 | F12 1.0, F13 ph, F14 FOUR / u /
/// w / w2, F15 P / out.
// TRLC-LINKS: REQ-SND-202
fn osc(a: &mut Asm, prefix: &str) {
    a.words(
        ".data",
        &format!("{prefix}_osc_k"),
        &["0x40800000".into(), "0x3F000000".into()],
    );
    a.i(".section .text");
    entry(a, prefix, "osc");
    save(a, &OS);
    a.i("I13 = R4");
    a.i("I4 = PM(0, I13)");
    a.i("I5 = I4");
    a.i("R2 = PM(1, I13)");
    a.i("F13 = PM(2, I13)");
    a.i("F8 = PM(3, I13)");
    a.i("F4 = PM(4, I13)");
    a.i("F0 = PM(5, I13)");
    a.i("F5 = PM(6, I13)");
    a.i("F1 = PM(7, I13)");
    a.i("F6 = PM(8, I13)");
    a.i("M4 = I13"); // argument block, for the write-back
    let done = a.fresh("osd");
    guard(a, "R2", &done);
    osc_setup(a, prefix);
    let pipe = Pipe {
        tag: "os",
        c: "R7",
        m: Some("M3"),
    };
    pipe.emit(a, &osc_body);
    a.i("DM(I5, M6) = F9");
    a.i("I13 = M4");
    a.i("PM(2, I13) = F13");
    a.i("PM(5, I13) = F0");
    a.i("PM(7, I13) = F1");
    a.label(&done);
    leave(a, &OS);
}

/// osc: the constants, the count in M3, the phase of sample 0.
// TRLC-LINKS: REQ-SND-202
fn osc_setup(a: &mut Asm, prefix: &str) {
    a.i("M3 = R2"); // the count, kept outside the data registers
    a.i("F2 = PM(9, I13)");
    a.i("F10 = 2.0");
    a.i("F11 = 1.5");
    a.i("F12 = 1.0");
    a.i(format!("I12 = {prefix}_osc_k"));
    a.i("I13 = I12");
    a.i("MODIFY(I12, 1)"); // I13: 4.0, I12: 0.5
    a.comment("phase of sample 0");
    a.i("F15 = F0 * F4");
    a.i("F9 = F8 + F15");
    a.i("F13 = F9 + F13");
    a.i("COMP(F13, F12)");
    a.i("IF GE F13 = F13 - F12");
    a.i("F0 = F0 * F5, F14 = PM(I13, M13)");
}

// TRLC-LINKS: REQ-SND-202
fn osc_body(a: &mut Asm, st: bool, ph: bool) {
    if st {
        a.i("F9 = F13 * F14, DM(I5, M6) = F9");
    } else {
        a.i("F9 = F13 * F14");
    }
    if ph {
        a.i("F15 = F0 * F4, F14 = F9 - F12");
        a.i("F0 = F0 * F5, F9 = F10 - F14");
    } else {
        a.i("F14 = F9 - F12");
        a.i("F9 = F10 - F14");
    }
    a.i("F3 = MIN(F9, F14)");
    a.i("F14 = F3 * F3, F9 = PM(I12, M13)");
    a.i("F14 = F14 * F9");
    a.i("F7 = F11 - F14");
    if ph {
        a.i("F7 = F3 * F7, F9 = F8 + F15");
        a.i("F7 = F1 * F7, F13 = F9 + F13");
    } else {
        a.i("F7 = F3 * F7");
        a.i("F7 = F1 * F7");
    }
    a.i("F9 = F2 * F7");
    if ph {
        a.i("COMP(F13, F12), F15 = DM(I4, M6)");
        a.i("IF GE F13 = F13 - F12");
    } else {
        a.i("F15 = DM(I4, M6)");
    }
    a.i("F1 = F1 * F6, F9 = F9 + F15, F14 = PM(I13, M13)");
}
