// ENGMODEL-OWNER-UNIT: FU-SND-DSP
//! Polyphonic voice banks on the SHARC, two voices per instruction in SIMD (PEx even voice,
//! PEy odd voice; PGR chapter 2): every voice field is stored as a pair (even voice, odd
//! voice), so one SIMD load gives each PE its own voice's value. Per-voice decisions
//! (phase wrap, PolyBLEP regions, envelope stages) are conditional computes, which SIMD
//! evaluates per PE (PGR 4-104).
//!
//! VA bank (`sound_ref::synth::VaBank`):
//! `void va_bank(state *s, const void *events, float *out_l, float *out_r, int n)`; the
//! firmware writes per-voice fields (pitch increment, gate, velocity, ...) into the state
//! between blocks; `events` is reserved (NULL).

use crate::asm::{Asm, ABI_INC};
use crate::blocks::Mem;
use sound_ref::synth::{VaBank, VaVoice};

/// Field indices of a VA voice (each field is a pair: even voice, odd voice).
pub mod va {
    pub const T: usize = 0;
    pub const DT: usize = 1;
    pub const IDT: usize = 2;
    pub const PW: usize = 3;
    pub const SAW: usize = 4;
    pub const PUL: usize = 5;
    pub const K: usize = 6;
    pub const CUT: usize = 7;
    pub const ENVAMT: usize = 8;
    pub const VEL: usize = 9;
    pub const GATE: usize = 10;
    pub const GL: usize = 11;
    pub const GR: usize = 12;
    /// Envelope blocks: value, stage, ka, kd, kr, sustain.
    pub const AMP: usize = 13;
    pub const FENV: usize = 19;
    pub const IC1: usize = 25;
    pub const IC2: usize = 26;
    pub const A1: usize = 27;
    pub const A2: usize = 28;
    pub const A3: usize = 29;
    pub const N: usize = 30;
}

// TRLC-LINKS: REQ-SND-201
fn fields(v: &VaVoice) -> [f32; va::N] {
    let e = |x: &sound_ref::synth::VEnv| [x.v, x.stage, x.ka, x.kd, x.kr, x.sus];
    let a = e(&v.amp);
    let f = e(&v.fenv);
    let mut o = [0f32; va::N];
    let head = [
        v.t, v.dt, v.idt, v.pw, v.saw, v.pul, v.k, v.cut, v.envamt, v.vel, v.gate, v.gl, v.gr,
    ];
    o[..13].copy_from_slice(&head);
    o[13..19].copy_from_slice(&a);
    o[19..25].copy_from_slice(&f);
    o[25] = v.ic1;
    o[26] = v.ic2;
    o[27] = v.a1;
    o[28] = v.a2;
    o[29] = v.a3;
    o
}

/// Lays out the state of `bank` (an even number of voices) for block size up to `bmax`.
/// Returns the state address: `[npairs, accL, accR, pair blocks...]`.
// TRLC-LINKS: REQ-SND-201
pub fn va_state(m: &mut dyn Mem, bank: &VaBank, bmax: usize) -> u32 {
    assert!(bank.v.len().is_multiple_of(2));
    let acc_l = m.alloc(1, &vec![0; 2 * bmax]);
    let acc_r = m.alloc(1, &vec![0; 2 * bmax]);
    let mut w = vec![(bank.v.len() / 2) as u32, acc_l, acc_r, 0];
    for p in bank.v.chunks(2) {
        let (a, b) = (fields(&p[0]), fields(&p[1]));
        for k in 0..va::N {
            w.push(a[k].to_bits());
            w.push(b[k].to_bits());
        }
    }
    m.alloc(1, &w)
}

/// Offset of field `f` in a pair block.
// TRLC-LINKS: REQ-SND-201
fn o(f: usize) -> usize {
    2 * f
}

/// 1/x by RECIPS and two Newton steps (F1 must hold 2.0): x in `x`, result in F7, scratch F2.
// TRLC-LINKS: REQ-SND-201
fn recip(a: &mut Asm, x: &str) {
    a.i(format!("F7 = RECIPS {x}"));
    for _ in 0..2 {
        a.i(format!("F2 = {x} * F7"));
        a.i("F2 = F1 - F2"); // F1 holds 2.0
        a.i("F7 = F7 * F2");
    }
}

/// Envelope step for the block at field `e` with value register `v`; gate in memory.
/// Uses F0, F2-F6; F1 = 1.0, F2 = 0.0 on entry.
// TRLC-LINKS: REQ-SND-201
fn env(a: &mut Asm, e: usize, v: &str) {
    let st = o(e + 1);
    a.i(format!("F5 = DM({st}, I3)")); // stage
    a.i("F6 = 1.5");
    a.i("COMP(F5, F6)");
    a.i("IF GT F5 = PASS F2"); // release -> attack (overridden below when the gate is low)
    a.i("F6 = 2.0");
    a.i(format!("F3 = DM({}, I3)", o(va::GATE)));
    a.i("F4 = 0.5");
    a.i("COMP(F3, F4)");
    a.i("IF LT F5 = PASS F6"); // gate off: release
                               // target / coefficient by stage
    a.i("F3 = 1.2");
    a.i(format!("F4 = DM({}, I3)", o(e + 2))); // ka
    a.i(format!("F6 = DM({}, I3)", o(e + 5))); // sustain
    a.i(format!("F0 = DM({}, I3)", o(e + 3))); // kd
    a.i("F2 = 0.5");
    a.i("COMP(F5, F2)");
    a.i("IF GE F3 = PASS F6"); // sustain >= 0 keeps GE for the next condition
    a.i("IF GE F4 = PASS F0"); // kd > 0 keeps GE
    a.i(format!("F0 = DM({}, I3)", o(e + 4))); // kr
    a.i("F6 = 1.5");
    a.i("R2 = R2 - R2");
    a.i("COMP(F5, F6)");
    a.i("IF GE F3 = PASS F2"); // target 0 (PASS 0 sets AZ: GE stays true)
    a.i("IF GE F4 = PASS F0");
    a.i(format!("F3 = F3 - {v}"));
    a.i("F3 = F4 * F3");
    a.i(format!("{v} = {v} + F3"));
    // attack ends at 1.0
    a.i("F3 = PASS F1");
    a.i("F4 = 4.0");
    a.i("F2 = 0.5");
    a.i("COMP(F5, F2)");
    a.i("IF GE F3 = PASS F4"); // not attacking: threshold out of reach
    a.i(format!("COMP({v}, F3)"));
    a.i(format!("IF GE {v} = PASS F1"));
    a.i("IF GE F5 = PASS F1");
    a.i(format!("DM({st}, I3) = F5"));
    a.i("R2 = R2 - R2");
}

/// PolyBLEP correction at phase `t` (F10 = 1/dt, F1 = 1.0, F2 = 0.0) -> `out` (also the
/// scratch register).
// TRLC-LINKS: REQ-SND-201
fn blep(a: &mut Asm, t: &str, out: &str) {
    a.i(format!("F0 = {t} * F10"));
    a.i("F0 = F1 - F0");
    a.i("F0 = MAX(F0, F2)");
    a.i(format!("{out} = {t} - F1"));
    a.i(format!("{out} = {out} * F10"));
    a.i(format!("{out} = {out} + F1"));
    a.i(format!("{out} = MAX({out}, F2)"));
    a.i(format!("{out} = {out} * {out}"));
    a.i("F0 = F0 * F0");
    a.i(format!("{out} = {out} - F0"));
}

/// Clears the pair accumulators I5 and I0 (R0 pairs, F1 = 0).
// TRLC-LINKS: REQ-SND-201
fn clear_acc(a: &mut Asm) {
    let z = a.fresh("clr");
    a.i(format!("LCNTR = R0, DO {z} UNTIL LCE"));
    a.i("DM(I5, M4) = F1");
    a.label(&z);
    a.i("DM(I0, M4) = F1");
}

/// The lanes of the pair accumulators summed into the outputs (out L in I2, out R from the
/// stack), then the return.
// TRLC-LINKS: REQ-SND-201, REQ-SND-204
fn sum_lanes(a: &mut Asm) {
    a.i("I5 = PM(1, I12)");
    a.i("I0 = PM(2, I12)");
    // out R: through R0 (I1 is not loaded through I6, its own DAG, PGR 6-15)
    a.i("R0 = DM(1, I6)");
    a.i("I1 = R0");
    a.i("R0 = DM(3, I4)");
    let oe = a.fresh("sum");
    a.i(format!("LCNTR = R0, DO {oe} UNTIL LCE"));
    a.i("F0 = DM(I5, M6)");
    a.i("F1 = DM(I5, M6)");
    a.i("F0 = F0 + F1");
    a.i("DM(I2, M6) = F0");
    a.i("F0 = DM(I0, M6)");
    a.i("F1 = DM(I0, M6)");
    a.i("F0 = F0 + F1");
    a.label(&oe);
    a.i("DM(I1, M6) = F0");
    a.i("LEAVE");
}

