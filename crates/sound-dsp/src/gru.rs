// ENGMODEL-OWNER-UNIT: FU-SND-DSP
//! Single-layer GRU amp models (`sound_ref::nam::Gru`, RTNeural/AIDA-X layout) on the SHARC,
//! generated like [`crate::lstm`] (SIMD semantics: PGR chapter 2 and 6). Per sample:
//!
//! 1. z and r rows: `(b_in + b_rec) + w x + U h`, pre-scaled by 1/2 (sigmoid via tanh),
//! 2. c rows: `gh = b_rec + U_c h` (kept apart, it is multiplied by r),
//! 3. tanh over z, r,
//! 4. `a = (b_in_c + w_c x) + r gh`, 5. tanh over a, 6. `h = z h + (1 - z) c`,
//! 7. output `b + w . h` (+ x).

use crate::asm::{Asm, ABI_INC};
use sound_ref::nam::Gru;

#[derive(Debug)]
pub struct GruKernel {
    /// Entries `_gru_process(x, y, n)` (static instance) and `_gru_run(ctx, x, y)`.
    pub asm: String,
    pub data_words: usize,
    pub code_words: usize,
}

/// z/r rows (scaled 1/2): per unit pair the summed bias pair, the input weight pair, then the
/// recurrent weight pairs.
// TRLC-LINKS: REQ-SND-210
fn zr_stream(m: &Gru) -> Vec<f32> {
    let h = m.hidden;
    let mut s = Vec::new();
    for j in 0..h {
        let rows = [2 * j, 2 * j + 1];
        s.extend(rows.map(|r| 0.5 * (m.b_in[r] + m.b_rec[r])));
        s.extend(rows.map(|r| 0.5 * m.w[r]));
        for c in 0..h {
            s.extend(rows.map(|r| 0.5 * m.u[r * h + c]));
        }
    }
    s
}

/// c rows, recurrent part only: per unit pair the recurrent bias pair, then the weight pairs.
// TRLC-LINKS: REQ-SND-210
fn c_stream(m: &Gru) -> Vec<f32> {
    let h = m.hidden;
    let mut sc = Vec::new();
    for j in 0..h / 2 {
        let rows = [2 * h + 2 * j, 2 * h + 2 * j + 1];
        sc.extend(rows.map(|r| m.b_rec[r]));
        for c in 0..h {
            sc.extend(rows.map(|r| m.u[r * h + c]));
        }
    }
    sc
}

/// Input part of c: (b_in, w) pairs per unit pair.
// TRLC-LINKS: REQ-SND-210
fn ic_stream(m: &Gru) -> Vec<f32> {
    let h = m.hidden;
    let mut ic = Vec::new();
    for j in 0..h / 2 {
        let rows = [2 * h + 2 * j, 2 * h + 2 * j + 1];
        ic.extend(rows.map(|r| m.b_in[r]));
        ic.extend(rows.map(|r| m.w[r]));
    }
    ic
}

/// Weight streams: z/r rows (scaled 1/2), c rows (recurrent part), c input part.
// TRLC-LINKS: REQ-SND-210
fn streams(m: &Gru) -> (Vec<f32>, Vec<f32>, Vec<f32>) {
    (zr_stream(m), c_stream(m), ic_stream(m))
}

/// Words of a GRU instance context: `[h, wzr, wzr length, wc, wc length, ic, head w,
/// head b pair, n]`.
pub const CTX_WORDS: usize = 9;

/// One GRU instance for the code of [`generate_shared`] (same hidden size and skip flag);
/// `_gru_run(ctx, x, y)` with block size `n`.
// TRLC-LINKS: REQ-SND-210
pub fn instance(mm: &mut dyn crate::blocks::Mem, m: &Gru, n: usize) -> u32 {
    let f = |v: &[f32]| -> Vec<u32> { v.iter().map(|x| x.to_bits()).collect() };
    let (s, sc, ic) = streams(m);
    let ha = mm.alloc(1, &vec![0; m.hidden]);
    let sa = mm.alloc(2, &f(&s));
    let sca = mm.alloc(2, &f(&sc));
    let ica = mm.alloc(2, &f(&ic));
    let hw = mm.alloc(2, &f(&m.head_w));
    let hb = mm.alloc(1, &f(&[m.head_b, m.head_b]));
    mm.alloc(
        1,
        &[
            ha,
            sa,
            s.len() as u32,
            sca,
            sc.len() as u32,
            ica,
            hw,
            hb,
            n as u32,
        ],
    )
}

