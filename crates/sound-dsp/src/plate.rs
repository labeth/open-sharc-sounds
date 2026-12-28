// ENGMODEL-OWNER-UNIT: FU-SND-DSP
//! Plate reverb (J. Dattorro, "Effect Design Part 1", JAES 45(9), 1997, §"the plate reverb";
//! `sound_ref::fx::Plate`) as generated assembly.
//!
//! All twelve delay lines live in one circular buffer that rotates by one word per sample
//! (one pointer I5 with B5/L5, PGR 6-23). Line i owns the region `[s_i, s_i + len_i]` relative
//! to the pointer (one spare word between regions so that a line's oldest value is never
//! the word its neighbour writes in the same sample): its oldest value is at `p + s_i`, the
//! new value goes to `p + s_i + len_i`, and an output tap k samples back is at
//! `p + s_i + len_i - k`. Every access is `Ix = MODIFY(I5, offset)` (circular wrap from I5's
//! buffer) followed by a plain access; the address of the next access is formed one access
//! ahead in the other temporary register (I0/I3) so the DAG load latency (PGR 4-111) is
//! mostly hidden.
//!
//! Entry `void plate_process(state *unused, const float *in, float *out, int n)`; the state
//! is in the generated data sections (one instance per image unless renamed with
//! [`crate::asm::instance`]).

use crate::asm::{Asm, ABI_INC};
use sound_ref::fx::Plate;

#[derive(Debug)]
pub struct PlateKernel {
    pub asm: String,
    pub data_words: usize,
}