/// The VA bank kernel (independent of the voice count, which is in the state).
// TRLC-LINKS: REQ-SND-201, REQ-SND-204
// ENGMODEL-LINKS: IF-SND-DSP-PROCESS-CALL, FLOW-SND-DSP-BLOCK-PROCESS, DO-SND-BLOCK-IO, DO-SND-DSP-STATE
pub fn va_bank_asm() -> String {
    let mut a = Asm::new();
    a.raw(ABI_INC);
    a.i(".section .text");
    a.i(".global _va_bank");
    a.label("_va_bank");
    a.comment("R4 = state, R8 = events (unused), R12 = out L, stack: out R, n");
    a.i("ENTER");
    a.i("I4 = R4");
    // a DAG2 copy of the argument block: DAG1 registers are loaded through it, not through
    // their own DAG (PGR 6-15, 9-13)
    a.i("I12 = R4");
    a.i("I2 = R12");
    a.i("NOP");
    a.i("R0 = DM(2, I6)"); // n
    a.i("DM(3, I4) = R0");
    a.i(format!("BIT SET MODE1 {:#x}", 0x200000 | 0x1000000));
    a.i("NOP");
    a.i("M4 = 2");
    // clear the pair accumulators
    a.i("I5 = PM(1, I12)");
    a.i("I0 = PM(2, I12)");
    a.i("R1 = R1 - R1");
    clear_acc(&mut a);
    a.i("R0 = DM(0, I4)");
    a.i("I3 = I4");
    a.i(format!("MODIFY(I3, {})", 4));
    let pe = a.fresh("pair");
    a.i(format!("LCNTR = R0, DO {pe} UNTIL LCE"));
    va_filter(&mut a);
    va_samples(&mut a);
    a.label(&pe);
    a.i(format!("MODIFY(I3, {})", 2 * va::N));
    // outputs: lanes summed
    a.i("BIT CLR MODE1 0x200000");
    a.i("NOP");
    sum_lanes(&mut a);
    a.text
}

/// 2^(F0 - 128) for F0 in [2, 254] -> F5 (`sound_ref::fx::EXP2_P`); uses R2, R3, F3, F4, F6.
// TRLC-LINKS: REQ-SND-201
fn exp2(a: &mut Asm) {
    a.i("R2 = TRUNC F0");
    a.i("F3 = FLOAT R2");
    a.i("F4 = F0 - F3");
    let q = sound_ref::fx::EXP2_P;
    a.i(format!("F5 = {:e}", q[4]));
    for k in (0..4).rev() {
        a.i("F5 = F5 * F4");
        a.i(format!("F6 = {:e}", q[k]));
        a.i("F5 = F5 + F6");
    }
    a.i("R3 = 128");
    a.i("R2 = R2 - R3");
    a.i("F5 = SCALB F5 BY R2");
}

/// Control rate: the filter cutoff (with the filter envelope) and the SVF coefficients.
// TRLC-LINKS: REQ-SND-201
fn va_filter(a: &mut Asm) {
    a.i(format!("F15 = DM({}, I3)", o(va::FENV)));
    a.i(format!("F0 = DM({}, I3)", o(va::ENVAMT)));
    a.i("F0 = F0 * F15");
    a.i("F1 = 126.0");
    a.i("F0 = CLIP F0 BY F1");
    a.i("F1 = 128.0");
    a.i("F0 = F0 + F1");
    exp2(a);
    a.i(format!("F0 = DM({}, I3)", o(va::CUT)));
    a.i("F0 = F0 * F5");
    a.i("F1 = 0.45");
    a.i("F0 = MIN(F0, F1)");
    a.i(format!("F1 = {:e}", std::f32::consts::PI));
    a.i("F0 = F1 * F0"); // x
    a.i("F3 = F0 * F0"); // x2
    a.i("F4 = 15.0");
    a.i("F5 = F4 - F3");
    a.i("F5 = F0 * F5"); // num
    a.i("F6 = 6.0");
    a.i("F6 = F6 * F3");
    a.i("F6 = F4 - F6"); // den
    a.i("F1 = 2.0");
    recip(a, "F6");
    a.i("F5 = F5 * F7"); // g
    a.i(format!("F0 = DM({}, I3)", o(va::K)));
    a.i("F0 = F5 + F0");
    a.i("F0 = F5 * F0");
    a.i("F3 = 1.0");
    a.i("F0 = F3 + F0");
    recip(a, "F0"); // a1
    a.i(format!("DM({}, I3) = F7", o(va::A1)));
    a.i("F7 = F5 * F7");
    a.i(format!("DM({}, I3) = F7", o(va::A2)));
    a.i("F7 = F5 * F7");
    a.i(format!("DM({}, I3) = F7", o(va::A3)));
}

/// The sample loop of a voice pair, then its state written back.
// TRLC-LINKS: REQ-SND-201
fn va_samples(a: &mut Asm) {
    a.i(format!("F8 = DM({}, I3)", o(va::T)));
    a.i(format!("F9 = DM({}, I3)", o(va::DT)));
    a.i(format!("F10 = DM({}, I3)", o(va::IDT)));
    a.i(format!("F11 = DM({}, I3)", o(va::PW)));
    a.i(format!("F12 = DM({}, I3)", o(va::IC1)));
    a.i(format!("F13 = DM({}, I3)", o(va::IC2)));
    a.i(format!("F14 = DM({}, I3)", o(va::AMP)));
    a.i("I5 = PM(1, I12)");
    a.i("I0 = PM(2, I12)");
    a.i("R0 = DM(3, I4)");
    let se = a.fresh("smp");
    a.i(format!("LCNTR = R0, DO {se} UNTIL LCE"));
    a.i("F1 = 1.0");
    a.i("R2 = R2 - R2");
    va_osc(a);
    va_svf(a);
    // F7 holds v2 through the envelopes, which use F0, F2-F6 only.
    env(a, va::AMP, "F14");
    a.i("F1 = 1.0");
    env(a, va::FENV, "F15");
    a.i(format!("DM({}, I3) = F15", o(va::FENV)));
    a.i("F0 = F7 * F14");
    a.i(format!("F3 = DM({}, I3)", o(va::VEL)));
    a.i("F0 = F0 * F3"); // y
    let pan = Pan {
        gl: o(va::GL),
        gr: o(va::GR),
    };
    pan_acc(a, pan, "F4");
    a.label(&se);
    a.i("DM(I0, M4) = F4");
    a.i(format!("DM({}, I3) = F8", o(va::T)));
    a.i(format!("DM({}, I3) = F12", o(va::IC1)));
    a.i(format!("DM({}, I3) = F13", o(va::IC2)));
    a.i(format!("DM({}, I3) = F14", o(va::AMP)));
}

/// Oscillators: PolyBLEP saw and pulse mixed -> F4, phase advanced.
// TRLC-LINKS: REQ-SND-201
fn va_osc(a: &mut Asm) {
    blep(a, "F8", "F3");
    a.i("F4 = F8 + F8");
    a.i("F4 = F4 - F1");
    a.i("F4 = F4 - F3"); // saw
    a.i("F5 = F1 - F11");
    a.i("F5 = F8 + F5");
    a.i("COMP(F5, F1)");
    a.i("IF GE F5 = F5 - F1"); // t2
    a.i("F6 = PASS F1");
    a.i("COMP(F8, F11)");
    a.i("IF GE F6 = -F6"); // sq
    a.i("F6 = F6 + F3");
    blep(a, "F5", "F7");
    a.i("F6 = F6 - F7"); // pulse
    a.i(format!("F0 = DM({}, I3)", o(va::SAW)));
    a.i("F4 = F0 * F4");
    a.i(format!("F0 = DM({}, I3)", o(va::PUL)));
    a.i("F6 = F0 * F6");
    a.i("F4 = F4 + F6"); // o
    a.i("F8 = F8 + F9");
    a.i("COMP(F8, F1)");
    a.i("IF GE F8 = F8 - F1");
}

/// SVF low-pass of F4: v2 -> F7, integrator states F12, F13 updated.
// TRLC-LINKS: REQ-SND-201
fn va_svf(a: &mut Asm) {
    a.i("F5 = F4 - F13"); // v3
    a.i(format!("F0 = DM({}, I3)", o(va::A1)));
    a.i("F6 = F0 * F12");
    a.i(format!("F0 = DM({}, I3)", o(va::A2)));
    a.i("F7 = F0 * F5");
    a.i("F6 = F6 + F7"); // v1
    a.i("F7 = F0 * F12");
    a.i("F7 = F13 + F7");
    a.i(format!("F0 = DM({}, I3)", o(va::A3)));
    a.i("F5 = F0 * F5");
    a.i("F7 = F7 + F5"); // v2
    a.i("F5 = F6 + F6");
    a.i("F12 = F5 - F12");
    a.i("F5 = F7 + F7");
    a.i("F13 = F5 - F13");
}

/// Offsets of a voice's left and right gains.
#[derive(Clone, Copy)]
struct Pan {
    gl: usize,
    gr: usize,
}