/// The GRU code for `hidden` units (with or without skip), no weights: `_gru_run(ctx, x, y)`.
// TRLC-LINKS: REQ-SND-210, REQ-SND-207
// ENGMODEL-LINKS: SM-SND-DSP-INSTANCE, TR-SND-DSP-INST-ACTIVATE, TR-SND-DSP-INST-DEACTIVATE, STATE-SND-DSP-INST-ACTIVE
pub fn generate_shared(hidden: usize, skip: bool, bmax: usize) -> Result<GruKernel, String> {
    let mut k = generate(&Gru::random(hidden, 1, skip), bmax)?;
    k.asm = k
        .asm
        .replace(".global _gru_process;", ".local _gru_process;");
    Ok(k)
}

// TRLC-LINKS: REQ-SND-210
pub fn generate(m: &Gru, bmax: usize) -> Result<GruKernel, String> {
    let h = m.hidden;
    if !h.is_multiple_of(2) {
        return Err("hidden size must be even".into());
    }
    let mut a = Asm::new();
    a.raw(ABI_INC);
    let data = emit_data(&mut a, m, bmax);
    a.i(".section .text");
    let code_start = a.text.len();
    let e = crate::rnn::Entry {
        sym: "gr",
        entry: "gru",
        ctx_words: CTX_WORDS,
        process_note: "R4 = x, R8 = y, R12 = n: the static instance",
        run_note: "R4 = context, R8 = x, R12 = y",
    };
    crate::rnn::process_entry(&mut a, &e);
    let se = crate::rnn::run_entry(&mut a, &e);
    rows(&mut a, h);
    // 3. tanh over z, r
    a.i("I10 = gr_g");
    a.i("I11 = gr_g");
    a.i("L10 = 0");
    a.i("L11 = 0");
    tanh(&mut a, &h.to_string());
    candidate(&mut a, h);
    // 5. tanh(a)
    a.i("I10 = gr_t");
    a.i("I11 = gr_t");
    tanh(&mut a, &(h / 2).to_string());
    hidden(&mut a, h);
    // 7. output
    let head = crate::rnn::Head {
        h,
        hid: "DM(gr_cur)".into(),
        w: "DM(gr_cur + 6)".into(),
        b: "DM(gr_cur + 7)".into(),
        swap_note: false,
        skip: m.skip,
    };
    crate::rnn::head_out(&mut a, &head, &se);
    crate::rnn::copy_out(&mut a, "gr");
    let code_words = crate::asm::code_words(&a.text[code_start..]);
    Ok(GruKernel {
        asm: a.text,
        data_words: data,
        code_words,
    })
}

/// The static instance's data and the scratch buffers; returns the data words.
// TRLC-LINKS: REQ-SND-210
fn emit_data(a: &mut Asm, m: &Gru, bmax: usize) -> usize {
    let h = m.hidden;
    let mut data = 0usize;
    a.space(".bss", "gr_cond", 2 * bmax);
    a.space(".bss", "gr_y2", 2 * bmax);
    a.words(".data", "gr_n", &["0".into()]);
    a.words(".data", "gr_xy", &["0".into(), "0".into()]);
    a.space(".bss", "gr_h", h);
    a.space(".bss3", "gr_g", 3 * h);
    a.space(".bss3", "gr_t", h);
    data += 4 * bmax + 4 + h + 4 * h;
    crate::kern::tanh_tables(a, "gr_tc", "gr_tf");
    a.floats(".data", "gr_half", &[0.5, 0.5, 1.0, 1.0]);
    let (s, sc, ic) = streams(m);
    data += s.len() + sc.len() + ic.len() + h + 2;
    a.floats(".pmdata", "gr_wzr", &s);
    a.words(".data", "gr_wzrlen", &[s.len().to_string()]);
    a.floats(".pmdata", "gr_wc", &sc);
    a.words(".data", "gr_wclen", &[sc.len().to_string()]);
    a.floats(".pmdata", "gr_ic", &ic);
    a.floats(".pmdata", "gr_hw", &m.head_w);
    a.floats(".data", "gr_hb", &[m.head_b, m.head_b]);
    a.words(
        ".data",
        "gr_ctx0",
        &[
            "gr_h".into(),
            "gr_wzr".into(),
            s.len().to_string(),
            "gr_wc".into(),
            sc.len().to_string(),
            "gr_ic".into(),
            "gr_hw".into(),
            "gr_hb".into(),
            "0".into(),
        ],
    );
    a.space(".bss", "gr_cur", CTX_WORDS);
    data
}