/// One memory access of the sample program.
#[derive(Clone, Copy)]
enum Acc {
    Read(i64, &'static str),
    Write(i64, &'static str),
}

impl Acc {
    // TRLC-LINKS: REQ-SND-200
    fn off(self) -> i64 {
        match self {
            Acc::Read(o, _) | Acc::Write(o, _) => o,
        }
    }
}

/// A sequence of (access, compute after it); the address of access k+1 is formed right
/// after access k.
struct Prog {
    steps: Vec<(Acc, Vec<String>)>,
}

impl Prog {
    // TRLC-LINKS: REQ-SND-200
    fn emit(&self, a: &mut Asm) {
        let regs = ["I0", "I3"];
        if let Some((acc, _)) = self.steps.first() {
            a.i(format!("I0 = MODIFY(I5, {})", acc.off()));
        }
        for (k, (acc, after)) in self.steps.iter().enumerate() {
            let r = regs[k % 2];
            match acc {
                Acc::Read(_, f) => a.i(format!("{f} = DM({r}, M5)")),
                Acc::Write(_, f) => a.i(format!("DM({r}, M5) = {f}")),
            }
            if let Some((next, _)) = self.steps.get(k + 1) {
                a.i(format!(
                    "{} = MODIFY(I5, {})",
                    regs[(k + 1) % 2],
                    next.off()
                ));
            }
            for s in after {
                a.i(s);
            }
        }
    }
}

// TRLC-LINKS: REQ-SND-200
fn v(s: &[&str]) -> Vec<String> {
    s.iter().map(|x| x.to_string()).collect()
}

/// Constant table of an instance: bw, decay, damp, dry, wet*0.6, input allpass gains (4),
/// tank gains -0.7 and 0.5, bandwidth state and the two damping states.
// TRLC-LINKS: REQ-SND-200
fn consts(p: &Plate) -> [f32; 14] {
    [
        p.bw,
        p.decay,
        p.damp,
        p.dry,
        p.wet * 0.6,
        0.75,
        0.75,
        0.625,
        0.625,
        -0.7,
        0.5,
        0.0,
        0.0,
        0.0,
    ]
}

/// Ring length (words) of a plate at the reference's sample rate.
// TRLC-LINKS: REQ-SND-200
pub fn ring_words(p: &Plate) -> usize {
    let (ap, tank) = p.lengths();
    ap.iter().chain(tank.iter().flatten()).map(|n| n + 1).sum()
}

/// One more plate instance for the code of [`generate`] (all plates share one code copy;
/// `_plate_run(ctx, in, out, n)`): allocates its ring and constants, returns the context.
// TRLC-LINKS: REQ-SND-200, REQ-SND-207
pub fn instance(m: &mut dyn crate::blocks::Mem, p: &Plate) -> u32 {
    let ring = m.alloc(1, &vec![0; ring_words(p)]);
    let k: Vec<u32> = consts(p).iter().map(|v| v.to_bits()).collect();
    let ka = m.alloc(1, &k);
    m.alloc(1, &[ring, ring, ka])
}

/// The plate code for instances shaped like `p` (same line lengths) without a static ring:
/// use [`instance`] contexts with `_plate_run`.
// TRLC-LINKS: REQ-SND-200, REQ-SND-207
pub fn generate_shared(p: &Plate) -> PlateKernel {
    generate_inner(p, false)
}

// TRLC-LINKS: REQ-SND-200
pub fn generate(p: &Plate) -> PlateKernel {
    generate_inner(p, true)
}

/// The ring layout: line `l` at `start[l]`, `len[l]` words (plus the spare), `total` words.
struct Ring {
    start: Vec<i64>,
    len: Vec<usize>,
    total: usize,
}

impl Ring {
    // TRLC-LINKS: REQ-SND-200
    fn new(p: &Plate) -> Ring {
        let (ap, tank) = p.lengths();
        let mut len: Vec<usize> = ap.clone();
        for s in tank.iter() {
            len.extend(s.iter());
        }
        let mut start = Vec::new();
        let mut total = 0usize;
        for &n in &len {
            start.push(total as i64);
            total += n + 1;
        }
        Ring { start, len, total }
    }

    // TRLC-LINKS: REQ-SND-200
    fn oldest(&self, l: usize) -> i64 {
        self.start[l]
    }

    // TRLC-LINKS: REQ-SND-200
    fn newest(&self, l: usize) -> i64 {
        self.start[l] + self.len[l] as i64
    }
}

/// Line index of tank line `i` of half `s`.
// TRLC-LINKS: REQ-SND-200
fn tl(s: usize, i: usize) -> usize {
    4 + 4 * s + i
}

/// The four input allpasses (the result in F11).
// TRLC-LINKS: REQ-SND-200
fn input_steps(r: &Ring, steps: &mut Vec<(Acc, Vec<String>)>) {
    for k in 0..4 {
        steps.push((
            Acc::Read(r.oldest(k), "F2"),
            vec![
                format!("F1 = DM({}, I4)", 5 + k),
                "F3 = F1 * F2".into(),
                "F3 = F0 - F3".into(),
            ],
        ));
        steps.push((
            Acc::Write(r.newest(k), "F3"),
            v(&["F3 = F1 * F3", "F0 = F2 + F3"]),
        ));
    }
    steps.last_mut().unwrap().1.push("F11 = PASS F0".into());
}

/// Tank half `s`: input plus the other half's back value (`back`), decay diffuser, delay,
/// damping, decay, second diffuser, delay.
// TRLC-LINKS: REQ-SND-200
fn tank_steps(r: &Ring, s: usize, steps: &mut Vec<(Acc, Vec<String>)>) {
    let back = if s == 0 { "F12" } else { "F13" };
    steps.last_mut().unwrap().1.extend([
        format!("F0 = F14 * {back}"),
        "F0 = F11 + F0".into(),
        "F1 = DM(9, I4)".into(),
    ]);
    steps.push((
        Acc::Read(r.oldest(tl(s, 0)), "F2"),
        v(&["F3 = F1 * F2", "F3 = F0 - F3"]),
    ));
    steps.push((
        Acc::Write(r.newest(tl(s, 0)), "F3"),
        v(&["F3 = F1 * F3", "F0 = F2 + F3"]),
    ));
    steps.push((Acc::Read(r.oldest(tl(s, 1)), "F2"), vec![]));
    steps.push((
        Acc::Write(r.newest(tl(s, 1)), "F0"),
        vec![
            format!("F3 = DM({}, I4)", 12 + s),
            "F3 = F3 - F2".into(),
            "F4 = DM(2, I4)".into(),
            "F3 = F4 * F3".into(),
            "F3 = F2 + F3".into(),
            format!("DM({}, I4) = F3", 12 + s),
            "F0 = F14 * F3".into(),
            "F1 = DM(10, I4)".into(),
        ],
    ));
    steps.push((
        Acc::Read(r.oldest(tl(s, 2)), "F2"),
        v(&["F3 = F1 * F2", "F3 = F0 - F3"]),
    ));
    steps.push((
        Acc::Write(r.newest(tl(s, 2)), "F3"),
        v(&["F3 = F1 * F3", "F0 = F2 + F3"]),
    ));
    steps.push((Acc::Write(r.newest(tl(s, 3)), "F0"), vec![]));
}

/// The output taps summed into F9.
// TRLC-LINKS: REQ-SND-200
fn tap_steps(r: &Ring, p: &Plate, steps: &mut Vec<(Acc, Vec<String>)>) {
    for (k, (s, i, at, sign)) in p.taps().into_iter().enumerate() {
        let op = if k == 0 {
            "F9 = PASS F2"
        } else if sign > 0.0 {
            "F9 = F9 + F2"
        } else {
            "F9 = F9 - F2"
        };
        steps.push((Acc::Read(r.newest(tl(s, i)) - at as i64, "F2"), v(&[op])));
    }
}

/// The per-sample access program. Registers: F8 = v, F11 = u, F14 = decay, F12/F13 = back
/// values, F9 = taps sum.
// TRLC-LINKS: REQ-SND-200
fn program(r: &Ring, p: &Plate) -> Prog {
    let mut steps: Vec<(Acc, Vec<String>)> = Vec::new();
    input_steps(r, &mut steps);
    steps.push((Acc::Read(r.oldest(tl(1, 3)), "F12"), vec![]));
    steps.push((
        Acc::Read(r.oldest(tl(0, 3)), "F13"),
        v(&["F14 = DM(1, I4)"]),
    ));
    for s in 0..2 {
        tank_steps(r, s, &mut steps);
    }
    tap_steps(r, p, &mut steps);
    Prog { steps }
}

// TRLC-LINKS: REQ-SND-200
fn generate_inner(p: &Plate, with_static: bool) -> PlateKernel {
    let r = Ring::new(p);
    let total = r.total;
    let mut a = Asm::new();
    a.raw(ABI_INC);
    a.space(".bss", "pl_ring", if with_static { total } else { 2 });
    // bw, decay, damp, dry, wet*0.6, gi[4], -0.7, 0.5, bw_z, damp_z[2]
    a.floats(".data", "pl_k", &consts(p));
    let data = total + 1 + 14;
    let prog = program(&r, p);
    a.words(
        ".data",
        "pl_ctx0",
        &["pl_ring".into(), "pl_ring".into(), "pl_k".into()],
    );
    a.words(".data", "pl_ctxp", &["0".into()]);
    a.i(".section .text");
    a.i(".global _plate_process");
    a.label("_plate_process");
    a.comment("the static instance: same arguments, context pl_ctx0");
    a.i("JUMP _plate_run (DB)");
    a.i("R4 = pl_ctx0");
    a.i("NOP");
    run_entry(&mut a, total);
    let end = a.fresh("pl");
    a.i(format!("LCNTR = R4, DO {end} UNTIL LCE"));
    sample(&mut a, &prog);
    a.label(&end);
    a.i("DM(I2, M6) = F0");
    a.i("I12 = DM(pl_ctxp)");
    a.i("NOP");
    a.i("PM(1, I12) = I5"); // I5 stored through DAG2
    a.i("L5 = 0");
    a.i("LEAVE");
    PlateKernel {
        asm: a.text,
        data_words: data,
    }
}

/// `_plate_run` up to the sample loop (ring of `total` words).
// TRLC-LINKS: REQ-SND-200, REQ-SND-204
// ENGMODEL-LINKS: IF-SND-DSP-PROCESS-CALL, FLOW-SND-DSP-BLOCK-PROCESS, DO-SND-BLOCK-IO, DO-SND-DSP-STATE
fn run_entry(a: &mut Asm, total: usize) {
    a.i(".global _plate_run");
    a.label("_plate_run");
    a.comment("R4 = context [ring, ring pointer, constants], R8 = in, R12 = out, n on the stack");
    a.i("ENTER");
    a.i("DM(pl_ctxp) = R4");
    // the context through I12 (DAG2): B5, I5 and I4 are not loaded through I4, their own
    // DAG (PGR 6-15, 9-13)
    a.i("I12 = R4");
    a.i("I1 = R8");
    a.i("I2 = R12");
    a.i("R4 = DM(1, I6)");
    a.i("B5 = PM(0, I12)");
    a.i(format!("L5 = {total}"));
    a.i("I5 = PM(1, I12)");
    a.i("I4 = PM(2, I12)");
    a.i("L0 = 0");
    a.i("L3 = 0");
}

/// One sample: bandwidth filter, the access program, dry + wet (the output in F0, stored by
/// the loop's last instruction).
// TRLC-LINKS: REQ-SND-200
fn sample(a: &mut Asm, prog: &Prog) {
    a.i("F8 = DM(I1, M6)");
    a.i("F9 = DM(11, I4)");
    a.i("F10 = DM(0, I4)");
    a.i("F0 = F8 - F9");
    a.i("F0 = F10 * F0");
    a.i("F0 = F9 + F0");
    a.i("DM(11, I4) = F0");
    prog.emit(a);
    a.i("F0 = DM(3, I4)");
    a.i("F0 = F0 * F8");
    a.i("F1 = DM(4, I4)");
    a.i("F1 = F1 * F9");
    a.i("F0 = F0 + F1");
    a.i("MODIFY(I5, 1)");
}