/// Adds the voice output F0 times the gains `p` to the pair accumulators: left stored through
/// I5, the right sum left in `acc` for the store through I0.
// TRLC-LINKS: REQ-SND-201
fn pan_acc(a: &mut Asm, p: Pan, acc: &str) {
    let Pan { gl, gr } = p;
    a.i(format!("F3 = DM({gl}, I3)"));
    a.i("F3 = F3 * F0");
    a.i(format!("{acc} = DM(I5, M5)"));
    a.i(format!("{acc} = {acc} + F3"));
    a.i(format!("DM(I5, M4) = {acc}"));
    a.i(format!("F3 = DM({gr}, I3)"));
    a.i("F3 = F3 * F0");
    a.i(format!("{acc} = DM(I0, M5)"));
    a.i(format!("{acc} = {acc} + F3"));
}

/// Reads the voice states back (for tests): returns the pair blocks as voices' fields.
// TRLC-LINKS: REQ-SND-201
pub fn va_fields(words: &[u32], voices: usize) -> Vec<[f32; va::N]> {
    (0..voices)
        .map(|v| {
            let base = 4 + (v / 2) * 2 * va::N + (v % 2);
            let mut f = [0f32; va::N];
            for (k, x) in f.iter_mut().enumerate() {
                *x = f32::from_bits(words[base + 2 * k]);
            }
            f
        })
        .collect()
}

// ------------------------------------------------------------------------------------ FM

/// Field indices of an FM voice (pairs, as for VA). Operator i occupies `op(i)..op(i) + 10`:
/// phase, increment, level, velocity sensitivity, envelope (value, stage, kan, kdn, krn,
/// sustain).
pub mod fm {
    // TRLC-LINKS: REQ-SND-201
    pub const fn op(i: usize) -> usize {
        10 * i
    }
    pub const PH: usize = 0;
    pub const INC: usize = 1;
    pub const LEVEL: usize = 2;
    pub const VSENS: usize = 3;
    pub const ENV: usize = 4;
    /// m[2][3], m[1][3], m[1][2], m[0][3], m[0][2], m[0][1]
    pub const M: usize = 40;
    /// carrier weights c0..c3
    pub const C: usize = 46;
    pub const FB: usize = 50;
    pub const Y4: usize = 51;
    pub const VEL: usize = 52;
    pub const GATE: usize = 53;
    pub const GL: usize = 54;
    pub const GR: usize = 55;
    /// per-block envelope start (scaled) and increment, per operator
    pub const E: usize = 56;
    pub const DE: usize = 60;
    pub const N: usize = 64;
}

// TRLC-LINKS: REQ-SND-201
fn fm_fields(v: &sound_ref::synth::FmVoice) -> [f32; fm::N] {
    let (m, c) = sound_ref::synth::fm_algorithm(v.alg);
    let mut o = [0f32; fm::N];
    for i in 0..4 {
        let b = fm::op(i);
        let e = &v.env[i];
        o[b..b + 10].copy_from_slice(&[
            v.ph[i], v.inc[i], v.level[i], v.vsens[i], e.v, e.stage, e.kan, e.kdn, e.krn, e.sus,
        ]);
    }
    o[fm::M..fm::M + 6].copy_from_slice(&[m[2][3], m[1][3], m[1][2], m[0][3], m[0][2], m[0][1]]);
    o[fm::C..fm::C + 4].copy_from_slice(&c);
    o[fm::FB] = v.fb;
    o[fm::Y4] = v.y4;
    o[fm::VEL] = v.vel;
    o[fm::GATE] = v.gate;
    o[fm::GL] = v.gl;
    o[fm::GR] = v.gr;
    o
}

/// State of an FM bank for block size `n` (the envelopes' per-block coefficients assume it):
/// `[npairs, accL, accR, n, 1/n, pad, pad, pad, pair blocks...]`.
// TRLC-LINKS: REQ-SND-201
pub fn fm_state(m: &mut dyn Mem, bank: &sound_ref::synth::FmBank, n: usize) -> u32 {
    assert!(bank.v.len().is_multiple_of(2));
    let acc_l = m.alloc(1, &vec![0; 2 * n]);
    let acc_r = m.alloc(1, &vec![0; 2 * n]);
    let mut w = vec![
        (bank.v.len() / 2) as u32,
        acc_l,
        acc_r,
        n as u32,
        (1.0 / n as f32).to_bits(),
        (1.0 / n as f32).to_bits(),
        0,
        0,
    ];
    for p in bank.v.chunks(2) {
        let (a, b) = (fm_fields(&p[0]), fm_fields(&p[1]));
        for k in 0..fm::N {
            w.push(a[k].to_bits());
            w.push(b[k].to_bits());
        }
    }
    m.alloc(1, &w)
}

/// Where a control-rate envelope's fields are: value field `e`, gate field `g`, fields
/// `stride` words apart (2 for SIMD pair blocks, 1 for SISD).
#[derive(Clone, Copy)]
struct EnvFields {
    e: usize,
    g: usize,
    stride: usize,
}

/// Control-rate envelope (`BEnv::block`) of a voice block with fields `f`: result `v0` -> F4,
/// increment -> F5 (before level scaling); F1 = 1.0 and F15 = 1/n on entry.
// TRLC-LINKS: REQ-SND-201
fn benv(a: &mut Asm, f: EnvFields) {
    let EnvFields { e, g, stride } = f;
    let o = |f: usize| stride * f;
    let st = o(e + 1);
    a.i("R2 = R2 - R2");
    a.i(format!("F5 = DM({st}, I3)"));
    a.i("F6 = 1.5");
    a.i("COMP(F5, F6)");
    a.i("IF GT F5 = PASS F2");
    a.i("F6 = 2.0");
    a.i(format!("F3 = DM({}, I3)", o(g)));
    a.i("F4 = 0.5");
    a.i("COMP(F3, F4)");
    a.i("IF LT F5 = PASS F6");
    a.i("F3 = 1.2");
    a.i(format!("F4 = DM({}, I3)", o(e + 2)));
    a.i(format!("F6 = DM({}, I3)", o(e + 5)));
    a.i(format!("F0 = DM({}, I3)", o(e + 3)));
    a.i("F2 = 0.5");
    a.i("COMP(F5, F2)");
    a.i("IF GE F3 = PASS F6");
    a.i("IF GE F4 = PASS F0");
    a.i(format!("F0 = DM({}, I3)", o(e + 4)));
    a.i("F6 = 1.5");
    a.i("R2 = R2 - R2");
    a.i("COMP(F5, F6)");
    a.i("IF GE F3 = PASS F2");
    a.i("IF GE F4 = PASS F0");
    // v1 = t + (v0 - t) k
    a.i(format!("F7 = DM({}, I3)", o(e))); // v0
    a.i("F0 = F7 - F3");
    a.i("F0 = F0 * F4");
    a.i("F0 = F3 + F0"); // v1
    a.i("F3 = PASS F1");
    a.i("F4 = 4.0");
    a.i("F2 = 0.5");
    a.i("COMP(F5, F2)");
    a.i("IF GE F3 = PASS F4");
    a.i("COMP(F0, F3)");
    a.i("IF GE F0 = PASS F1");
    a.i("IF GE F5 = PASS F1");
    a.i(format!("DM({st}, I3) = F5"));
    a.i(format!("DM({}, I3) = F0", o(e)));
    a.i("F5 = F0 - F7");
    a.i("F5 = F5 * F15"); // (v1 - v0) / n
    a.i("F4 = PASS F7");
}

/// sin(2 pi F0) -> F1 (`sound_ref::synth::sin2pi`); uses R2, F2, F3.
// TRLC-LINKS: REQ-SND-201
fn sin2pi(a: &mut Asm) {
    let c = sound_ref::synth::SIN_C;
    a.i("R2 = FIX F0");
    a.i("F2 = FLOAT R2");
    a.i("F0 = F0 - F2");
    a.i("F2 = 0.25");
    a.i("F3 = 0.5");
    a.i("COMP(F0, F2)");
    a.i("IF GT F0 = F3 - F0");
    a.i("F2 = -0.25");
    a.i("F3 = -0.5");
    a.i("COMP(F0, F2)");
    a.i("IF LT F0 = F3 - F0");
    a.i("F2 = F0 * F0");
    a.i(format!("F1 = {:e}", c[4]));
    for k in (0..4).rev() {
        a.i("F1 = F1 * F2");
        a.i(format!("F3 = {:e}", c[k]));
        a.i("F1 = F1 + F3");
    }
    a.i("F1 = F1 * F0");
}