/// 1. z, r rows; 2. c rows, recurrent part.
// TRLC-LINKS: REQ-SND-210
fn rows(a: &mut Asm, h: usize) {
    a.i("M1 = 1");
    a.i(format!("M2 = {}", -(h as i64 - 1)));
    a.i("M4 = 2");
    a.i("M8 = 2");
    a.i("L1 = 0");
    a.i("I1 = DM(gr_cur)");
    a.i("B8 = DM(gr_cur + 1)");
    a.i("L8 = DM(gr_cur + 2)");
    a.i("I3 = gr_g");
    a.i("L3 = 0");
    let zr = crate::mac::MacPairs {
        npairs: h,
        nin: h,
        with_x: true,
    };
    zr.emit(a);
    a.i("I1 = DM(gr_cur)");
    a.i("B8 = DM(gr_cur + 3)");
    a.i("L8 = DM(gr_cur + 4)");
    a.i(format!("I3 = gr_g + {}", 2 * h));
    let c = crate::mac::MacPairs {
        npairs: h / 2,
        nin: h,
        with_x: false,
    };
    c.emit(a);
}

/// 4. `a = (b_in + w x) + r gh` -> T.
// TRLC-LINKS: REQ-SND-210
fn candidate(a: &mut Asm, h: usize) {
    a.i("I1 = gr_half");
    a.i("F4 = DM(I1, M5)");
    a.i("F12 = DM(I1, M5)");
    a.i("F2 = DM(-2, I5)"); // x pair
    a.i(format!("I8 = gr_g + {h}")); // tr
    a.i(format!("I9 = gr_g + {}", 2 * h)); // gh
    a.i("I10 = DM(gr_cur + 5)");
    a.i("I11 = gr_t");
    a.i("L8 = 0");
    a.i("L9 = 0");
    a.i("L10 = 0");
    a.i("L11 = 0");
    a.i("M8 = 2");
    let e = a.fresh("cand");
    a.i(format!("LCNTR = {}, DO {e} UNTIL LCE", h / 2));
    a.i("F0 = PM(I8, M8)"); // tr
    a.i("F8 = F0 * F4, F1 = PM(I9, M8)"); // tr/2; gh
    a.i("F5 = F8 + F12, F9 = PM(I10, M8)"); // r; b_in
    a.i("F13 = F1 * F5, F6 = PM(I10, M8)"); // r gh; w
    a.i("F14 = F6 * F2");
    a.i("F9 = F9 + F14"); // b_in + w x
    a.i("F9 = F9 + F13");
    a.label(&e);
    a.i("PM(I11, M8) = F9");
}

/// 6. `h = z h + (1 - z) c`.
// TRLC-LINKS: REQ-SND-210
fn hidden(a: &mut Asm, h: usize) {
    a.i("I1 = gr_half");
    a.i("F4 = DM(I1, M5)");
    a.i("F12 = DM(I1, M5)");
    a.i("F15 = DM(2, I1)"); // 1.0
    a.i("I0 = gr_t");
    a.i("I8 = gr_g");
    a.i("I3 = DM(gr_cur)");
    a.i("I2 = DM(gr_cur)");
    a.i("M8 = 2");
    a.i("L2 = 0");
    let e = a.fresh("hid");
    a.i(format!("LCNTR = {}, DO {e} UNTIL LCE", h / 2));
    a.i("F0 = DM(I0, M4), F1 = PM(I8, M8)"); // c, tz
    a.i("F8 = F1 * F4, F3 = DM(I2, M4)"); // tz/2; h
    a.i("F5 = F8 + F12"); // z
    a.i("F9 = F5 * F3"); // z h
    a.i("F10 = F15 - F5"); // 1 - z
    a.i("F11 = F10 * F0");
    a.i("F9 = F9 + F11");
    a.label(&e);
    a.i("DM(I3, M4) = F9");
}

/// The tanh loop over `count` pairs (I10 -> I11).
// TRLC-LINKS: REQ-SND-210
fn tanh(a: &mut Asm, count: &str) {
    let l = crate::kern::TanhLoop {
        count,
        head: None,
        c: "gr_tc",
        f: "gr_tf",
    };
    crate::kern::tanh_loop(a, &l);
}
