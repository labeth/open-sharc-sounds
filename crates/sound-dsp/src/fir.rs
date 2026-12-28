// ENGMODEL-OWNER-UNIT: FU-SND-DSP
//! Direct-form FIR on the SHARC core: two outputs per instruction in SIMD (PEx y[t], PEy
//! y[t+1]); the coefficient is broadcast through I9 (MODE1 BDCST9, PGR 6-28) and the input
//! pair (x[t-k], x[t+1-k]) comes from one SIMD load, so each tap costs one instruction for
//! two outputs. The history is a linear buffer `[N-1 old samples | B new samples]`, shifted
//! once per block (one instruction per sample pair).

use crate::asm::{Asm, ABI_INC};

#[derive(Debug)]
pub struct FirKernel {
    /// Entry `_fir_process(x, y)`, B samples.
    pub asm: String,
    pub data_words: usize,
    pub code_words: usize,
}

// TRLC-LINKS: REQ-SND-213
pub fn generate(h: &[f32], b: usize) -> Result<FirKernel, String> {
    let n = h.len();
    if n < 2 || b < 2 || !b.is_multiple_of(2) {
        return Err("need N >= 2 taps and an even block".into());
    }
    let mut a = Asm::new();
    a.raw(ABI_INC);
    a.floats(".pmdata", "fir_h", &[h, &[0.0, 0.0]].concat());
    // history: N-1 old samples, B new, one spare (the pipelined loop reads one tap ahead)
    a.space(".bss", "fir_buf", n + b + 2);
    let data = n + 2 + n + b + 2;
    a.i(".section .text");
    let start = a.text.len();
    a.i(".global _fir_process");
    a.label("_fir_process");
    a.i("ENTER");
    // append the new block
    a.i("I0 = R4");
    a.i(format!("I1 = fir_buf + {}", n - 1));
    let e = a.fresh("in");
    a.i(format!("LCNTR = {b}, DO {e} UNTIL LCE"));
    a.i("F0 = DM(I0, M6)");
    a.label(&e);
    a.i("DM(I1, M6) = F0");
    output_pairs(&mut a, n, b);
    shift(&mut a, n, b);
    a.i("LEAVE");
    let code_words = crate::asm::code_words(&a.text[start..]);
    Ok(FirKernel {
        asm: a.text,
        data_words: data,
        code_words,
    })
}

/// The output pairs of a block of `b` (`n` taps), SIMD.
// TRLC-LINKS: REQ-SND-213
fn output_pairs(a: &mut Asm, n: usize, b: usize) {
    a.i(format!("BIT SET MODE1 {:#x}", 0x200000 | 0x400000));
    a.i("NOP");
    a.i("I2 = R8");
    a.i("M2 = 2");
    a.i("M0 = 2"); // next output pair: newest index + 2
    a.i("M9 = 1");
    a.i(format!("I4 = fir_buf + {}", n - 1));
    let oe = a.fresh("pair");
    let ie = a.fresh("tap");
    a.i(format!("LCNTR = {}, DO {oe} UNTIL LCE", b / 2));
    a.i("I0 = I4");
    a.i("I9 = fir_h");
    a.i("R8 = R8 - R8");
    a.i("F0 = DM(I0, M7), F4 = PM(I9, M9)");
    a.i("F12 = F0 * F4, F0 = DM(I0, M7), F4 = PM(I9, M9)");
    a.i(format!("LCNTR = {}, DO {ie} UNTIL LCE", n - 1));
    a.label(&ie);
    a.i("F12 = F0 * F4, F8 = F8 + F12, F0 = DM(I0, M7), F4 = PM(I9, M9)");
    a.i("F8 = F8 + F12");
    a.i("DM(I2, M2) = F8");
    a.label(&oe);
    a.i("MODIFY(I4, M0)");
}

/// Shift: keep the newest N-1 samples.
// TRLC-LINKS: REQ-SND-213
fn shift(a: &mut Asm, n: usize, b: usize) {
    a.i("BIT CLR MODE1 0x600000");
    a.i("NOP");
    a.i(format!("I0 = fir_buf + {b}"));
    a.i("I8 = fir_buf");
    let e = a.fresh("sh");
    a.i("F0 = DM(I0, M6)");
    a.i(format!("LCNTR = {}, DO {e} UNTIL LCE", n - 1));
    a.label(&e);
    a.i("PM(I8, M14) = F0, F0 = DM(I0, M6)");
}