/// sin(2 pi F0) -> F1, the same arithmetic as [`sin2pi`] in 17 instructions: fold through
/// |u| and COPYSIGN (0.5 - |u| carries the sign of u, exactly as both branches of the
/// reference), coefficients from a circular table through I1 (B1/L1 = 5, c4..c0) in the
/// multiply instructions' move slots. Needs F6 = 0.25, F7 = 0.5; uses R2, F1-F3.
// TRLC-LINKS: REQ-SND-201
fn sin2pi_fast(a: &mut Asm) {
    a.i("R2 = FIX F0");
    a.i("F2 = FLOAT R2");
    a.i("F0 = F0 - F2");
    a.i("F1 = ABS F0");
    a.i("COMP(F1, F6)");
    a.i("IF GT F1 = F7 - F1");
    a.i("F0 = F1 COPYSIGN F0");
    a.i("F2 = F0 * F0, F1 = DM(I1, M6)");
    for _ in 0..4 {
        a.i("F1 = F1 * F2, F3 = DM(I1, M6)");
        a.i("F1 = F1 + F3");
    }
    a.i("F1 = F1 * F0");
}

/// Control rate of operator `i` of a pair block laid out as `l`: its envelope (F1 = 1.0 set
/// here) and velocity-scaled level into the block's envelope start and increment fields.
// TRLC-LINKS: REQ-SND-201
fn op_control(a: &mut Asm, l: FmN, i: usize) {
    let b = l.op(i);
    a.i("F1 = 1.0");
    benv(
        a,
        EnvFields {
            e: b + 4,
            g: l.gate(),
            stride: 2,
        },
    );
    // lv = level ((1 - vs) + vs vel)
    a.i(format!("F0 = DM({}, I3)", o(b + 3)));
    a.i("F2 = F1 - F0");
    a.i(format!("F3 = DM({}, I3)", o(l.vel())));
    a.i("F3 = F0 * F3");
    a.i("F2 = F2 + F3");
    a.i(format!("F0 = DM({}, I3)", o(b + 2)));
    a.i("F2 = F0 * F2"); // lv
    a.i("F4 = F4 * F2");
    a.i("F5 = F5 * F2");
    a.i(format!("DM({}, I3) = F4", o(l.e(i))));
    a.i(format!("DM({}, I3) = F5", o(l.de(i))));
}

/// Entry of an FM bank kernel up to the pair loop: SIMD mode `mode1`, the accumulators
/// cleared, I3 at the first pair block; returns the pair loop's end label.
// TRLC-LINKS: REQ-SND-201, REQ-SND-204
fn fm_entry(a: &mut Asm, name: &str, mode1: u32) -> String {
    a.i(".section .text");
    a.i(format!(".global {name}"));
    a.label(name);
    a.i("ENTER");
    a.i("I4 = R4");
    // a DAG2 copy of the argument block: DAG1 registers are loaded through it, not through
    // their own DAG (PGR 6-15, 9-13)
    a.i("I12 = R4");
    a.i("I2 = R12");
    a.i("NOP");
    a.i(format!("BIT SET MODE1 {:#x}", mode1));
    a.i("NOP");
    a.i("M4 = 2");
    a.i("I5 = PM(1, I12)");
    a.i("I0 = PM(2, I12)");
    a.i("R0 = DM(3, I4)");
    a.i("R1 = R1 - R1");
    clear_acc(a);
    a.i("R0 = DM(0, I4)");
    a.i("I3 = I4");
    a.i("MODIFY(I3, 8)");
    let pe = a.fresh("pair");
    a.i(format!("LCNTR = R0, DO {pe} UNTIL LCE"));
    pe
}

/// FM 4-operator bank: `void fm_bank(state *s, const void *events, float *out_l,
/// float *out_r, int n)` with `n` the block size the state was built for.
// TRLC-LINKS: REQ-SND-201
// ENGMODEL-LINKS: IF-SND-DSP-PROCESS-CALL, FLOW-SND-DSP-BLOCK-PROCESS, DO-SND-BLOCK-IO, DO-SND-DSP-STATE
pub fn fm_bank_asm() -> String {
    let mut a = Asm::new();
    a.raw(ABI_INC);
    let pe = fm_entry(&mut a, "_fm_bank", 0x200000 | 0x1000000);
    // control rate: envelopes and velocity-scaled levels
    a.i("F15 = DM(4, I4)"); // 1/n pair
    for i in 0..4 {
        op_control(&mut a, FmN { k: 4 }, i);
    }
    // sample loop: F8..F11 = e0..e3, F12..F15 = phases, F7 = y4
    for i in 0..4 {
        a.i(format!("F{} = DM({}, I3)", 8 + i, o(fm::E + i)));
        a.i(format!("F{} = DM({}, I3)", 12 + i, o(fm::op(i) + fm::PH)));
    }
    a.i(format!("F7 = DM({}, I3)", o(fm::Y4)));
    a.i("I5 = PM(1, I12)");
    a.i("I0 = PM(2, I12)");
    a.i("R0 = DM(3, I4)");
    let se = a.fresh("smp");
    a.i(format!("LCNTR = R0, DO {se} UNTIL LCE"));
    for i in 0..4 {
        a.i(format!("F0 = DM({}, I3)", o(fm::DE + i)));
        a.i(format!("F{r} = F{r} + F0", r = 8 + i));
    }
    fm_operators(&mut a);
    fm_phases_out(&mut a);
    a.label(&se);
    a.i("DM(I0, M4) = F1");
    for i in 0..4 {
        a.i(format!("DM({}, I3) = F{}", o(fm::op(i) + fm::PH), 12 + i));
    }
    a.i(format!("DM({}, I3) = F7", o(fm::Y4)));
    a.label(&pe);
    a.i(format!("MODIFY(I3, {})", 2 * fm::N));
    a.i("BIT CLR MODE1 0x200000");
    a.i("NOP");
    sum_lanes(&mut a);
    a.text
}

/// Modulation term `+ m[k] * F<y>` (m at offset `fm::M + k`) into F0.
// TRLC-LINKS: REQ-SND-201
fn fm_mod(a: &mut Asm, k: usize, y: usize) {
    a.i(format!("F1 = DM({}, I3)", o(fm::M + k)));
    a.i(format!("F1 = F1 * F{y}"));
    a.i("F0 = F0 + F1");
}

/// The four operators of a sample, the last with feedback: y3 -> F7, y2 -> F6, y1 -> F5,
/// y0 -> F4.
// TRLC-LINKS: REQ-SND-201
fn fm_operators(a: &mut Asm) {
    // operator 4 (index 3) with feedback
    a.i(format!("F0 = DM({}, I3)", o(fm::FB)));
    a.i("F0 = F0 * F7");
    a.i("F0 = F15 + F0");
    sin2pi(a);
    a.i("F7 = F1 * F11"); // y3 (also the feedback state)
                          // operator 3 (index 2)
    a.i(format!("F0 = DM({}, I3)", o(fm::M)));
    a.i("F0 = F0 * F7");
    a.i("F0 = F14 + F0");
    sin2pi(a);
    a.i("F6 = F1 * F10"); // y2
                          // operator 2 (index 1)
    a.i(format!("F0 = DM({}, I3)", o(fm::M + 1)));
    a.i("F0 = F0 * F7");
    a.i("F0 = F13 + F0");
    fm_mod(a, 2, 6);
    sin2pi(a);
    a.i("F5 = F1 * F9"); // y1
                         // operator 1 (index 0)
    a.i(format!("F0 = DM({}, I3)", o(fm::M + 3)));
    a.i("F0 = F0 * F7");
    a.i("F0 = F12 + F0");
    fm_mod(a, 4, 6);
    fm_mod(a, 5, 5);
    sin2pi(a);
    a.i("F4 = F1 * F8"); // y0
}

/// Phase increments, then the carriers' sum panned into the accumulators (the right sum
/// left in F1).
// TRLC-LINKS: REQ-SND-201
fn fm_phases_out(a: &mut Asm) {
    a.i("F2 = 1.0");
    for i in 0..4 {
        let r = 12 + i;
        a.i(format!("F0 = DM({}, I3)", o(fm::op(i) + fm::INC)));
        a.i(format!("F{r} = F{r} + F0"));
        a.i(format!("COMP(F{r}, F2)"));
        a.i(format!("IF GE F{r} = F{r} - F2"));
    }
    // carriers
    a.i(format!("F0 = DM({}, I3)", o(fm::C)));
    a.i("F0 = F0 * F4");
    for k in 1..4 {
        a.i(format!("F1 = DM({}, I3)", o(fm::C + k)));
        a.i(format!("F1 = F1 * F{}", 4 + k));
        a.i("F0 = F0 + F1");
    }
    // voice output
    let pan = Pan {
        gl: o(fm::GL),
        gr: o(fm::GR),
    };
    pan_acc(a, pan, "F1");
}

// ----------------------------------------------------------------------------- wavetable

/// Wavetable voice fields (SISD, one word each).
pub mod wt {
    pub const PHASE: usize = 0;
    pub const INC: usize = 1;
    pub const F0: usize = 2;
    pub const F1: usize = 3;
    pub const FF: usize = 4;
    pub const E: usize = 5;
    pub const ENV: usize = 6;
    pub const LEVEL: usize = 12;
    pub const VSENS: usize = 13;
    pub const VEL: usize = 14;
    pub const GATE: usize = 15;
    pub const GL: usize = 16;
    pub const GR: usize = 17;
    pub const N: usize = 20;
}

/// A wavetable bank laid out for blocks of `n` frames.
#[derive(Clone, Copy)]
pub struct WtLayout<'b> {
    pub bank: &'b sound_ref::synth::WtBank,
    pub n: usize,
}

/// State of a wavetable bank for block size `n`: frames alternate between blocks 2 and 3 so
/// that the two frame reads of a sample use the DM and PM buses on different blocks.
/// `[nvoices, 0, n, 1/n, voice blocks...]`.
// TRLC-LINKS: REQ-SND-201
pub fn wt_state(m: &mut dyn Mem, bank: &sound_ref::synth::WtBank, n: usize) -> u32 {
    wt_state_in(m, WtLayout { bank, n }, false)
}

/// Memory bank of frame `k`: DDR2 when `ext`, else alternating blocks 2 and 3.
// TRLC-LINKS: REQ-SND-201, REQ-SND-208
fn frame_bank(k: usize, ext: bool) -> u8 {
    if ext {
        4
    } else if k.is_multiple_of(2) {
        2
    } else {
        3
    }
}

/// One voice block of the wavetable state (`frames`: the frame addresses).
// TRLC-LINKS: REQ-SND-201
fn wt_voice(v: &sound_ref::synth::WtVoice, frames: &[u32]) -> [u32; wt::N] {
    let f1 = (v.frame + 1).min(frames.len() - 1);
    let e = &v.env;
    let mut b = [0u32; wt::N];
    let fl = |x: f32| x.to_bits();
    b[wt::PHASE] = fl(v.phase);
    b[wt::INC] = fl(v.inc);
    b[wt::F0] = frames[v.frame];
    b[wt::F1] = frames[f1];
    b[wt::FF] = fl(v.ff);
    b[wt::E] = fl(v.e);
    for (k, x) in [e.v, e.stage, e.kan, e.kdn, e.krn, e.sus]
        .iter()
        .enumerate()
    {
        b[wt::ENV + k] = fl(*x);
    }
    b[wt::LEVEL] = fl(v.level);
    b[wt::VSENS] = fl(v.vsens);
    b[wt::VEL] = fl(v.vel);
    b[wt::GATE] = fl(v.gate);
    b[wt::GL] = fl(v.gl);
    b[wt::GR] = fl(v.gr);
    b
}

/// [`wt_state`] with all frames in DDR2 when `ext`.
// TRLC-LINKS: REQ-SND-201, REQ-SND-208
pub fn wt_state_in(m: &mut dyn Mem, l: WtLayout, ext: bool) -> u32 {
    let (bank, n) = (l.bank, l.n);
    let frames: Vec<u32> = bank
        .table
        .iter()
        .enumerate()
        .map(|(k, f)| {
            // one guard sample (a copy of sample 0): the interpolation reads i + 1 unwrapped
            let mut w: Vec<u32> = f.iter().map(|x| x.to_bits()).collect();
            w.push(f[0].to_bits());
            m.alloc(frame_bank(k, ext), &w)
        })
        .collect();
    let mut w = vec![bank.v.len() as u32, 0, n as u32, (1.0 / n as f32).to_bits()];
    for v in &bank.v {
        w.extend(wt_voice(v, &frames));
    }
    m.alloc(1, &w)
}

/// Wavetable bank: `void wt_bank(state *s, const void *events, float *out_l, float *out_r,
/// int n)`, SISD per voice (voices read different table addresses, which SIMD cannot do).
// TRLC-LINKS: REQ-SND-201, REQ-SND-204
// ENGMODEL-LINKS: IF-SND-DSP-PROCESS-CALL, FLOW-SND-DSP-BLOCK-PROCESS, DO-SND-BLOCK-IO, DO-SND-DSP-STATE
pub fn wt_bank_asm() -> String {
    let mut a = Asm::new();
    a.raw(ABI_INC);
    a.i(".section .text");
    a.i(".global _wt_bank");
    a.label("_wt_bank");
    a.i("ENTER");
    a.i("I4 = R4");
    a.i("I2 = R12");
    a.i("R2 = DM(1, I6)"); // I1 through R2, not through its own DAG (PGR 6-15)
    a.i("I1 = R2");
    a.i("R0 = DM(2, I6)");
    // clear the outputs
    a.i("R1 = R1 - R1");
    a.i("I5 = I2");
    a.i("I0 = I1");
    let z = a.fresh("clr");
    a.i(format!("LCNTR = R0, DO {z} UNTIL LCE"));
    a.i("DM(I5, M6) = F1");
    a.label(&z);
    a.i("DM(I0, M6) = F1");
    a.i("R0 = DM(0, I4)");
    a.i("I3 = I4");
    a.i("MODIFY(I3, 4)");
    let ve = a.fresh("voice");
    a.i(format!("LCNTR = R0, DO {ve} UNTIL LCE"));
    wt_voice_control(&mut a);
    wt_samples(&mut a);
    a.label(&ve);
    a.i(format!("MODIFY(I3, {})", wt::N));
    a.i("LEAVE");
    a.text
}

/// Control rate of a wavetable voice: envelope and level (e -> F10, de -> F11), then its
/// sample-loop registers.
// TRLC-LINKS: REQ-SND-201
fn wt_voice_control(a: &mut Asm) {
    a.i("F15 = DM(3, I4)"); // 1/n
    a.i("F1 = 1.0");
    benv(
        a,
        EnvFields {
            e: wt::ENV,
            g: wt::GATE,
            stride: 1,
        },
    );
    a.i(format!("F0 = DM({}, I3)", wt::VSENS));
    a.i("F1 = 1.0");
    a.i("F2 = F1 - F0");
    a.i(format!("F3 = DM({}, I3)", wt::VEL));
    a.i("F3 = F0 * F3");
    a.i("F2 = F2 + F3");
    a.i(format!("F0 = DM({}, I3)", wt::LEVEL));
    a.i("F2 = F0 * F2");
    a.i("F10 = F4 * F2"); // e
    a.i("F11 = F5 * F2"); // de
    a.i(format!("F8 = DM({}, I3)", wt::PHASE));
    a.i(format!("F15 = DM({}, I3)", wt::INC));
    a.i(format!("F9 = DM({}, I3)", wt::FF));
    a.i(format!("R14 = DM({}, I3)", wt::F0));
    a.i(format!("R13 = DM({}, I3)", wt::F1));
    a.i(format!("F12 = DM({}, I3)", wt::GL));
}

/// The sample loop of a wavetable voice (two interpolated frames crossfaded), then its phase
/// and envelope written back.
// TRLC-LINKS: REQ-SND-201
fn wt_samples(a: &mut Asm) {
    a.i("I5 = I2");
    a.i("I9 = I1");
    a.i("R0 = DM(2, I4)");
    a.i("F7 = 2048.0");
    a.i("F6 = 1.0");
    let se = a.fresh("smp");
    a.i(format!("LCNTR = R0, DO {se} UNTIL LCE"));
    a.i("F0 = F8 * F7"); // pos
    a.i("R1 = TRUNC F0");
    a.i("F2 = FLOAT R1");
    a.i("R4 = R1 + R14");
    a.i("R5 = R1 + R13");
    a.i("I0 = R4");
    a.i("I8 = R5");
    a.i("F3 = F0 - F2"); // fr
    a.i("F10 = F10 + F11"); // e += de
    a.i("F4 = DM(I0, M6), F5 = PM(I8, M14)"); // a, c
    a.i("F1 = DM(I0, M6), F2 = PM(I8, M14)"); // b, d
    a.i("F1 = F1 - F4");
    a.i("F1 = F3 * F1");
    a.i("F4 = F4 + F1"); // s0
    a.i("F2 = F2 - F5");
    a.i("F2 = F3 * F2");
    a.i("F5 = F5 + F2"); // s1
    a.i("F5 = F5 - F4");
    a.i("F5 = F9 * F5");
    a.i("F4 = F4 + F5");
    a.i("F4 = F4 * F10"); // y
    a.i("F1 = F12 * F4");
    a.i("F0 = DM(I5, M5)");
    a.i("F0 = F0 + F1");
    a.i("DM(I5, M6) = F0");
    a.i(format!("F1 = DM({}, I3)", wt::GR));
    a.i("F1 = F1 * F4");
    a.i("F0 = PM(I9, M13)");
    a.i("F0 = F0 + F1");
    a.i("PM(I9, M14) = F0");
    a.i("F8 = F8 + F15");
    a.i("COMP(F8, F6)");
    a.label(&se);
    a.i("IF GE F8 = F8 - F6");
    a.i(format!("DM({}, I3) = F8", wt::PHASE));
    a.i(format!("DM({}, I3) = F10", wt::E));
}

// --------------------------------------------------------------- N-operator FM (6-op)

/// Field layout of an N-operator FM pair block.
#[derive(Clone, Copy, Debug)]
pub struct FmN {
    pub k: usize,
}

impl FmN {
    /// Operator i: phase, increment, level, velocity sensitivity, envelope (6).
    // TRLC-LINKS: REQ-SND-201
    pub fn op(self, i: usize) -> usize {
        10 * i
    }
    /// Modulation weight m[i][j], j > i.
    // TRLC-LINKS: REQ-SND-201
    pub fn m(self, i: usize, j: usize) -> usize {
        let k = self.k;
        10 * k + i * k - i * (i + 1) / 2 + (j - i - 1)
    }
    // TRLC-LINKS: REQ-SND-201
    fn after_m(self) -> usize {
        10 * self.k + self.k * (self.k - 1) / 2
    }
    // TRLC-LINKS: REQ-SND-201
    pub fn c(self, i: usize) -> usize {
        self.after_m() + i
    }
    // TRLC-LINKS: REQ-SND-201
    pub fn fb(self) -> usize {
        self.after_m() + self.k
    }
    // TRLC-LINKS: REQ-SND-201
    pub fn yfb(self) -> usize {
        self.fb() + 1
    }
    // TRLC-LINKS: REQ-SND-201
    pub fn vel(self) -> usize {
        self.fb() + 2
    }
    // TRLC-LINKS: REQ-SND-201
    pub fn gate(self) -> usize {
        self.fb() + 3
    }
    // TRLC-LINKS: REQ-SND-201
    pub fn gl(self) -> usize {
        self.fb() + 4
    }
    // TRLC-LINKS: REQ-SND-201
    pub fn gr(self) -> usize {
        self.fb() + 5
    }
    // TRLC-LINKS: REQ-SND-201
    pub fn e(self, i: usize) -> usize {
        self.fb() + 6 + i
    }
    // TRLC-LINKS: REQ-SND-201
    pub fn de(self, i: usize) -> usize {
        self.fb() + 6 + self.k + i
    }
    // TRLC-LINKS: REQ-SND-201
    pub fn y(self, i: usize) -> usize {
        self.fb() + 6 + 2 * self.k + i
    }
    // TRLC-LINKS: REQ-SND-201
    pub fn n(self) -> usize {
        self.fb() + 6 + 3 * self.k
    }
}

/// State of an N-operator FM bank for block size `n` (header as [`fm_state`]).
// TRLC-LINKS: REQ-SND-201
pub fn fmn_state(m: &mut dyn Mem, bank: &sound_ref::synth::FmNBank, n: usize) -> u32 {
    let k = bank.v[0].ph.len();
    let l = FmN { k };
    let acc_l = m.alloc(1, &vec![0; 2 * n]);
    let acc_r = m.alloc(1, &vec![0; 2 * n]);
    let inv = (1.0 / n as f32).to_bits();
    let mut w = vec![
        (bank.v.len() / 2) as u32,
        acc_l,
        acc_r,
        n as u32,
        inv,
        inv,
        0,
        0,
    ];
    let fields = |v: &sound_ref::synth::FmNVoice| -> Vec<f32> {
        let mut o = vec![0f32; l.n()];
        for i in 0..k {
            let e = &v.env[i];
            let b = l.op(i);
            o[b..b + 10].copy_from_slice(&[
                v.ph[i], v.inc[i], v.level[i], v.vsens[i], e.v, e.stage, e.kan, e.kdn, e.krn, e.sus,
            ]);
            for j in i + 1..k {
                o[l.m(i, j)] = v.m[i][j];
            }
            o[l.c(i)] = v.c[i];
        }
        o[l.fb()] = v.fb;
        o[l.yfb()] = v.yfb;
        o[l.vel()] = v.vel;
        o[l.gate()] = v.gate;
        o[l.gl()] = v.gl;
        o[l.gr()] = v.gr;
        o
    };
    for p in bank.v.chunks(2) {
        let (a, b) = (fields(&p[0]), fields(&p[1]));
        for q in 0..l.n() {
            w.push(a[q].to_bits());
            w.push(b[q].to_bits());
        }
    }
    m.alloc(1, &w)
}

/// N-operator FM bank `_fmn_bank(state, events, out_l, out_r, n)`; operator outputs, phases
/// and envelope values live in the pair block, so the register use does not grow with N.
// TRLC-LINKS: REQ-SND-201
pub fn fmn_bank_asm(k: usize) -> String {
    fmn_bank_asm_for(k, None)
}

/// [`fmn_bank_asm`] specialised for one algorithm `(m, c)` shared by all voices of the bank
/// (a patch): only the nonzero modulation terms and carriers are computed (the general
/// kernel adds exact zeros for the others, so the result is identical), and the operator
/// phases stay in registers (F8.. for up to 6 operators).
// TRLC-LINKS: REQ-SND-201
// ENGMODEL-LINKS: IF-SND-DSP-PROCESS-CALL, FLOW-SND-DSP-BLOCK-PROCESS, DO-SND-BLOCK-IO, DO-SND-DSP-STATE
pub fn fmn_bank_asm_for(k: usize, alg: Option<&(Vec<Vec<f32>>, Vec<f32>)>) -> String {
    let g = FmnGen { l: FmN { k }, alg };
    let mut a = Asm::new();
    a.raw(ABI_INC);
    let c = sound_ref::synth::SIN_C;
    a.floats(".data", "fmn_sinc", &[c[4], c[3], c[2], c[1], c[0]]);
    // + BDCST1: I1 table loads reach both lanes
    let pe = fm_entry(&mut a, "_fmn_bank", 0x200000 | 0x800000 | 0x1000000);
    a.i("F15 = DM(4, I4)");
    for i in 0..k {
        op_control(&mut a, g.l, i);
    }
    g.load_phases(&mut a);
    a.i("F6 = 0.25");
    a.i("F7 = 0.5");
    a.i("B1 = fmn_sinc");
    a.i("L1 = 5");
    a.i("I5 = PM(1, I12)");
    a.i("I0 = PM(2, I12)");
    a.i("R0 = DM(3, I4)");
    let se = a.fresh("smp");
    a.i(format!("LCNTR = R0, DO {se} UNTIL LCE"));
    for i in 0..k {
        g.env_step(&mut a, i);
    }
    for i in (0..k).rev() {
        g.operator(&mut a, i);
    }
    // phases
    a.i("F2 = 1.0");
    for i in 0..k {
        g.phase_step(&mut a, i);
    }
    g.carriers(&mut a);
    let pan = Pan {
        gl: o(g.l.gl()),
        gr: o(g.l.gr()),
    };
    pan_acc(&mut a, pan, "F1");
    a.label(&se);
    a.i("DM(I0, M4) = F1");
    g.store_phases(&mut a);
    a.label(&pe);
    a.i(format!("MODIFY(I3, {})", 2 * g.l.n()));
    a.i("BIT CLR MODE1 0xA00000");
    a.i("L1 = 0"); // I1 is the right-channel pointer below
    a.i("NOP");
    sum_lanes(&mut a);
    a.text
}

/// An N-operator FM kernel: the pair block layout and, for a specialised kernel, the
/// algorithm `(m, c)`.
struct FmnGen<'a> {
    l: FmN,
    alg: Option<&'a (Vec<Vec<f32>>, Vec<f32>)>,
}

impl FmnGen<'_> {
    /// Whether the modulation term m[i][j] is computed (always in the general kernel).
    // TRLC-LINKS: REQ-SND-201
    fn use_m(&self, i: usize, j: usize) -> bool {
        self.alg.is_none_or(|(m, _)| m[i][j] != 0.0)
    }

    // TRLC-LINKS: REQ-SND-201
    fn use_c(&self, i: usize) -> bool {
        self.alg.is_none_or(|(_, c)| c[i] != 0.0)
    }

    /// The register holding operator `i`'s phase in a specialised kernel (F8..).
    // TRLC-LINKS: REQ-SND-201
    fn ph_reg(&self, i: usize) -> Option<String> {
        (self.alg.is_some() && self.l.k <= 6).then(|| format!("F{}", 8 + i))
    }

    /// The phases held in registers: (register, field offset).
    // TRLC-LINKS: REQ-SND-201
    fn phase_regs(&self) -> Vec<(String, usize)> {
        (0..self.l.k)
            .filter_map(|i| self.ph_reg(i).map(|r| (r, o(self.l.op(i)))))
            .collect()
    }

    // TRLC-LINKS: REQ-SND-201
    fn load_phases(&self, a: &mut Asm) {
        for (r, f) in self.phase_regs() {
            a.i(format!("{r} = DM({f}, I3)"));
        }
    }

    // TRLC-LINKS: REQ-SND-201
    fn store_phases(&self, a: &mut Asm) {
        for (r, f) in self.phase_regs() {
            a.i(format!("DM({f}, I3) = {r}"));
        }
    }

    /// Envelope of operator `i` advanced by its per-sample increment.
    // TRLC-LINKS: REQ-SND-201
    fn env_step(&self, a: &mut Asm, i: usize) {
        let l = self.l;
        a.i(format!("F4 = DM({}, I3)", o(l.e(i))));
        a.i(format!("F5 = DM({}, I3)", o(l.de(i))));
        a.i("F4 = F4 + F5");
        a.i(format!("DM({}, I3) = F4", o(l.e(i))));
    }

    /// Operator `i`: phase plus feedback (the last operator) and modulation terms, sine,
    /// envelope; output stored in its y field.
    // TRLC-LINKS: REQ-SND-201
    fn operator(&self, a: &mut Asm, i: usize) {
        let l = self.l;
        let last = i == l.k - 1;
        match self.ph_reg(i) {
            Some(r) => a.i(format!("F0 = PASS {r}")),
            None => a.i(format!("F0 = DM({}, I3)", o(l.op(i)))),
        }
        if last {
            self.term(a, l.fb(), l.yfb());
        }
        for j in (i + 1..l.k).rev().filter(|&j| self.use_m(i, j)) {
            self.term(a, l.m(i, j), l.y(j));
        }
        sin2pi_fast(a);
        a.i(format!("F4 = DM({}, I3)", o(l.e(i))));
        a.i("F1 = F1 * F4");
        a.i(format!("DM({}, I3) = F1", o(l.y(i))));
        if last {
            a.i(format!("DM({}, I3) = F1", o(l.yfb())));
        }
    }

    /// `F0 += field(w) * field(y)`.
    // TRLC-LINKS: REQ-SND-201
    fn term(&self, a: &mut Asm, w: usize, y: usize) {
        a.i(format!("F4 = DM({}, I3)", o(w)));
        a.i(format!("F5 = DM({}, I3)", o(y)));
        a.i("F4 = F4 * F5");
        a.i("F0 = F0 + F4");
    }

    /// Phase of operator `i` advanced and wrapped (F2 = 1.0).
    // TRLC-LINKS: REQ-SND-201
    fn phase_step(&self, a: &mut Asm, i: usize) {
        let l = self.l;
        match self.ph_reg(i) {
            Some(r) => {
                a.i(format!("F4 = DM({}, I3)", o(l.op(i) + 1)));
                a.i(format!("{r} = {r} + F4"));
                a.i(format!("COMP({r}, F2)"));
                a.i(format!("IF GE {r} = {r} - F2"));
            }
            None => {
                a.i(format!("F0 = DM({}, I3)", o(l.op(i))));
                a.i(format!("F4 = DM({}, I3)", o(l.op(i) + 1)));
                a.i("F0 = F0 + F4");
                a.i("COMP(F0, F2)");
                a.i("IF GE F0 = F0 - F2");
                a.i(format!("DM({}, I3) = F0", o(l.op(i))));
            }
        }
    }

    /// The voice output -> F0 (the general kernel adds every term; a specialised one only the
    /// carriers).
    // TRLC-LINKS: REQ-SND-201
    fn carriers(&self, a: &mut Asm) {
        let l = self.l;
        let carriers: Vec<usize> = (0..l.k).filter(|&i| self.use_c(i)).collect();
        for (n, &i) in carriers.iter().enumerate() {
            a.i(format!("F4 = DM({}, I3)", o(l.c(i))));
            a.i(format!("F5 = DM({}, I3)", o(l.y(i))));
            if n == 0 {
                a.i("F0 = F4 * F5");
            } else {
                a.i("F4 = F4 * F5");
                a.i("F0 = F0 + F4");
            }
        }
    }
}

/// Wavetable frame cache driver `void wt_cache(ctx *c)`, run before `wt_bank` every block:
/// maps every voice's two frames (frame, min(frame + 1, last)) to S direct-mapped internal
/// slots of `WT_LEN + 1` words (slot = frame & (S - 1)), fetching missing frames from DDR2
/// with one EP DMA chain (started and waited for), and writes the voice's F0/F1 pointers.
/// A slot already claimed in this block by another frame leaves that voice reading the frame
/// from DDR2 directly, so the output never depends on the cache size.
/// ctx: [0] voices [1] S - 1 [2] block stamp [3] tags (S) [4] stamps (S) [5] slots
/// [6] slot words [7] DDR2 frame 0 [8] last frame [9] TCB pool [10] first TCB pointer,
/// then per voice: [voice state] [frame].
// TRLC-LINKS: REQ-SND-208
// ENGMODEL-LINKS: IF-SND-DSP-STREAM-DRIVER, FLOW-SND-DSP-BLOCK-PROCESS, DO-SND-DSP-DDR2-BLOCK
pub fn wt_cache_asm() -> String {
    wt_cache_asm_mode(false)
}

/// [`wt_cache_asm`] without waiting (`_wt_cache2`): a missing frame is read from DDR2 for
/// that block while EP DMA fills its slot in the background (a slot filled in this block is
/// not used before the next one; the next call waits for the chain, which normally finished
/// during the block's processing). Same context; the stamps array holds 2 S + 2 words
/// ([`wt_cached`] allocates them): claim stamps, fill stamps, and the chain end to restore.
// TRLC-LINKS: REQ-SND-208, REQ-SND-209
// ENGMODEL-LINKS: IF-SND-DSP-STREAM-DRIVER, FLOW-SND-DSP-BLOCK-PROCESS, DO-SND-DSP-DDR2-BLOCK, SM-SND-DSP-STREAM
pub fn wt_cache2_asm() -> String {
    wt_cache_asm_mode(true)
}

// TRLC-LINKS: REQ-SND-208, REQ-SND-209, REQ-SND-204
fn wt_cache_asm_mode(overlap: bool) -> String {
    let c = WtCache { overlap };
    let mut a = Asm::new();
    a.raw(ABI_INC);
    a.i(".section .text");
    let entry = if overlap { "_wt_cache2" } else { "_wt_cache" };
    a.i(format!(".global {entry}"));
    a.label(entry);
    a.i("ENTER");
    a.i("I4 = R4");
    if overlap {
        restore_chain_end(&mut a);
    }
    cache_regs(&mut a);
    let lv = a.fresh("wcv");
    a.i(format!("LCNTR = R0, DO {lv} UNTIL LCE"));
    a.i("R7 = DM(0, I3)"); // I1 through R7 (not through I3, its own DAG, PGR 6-15)
    a.i("I1 = R7");
    a.i("R7 = DM(1, I3)");
    a.i("R3 = PASS R7");
    c.frame(&mut a, wt::F0);
    a.i("R3 = R7 + 1");
    a.i("COMP(R3, R15)");
    a.i("IF GT R3 = PASS R15");
    c.frame(&mut a, wt::F1);
    a.label(&lv);
    a.i("MODIFY(I3, 2)");
    c.start_chain(&mut a);
    a.i("LEAVE");
    a.text
}

/// `_wt_cache2` entry: waits for the previous chain, then restores its last TCB's link.
// TRLC-LINKS: REQ-SND-208, REQ-SND-209
// ENGMODEL-LINKS: SM-SND-DSP-STREAM, STATE-SND-DSP-STREAM-IN-FLIGHT, STATE-SND-DSP-STREAM-DONE, TR-SND-DSP-STREAM-WAIT-RESTART, TR-SND-DSP-STREAM-FINISH, EVT-SND-DSP-STREAM-CALL, EVT-SND-DSP-CHAIN-DONE
fn restore_chain_end(a: &mut Asm) {
    let w = a.fresh("wcw2");
    let nr = a.fresh("wcnr");
    a.label(&w);
    a.i("R0 = DM(0x180B)");
    a.i("BTST R0 BY 20");
    a.i(format!("IF NOT SZ JUMP {w}"));
    a.comment("the previous chain is done: restore its last TCB's link");
    a.i("R0 = DM(1, I4)");
    a.i("R0 = R0 + 1");
    a.i("R13 = PASS R0"); // S
    a.i("R0 = R0 + R0");
    a.i("R1 = DM(4, I4)");
    a.i("R0 = R0 + R1"); // stamps + 2 S: saved TCB address, link
    a.i("I0 = R0");
    a.i("NOP");
    a.i("R0 = DM(0, I0)");
    a.i("R0 = PASS R0");
    a.i(format!("IF EQ JUMP {nr}"));
    a.i("I5 = R0");
    a.i("R1 = DM(1, I0)");
    a.i("DM(0, I5) = R1");
    a.i("R0 = 0");
    a.i("DM(0, I0) = R0");
    a.label(&nr);
    a.i("NOP");
}

/// The block stamp advanced and the context words into registers; I2 = the TCB pool, I3 at
/// the first voice, R0 = voices.
// TRLC-LINKS: REQ-SND-208, REQ-SND-204
fn cache_regs(a: &mut Asm) {
    a.i("R2 = DM(2, I4)");
    a.i("R2 = R2 + 1");
    a.i("DM(2, I4) = R2");
    a.i("R1 = DM(1, I4)");
    a.i("R8 = DM(3, I4)");
    a.i("R9 = DM(4, I4)");
    a.i("R10 = DM(5, I4)");
    a.i("R11 = DM(6, I4)");
    a.i("R12 = DM(7, I4)");
    a.i("R15 = DM(8, I4)");
    a.i("R14 = DM(9, I4)"); // I2 through R14 (not through I4, its own DAG, PGR 6-15)
    a.i("I2 = R14");
    a.i("R14 = 0");
    a.i("R0 = DM(0, I4)");
    a.i("I3 = I4");
    a.i("MODIFY(I3, 11)");
}

/// The frame cache driver, waiting for its chain or overlapping it (`overlap`).
#[derive(Clone, Copy)]
struct WtCache {
    overlap: bool,
}

/// Labels of one frame lookup.
struct FrameLabels {
    hit: String,
    ext: String,
    done: String,
    chk: String,
    claim: String,
}

impl WtCache {
    /// Maps the frame in R3 to its slot and writes the pointer into voice field `off` (I1):
    /// a hit, a load into the slot (a TCB appended), or the DDR2 frame directly.
    // TRLC-LINKS: REQ-SND-208
    fn frame(self, a: &mut Asm, off: usize) {
        let hit = a.fresh("wch");
        let ext = a.fresh("wce");
        let done = a.fresh("wcd");
        a.i("R4 = R3 AND R1"); // slot
        a.i("R5 = R8 + R4");
        a.i("I0 = R5");
        a.i("R6 = R9 + R4");
        a.i("I5 = R6");
        a.i("R5 = R11 * R4 (SSI)");
        a.i("R5 = R10 + R5"); // slot buffer
        let chk = a.fresh("wck");
        let claim = a.fresh("wcc");
        let lb = FrameLabels {
            hit,
            ext,
            done,
            chk,
            claim,
        };
        self.lookup(a, &lb);
        a.label(&lb.hit);
        a.i("DM(I5, M5) = R2");
        a.i(format!("DM({off}, I1) = R5"));
        a.i(format!("JUMP {}", lb.done));
        a.label(&lb.ext);
        a.i("R6 = R11 * R3 (SSI)");
        a.i("R6 = R6 + R12");
        a.i(format!("DM({off}, I1) = R6"));
        a.label(&lb.done);
        a.i("NOP");
    }

    /// Tag check, claim check, and the load of a missing frame into its slot.
    // TRLC-LINKS: REQ-SND-208
    fn lookup(self, a: &mut Asm, lb: &FrameLabels) {
        a.i("R6 = DM(I0, M5)");
        a.i("COMP(R6, R3)");
        let on_tag = if self.overlap { &lb.chk } else { &lb.hit };
        a.i(format!("IF EQ JUMP {on_tag}"));
        a.i("R6 = DM(I5, M5)");
        a.i("COMP(R6, R2)");
        a.i(format!("IF EQ JUMP {}", lb.ext));
        a.i("DM(I0, M5) = R3"); // load into the slot
        a.i("R6 = R11 * R3 (SSI)");
        a.i("R6 = R6 + R12");
        a.i("DM(2, I2) = R6");
        a.i("DM(5, I2) = R5");
        a.i("MODIFY(I2, 6)");
        a.i("R14 = R14 + 1");
        if self.overlap {
            overlap_fill(a, lb);
        }
    }

    /// Ends the TCB chain at its last TCB and starts it (then waits, without `overlap`).
    // TRLC-LINKS: REQ-SND-208, REQ-SND-209, REQ-SND-204
    // ENGMODEL-LINKS: SM-SND-DSP-STREAM, STATE-SND-DSP-STREAM-IN-FLIGHT, TR-SND-DSP-STREAM-START, TR-SND-DSP-STREAM-RESTART, TR-SND-DSP-STREAM-WAIT-RESTART, EVT-SND-DSP-STREAM-CALL
    fn start_chain(self, a: &mut Asm) {
        let end = a.fresh("wcx");
        let wait = a.fresh("wcw");
        a.i("R14 = PASS R14");
        a.i(format!("IF EQ JUMP {end}"));
        a.i("MODIFY(I2, -6)"); // last TCB: end the chain there
        a.i("R7 = DM(0, I2)");
        if self.overlap {
            a.i("R0 = R13 + R13");
            a.i("R0 = R0 + R9");
            a.i("I0 = R0");
            a.i("NOP");
            a.i("R0 = I2"); // through R0: I2 is not stored through I0, its own DAG (PGR 6-15)
            a.i("DM(0, I0) = R0"); // restored by the next call
            a.i("DM(1, I0) = R7");
        }
        a.i("R0 = 0");
        a.i("DM(0, I2) = R0");
        a.i("DM(0x180B) = R0");
        a.i("R0 = 5");
        a.i("DM(0x180B) = R0");
        a.i("R0 = DM(10, I4)");
        a.i("DM(0x1826) = R0");
        if !self.overlap {
            a.label(&wait);
            a.i("R0 = DM(0x180B)");
            a.i("BTST R0 BY 20");
            a.i(format!("IF NOT SZ JUMP {wait}"));
            a.i("DM(0, I2) = R7");
        }
        a.label(&end);
    }
}

/// With `overlap`: a frame filled in the background is read from DDR2 in this block (its
/// fill stamp set), and a slot filled in this block is not used before the next one.
// TRLC-LINKS: REQ-SND-208, REQ-SND-209
// ENGMODEL-LINKS: SM-SND-DSP-STREAM, STATE-SND-DSP-STREAM-IN-FLIGHT
fn overlap_fill(a: &mut Asm, lb: &FrameLabels) {
    // filled in the background: this block reads DDR2
    a.i("R6 = R9 + R4");
    a.i("R6 = R6 + R13");
    a.i("I0 = R6");
    a.i("NOP");
    a.i("DM(I0, M5) = R2");
    a.i(format!("JUMP {}", lb.claim));
    a.label(&lb.chk);
    a.comment("a slot filled in this block is not ready yet");
    a.i("R6 = R9 + R4");
    a.i("R6 = R6 + R13");
    a.i("I0 = R6");
    a.i("NOP");
    a.i("R6 = DM(I0, M5)");
    a.i("COMP(R6, R2)");
    a.i(format!("IF NE JUMP {}", lb.hit));
    a.label(&lb.claim);
    a.i("DM(I5, M5) = R2");
    a.i(format!("JUMP {}", lb.ext));
}

/// State for [`wt_bank_asm`] plus [`wt_cache_asm`]: frames in DDR2 (stride `WT_LEN + 1`, a
/// guard sample each), `slots` (a power of two) internal frame slots in bank 3. Returns
/// (wavetable state, cache context, address of voice 0's frame word in the context; voice i
/// at + 2 i).
// TRLC-LINKS: REQ-SND-201, REQ-SND-208
// ENGMODEL-LINKS: IF-SND-DSP-STREAM-DRIVER, FLOW-SND-DSP-BLOCK-PROCESS, DO-SND-DSP-DDR2-BLOCK, SM-SND-DSP-STREAM, STATE-SND-DSP-STREAM-IDLE
pub fn wt_cached(m: &mut dyn Mem, l: WtLayout, slots: usize) -> (u32, u32, u32) {
    assert!(slots.is_power_of_two());
    let bank = l.bank;
    let st = wt_state_in(m, l, true);
    let fw = sound_ref::synth::WT_LEN + 1;
    let ext = m.alloc(4, &ddr2_frames(bank));
    let tags = m.alloc(1, &vec![u32::MAX; slots]);
    // claim stamps, fill stamps (wt_cache2), saved chain end
    let stamps = m.alloc(1, &vec![0; 2 * slots + 2]);
    let sl = m.alloc(3, &vec![0; slots * fw]);
    let nv = bank.v.len();
    let pool = tcb_pool(m, 2 * nv, fw);
    let mut ctx = vec![
        nv as u32,
        slots as u32 - 1,
        0,
        tags,
        stamps,
        sl,
        fw as u32,
        ext,
        bank.table.len() as u32 - 1,
        pool,
        (pool + 5) & 0x7FFFF,
    ];
    for (i, v) in bank.v.iter().enumerate() {
        ctx.extend([st + 4 + (i * wt::N) as u32, v.frame as u32]);
    }
    let c = m.alloc(1, &ctx);
    (st, c, c + 12)
}

/// All frames of `bank`, each with its guard sample, as stored in DDR2.
// TRLC-LINKS: REQ-SND-201, REQ-SND-208
fn ddr2_frames(bank: &sound_ref::synth::WtBank) -> Vec<u32> {
    let mut all = Vec::new();
    for f in &bank.table {
        all.extend(f.iter().map(|x| x.to_bits()));
        all.push(f[0].to_bits());
    }
    all
}

/// A pool of `n` EP DMA TCBs (6 words, chained, `fw` words each): returns its address.
// TRLC-LINKS: REQ-SND-208
fn tcb_pool(m: &mut dyn Mem, n: usize, fw: usize) -> u32 {
    let pool = m.alloc(1, &vec![0; n * 6]);
    for t in 0..n {
        let a = pool + 6 * t as u32;
        let next = if t + 1 < n { (a + 6 + 5) & 0x7FFFF } else { 0 };
        m.write(a, &[next, 1, 0, fw as u32, 1, 0]);
    }
    pool
}
