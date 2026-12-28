// ENGMODEL-OWNER-UNIT: FU-SND-DSP
//! Stacked LSTM amp models (NAM LSTM, RTNeural/GuitarML style with input skip) on the SHARC:
//! a generator emitting model-specific assembly (SIMD semantics: PGR chapter 2 and 6; cell
//! equations as in `sound_ref::nam::Lstm`, NeuralAmpModelerCore `lstm.cpp`).
//!
//! Per sample and layer:
//!
//! 1. gates `g = b + W [x; h]` for the 4H rows (gate order i, f, g, o), two rows per
//!    instruction in SIMD (rows 2j, 2j+1 of the same gate are units 2j, 2j+1), inputs
//!    broadcast; rows of i, f, o are pre-scaled by 1/2 (exact) so that one tanh pass gives
//!    every gate: sigmoid(v) = (tanh(v/2) + 1) / 2,
//! 2. tanh over the 4H gate values ([`crate::kern::tanh_loop`]),
//! 3. `c = f c + i g`,
//! 4. tanh over c,
//! 5. `h = o tanh(c)`.
//!
//! The hidden states of all layers are contiguous (`[h_0, h_1, ...]`), so layer l >= 1 reads
//! its input and its recurrent state as one broadcast stream `[h_(l-1), h_l]`. The output is
//! `b + w . h_last` (+ x with `skip`), summed in both PEs and combined with a PEx/PEy swap.

use crate::asm::{Asm, ABI_INC};
use sound_ref::nam::Lstm;

#[derive(Debug)]
pub struct LstmKernel {
    /// Entries `_ls_process(x, y, n)` (static instance) and `_ls_run(ctx, x, y)`.
    pub asm: String,
    pub data_words: usize,
    pub code_words: usize,
}

/// Gate scale of row `r` of 4H: 1/2 for i, f, o (sigmoid via tanh), 1 for g.
// TRLC-LINKS: REQ-SND-002
fn gate_scale(h: usize, r: usize) -> f32 {
    if (2 * h..3 * h).contains(&r) {
        1.0
    } else {
        0.5
    }
}

/// Gate weight stream of one layer (`h` hidden units).
// TRLC-LINKS: REQ-SND-002
fn layer_stream(l: &sound_ref::nam::LstmLayer, h: usize) -> Vec<f32> {
    let cols = l.input_size + h;
    let mut s = Vec::new();
    for j in 0..2 * h {
        let rows = [2 * j, 2 * j + 1];
        s.extend(rows.map(|r| l.b[r] * gate_scale(h, r)));
        for c in 0..cols {
            s.extend(rows.map(|r| l.w[r * cols + c] * gate_scale(h, r)));
        }
    }
    s
}

/// Gate weight streams per layer: per row pair (two units of one gate) the bias pair, then
/// the weight pairs over `[input, h]`; rows of i, f, o scaled by 1/2.
// TRLC-LINKS: REQ-SND-002
fn streams(m: &Lstm) -> Vec<Vec<f32>> {
    m.layers.iter().map(|l| layer_stream(l, m.hidden)).collect()
}

/// Words of an instance context for `layers` layers: `[h_l..., c_l..., w_l..., wlen_l...,
/// head w, head b pair, n]`.
// TRLC-LINKS: REQ-SND-002
pub fn ctx_words(layers: usize) -> usize {
    4 * layers + 3
}

/// One LSTM instance for the shared kernel ([`generate_shared`]) with the same layer count
/// and hidden size: allocates state and weights, returns the context (block size `n`).
/// Call `_ls_run(ctx, x, y)`.
// TRLC-LINKS: REQ-SND-002
pub fn instance(mm: &mut dyn crate::blocks::Mem, m: &Lstm, n: usize) -> u32 {
    let f = |v: &[f32]| -> Vec<u32> { v.iter().map(|x| x.to_bits()).collect() };
    let hs: Vec<f32> = m.layers.iter().flat_map(|l| l.h0.iter().copied()).collect();
    let ha = mm.alloc(1, &f(&hs));
    let mut ctx: Vec<u32> = (0..m.layers.len())
        .map(|l| ha + (l * m.hidden) as u32)
        .collect();
    for l in &m.layers {
        ctx.push(mm.alloc(1, &f(&l.c0)));
    }
    let st = streams(m);
    for s in &st {
        ctx.push(mm.alloc(2, &f(s)));
    }
    for s in &st {
        ctx.push(s.len() as u32);
    }
    ctx.push(mm.alloc(2, &f(&m.head_w)));
    ctx.push(mm.alloc(1, &f(&[m.head_b, m.head_b])));
    ctx.push(n as u32);
    mm.alloc(1, &ctx)
}

/// An LSTM architecture: `layers` x `hidden`, with or without the input skip (input size 1).
#[derive(Clone, Copy, Debug)]
pub struct LstmArch {
    pub layers: usize,
    pub hidden: usize,
    pub skip: bool,
}

impl LstmArch {
    // TRLC-LINKS: REQ-SND-002
    pub fn new(layers: usize, hidden: usize, skip: bool) -> LstmArch {
        LstmArch {
            layers,
            hidden,
            skip,
        }
    }
}

/// The LSTM code for models of architecture `arch` without weights: entry
/// `_ls_run(ctx, x, y)`.
// TRLC-LINKS: REQ-SND-002, REQ-SND-207
// ENGMODEL-LINKS: SM-SND-DSP-INSTANCE, TR-SND-DSP-INST-ACTIVATE, TR-SND-DSP-INST-DEACTIVATE, STATE-SND-DSP-INST-ACTIVE
pub fn generate_shared(arch: LstmArch, bmax: usize) -> Result<LstmKernel, String> {
    let m = Lstm::random(
        sound_ref::nam::LstmShape::mono(arch.layers, arch.hidden, arch.skip),
        1,
    );
    let mut k = generate(&m, bmax)?;
    // drop the static entry (the static data stays unused)
    k.asm = k.asm.replace(".global _ls_process;", ".local _ls_process;");
    Ok(k)
}

// TRLC-LINKS: REQ-SND-002
pub fn generate(m: &Lstm, bmax: usize) -> Result<LstmKernel, String> {
    let h = m.hidden;
    if !h.is_multiple_of(2) {
        return Err("hidden size must be even".into());
    }
    if m.input_size != 1 {
        return Err("input size must be 1".into());
    }
    let nl = m.layers.len();
    let mut a = Asm::new();
    a.raw(ABI_INC);
    let data = emit_data(&mut a, m, bmax);
    let sh = Shape { h, nl };
    a.i(".section .text");
    let code_start = a.text.len();
    let e = crate::rnn::Entry {
        sym: "ls",
        entry: "ls",
        ctx_words: ctx_words(nl),
        process_note: "R4 = x, R8 = y, R12 = frames (<= bmax): the static instance",
        run_note: "R4 = instance context, R8 = x, R12 = y; n in the context",
    };
    crate::rnn::process_entry(&mut a, &e);
    let sample_end = crate::rnn::run_entry(&mut a, &e);
    for li in 0..nl {
        sh.layer(&mut a, li);
    }
    // output: b + w . h_last (+ x)
    let head = crate::rnn::Head {
        h,
        hid: cur(nl - 1),
        w: cur(4 * nl),
        b: cur(4 * nl + 1),
        swap_note: true,
        skip: m.skip,
    };
    crate::rnn::head_out(&mut a, &head, &sample_end);
    crate::rnn::copy_out(&mut a, "ls");
    let code_words = crate::asm::code_words(&a.text[code_start..]);
    Ok(LstmKernel {
        asm: a.text,
        data_words: data,
        code_words,
    })
}

/// Word `k` of the current context.
// TRLC-LINKS: REQ-SND-002
fn cur(k: usize) -> String {
    format!("DM(ls_cur + {k})")
}

/// The data of the static instance and the scratch buffers; returns the data words.
// TRLC-LINKS: REQ-SND-002
fn emit_data(a: &mut Asm, m: &Lstm, bmax: usize) -> usize {
    let h = m.hidden;
    let nl = m.layers.len();
    let mut data = 0usize;
    a.space(".bss", "ls_cond", 2 * bmax);
    a.space(".bss", "ls_y2", 2 * bmax);
    a.words(".data", "ls_n", &["0".into()]);
    a.words(".data", "ls_xy", &["0".into(), "0".into()]);
    data += 4 * bmax + 4;
    let hs: Vec<f32> = m.layers.iter().flat_map(|l| l.h0.iter().copied()).collect();
    a.floats(".data", "ls_h", &hs);
    data += hs.len();
    for (li, l) in m.layers.iter().enumerate() {
        a.floats(".data", &format!("ls_c{li}"), &l.c0);
        data += h;
    }
    a.space(".bss3", "ls_g", 4 * h);
    a.space(".bss3", "ls_t", h);
    data += 5 * h;
    crate::kern::tanh_tables(a, "ls_tc", "ls_tf");
    a.floats(".data", "ls_half", &[0.5, 0.5]);
    for (li, sw) in streams(m).iter().enumerate() {
        data += sw.len();
        a.floats(".pmdata", &format!("ls_w{li}"), sw);
        a.words(".data", &format!("ls_wlen{li}"), &[sw.len().to_string()]);
    }
    a.floats(".pmdata", "ls_hw", &m.head_w);
    a.floats(".data", "ls_hb", &[m.head_b, m.head_b]);
    data += h + 2;
    // the static instance's context and the current-instance pointer table
    a.words(".data", "ls_ctx0", &static_ctx(m));
    a.space(".bss", "ls_cur", ctx_words(nl));
    data += 2 * ctx_words(nl);
    data
}

/// The static instance's context (see [`ctx_words`]).
// TRLC-LINKS: REQ-SND-002
fn static_ctx(m: &Lstm) -> Vec<String> {
    let (h, nl) = (m.hidden, m.layers.len());
    let mut ctx: Vec<String> = (0..nl).map(|l| format!("ls_h + {}", l * h)).collect();
    ctx.extend((0..nl).map(|l| format!("ls_c{l}")));
    ctx.extend((0..nl).map(|l| format!("ls_w{l}")));
    ctx.extend(streams(m).iter().map(|v| v.len().to_string()));
    ctx.push("ls_hw".into());
    ctx.push("ls_hb".into());
    ctx.push("0".into());
    ctx
}

/// `h` hidden units, `nl` layers.
#[derive(Clone, Copy)]
struct Shape {
    h: usize,
    nl: usize,
}

impl Shape {
    /// One layer of one sample: gates, their tanh, the cell, tanh(c), the hidden state.
    // TRLC-LINKS: REQ-SND-002
    fn layer(self, a: &mut Asm, li: usize) {
        let h = self.h;
        self.gates(a, li);
        // 2. tanh of all gates
        a.i("I10 = ls_g");
        a.i("I11 = ls_g");
        a.i("L10 = 0");
        a.i("L11 = 0");
        tanh(a, &(2 * h).to_string());
        self.cell(a, li);
        // 4. tanh(c)
        a.i("I10 = ls_t");
        a.i("I11 = ls_t");
        tanh(a, &(h / 2).to_string());
        self.hidden(a, li);
    }

    /// 1. gates `b + W [x; h]` into G (layer 0: the input from the condition pair F2).
    // TRLC-LINKS: REQ-SND-002
    fn gates(self, a: &mut Asm, li: usize) {
        let (h, nl) = (self.h, self.nl);
        let nin = if li == 0 { h } else { 2 * h };
        a.i("M1 = 1");
        a.i(format!("M2 = {}", -(nin as i64 - 1)));
        a.i("M4 = 2");
        a.i("M8 = 2");
        a.i("L1 = 0");
        a.i(format!("I1 = {}", cur(if li == 0 { 0 } else { li - 1 })));
        a.i(format!("B8 = {}", cur(2 * nl + li)));
        a.i(format!("L8 = {}", cur(3 * nl + li)));
        a.i("I3 = ls_g");
        a.i("L3 = 0");
        let macs = crate::mac::MacPairs {
            npairs: 2 * h,
            nin,
            with_x: li == 0,
        };
        macs.emit(a);
    }

    /// 3. `c = f c + i g`, also into T.
    // TRLC-LINKS: REQ-SND-002
    fn cell(self, a: &mut Asm, li: usize) {
        let h = self.h;
        a.i("I1 = ls_half");
        a.i("F4 = DM(I1, M5)");
        a.i("F12 = DM(I1, M5)");
        a.i("I8 = ls_g");
        a.i(format!("I9 = ls_g + {h}"));
        a.i(format!("I10 = ls_g + {}", 2 * h));
        a.i("I11 = ls_t");
        a.i("L8 = 0");
        a.i("L9 = 0");
        a.i("L10 = 0");
        a.i("L11 = 0");
        a.i("M8 = 2");
        a.i(format!("I0 = {}", cur(self.nl + li)));
        a.i(format!("I3 = {}", cur(self.nl + li)));
        a.i("L0 = 0");
        a.i("L3 = 0");
        let e = a.fresh("cell");
        a.i(format!("LCNTR = {}, DO {e} UNTIL LCE", h / 2));
        a.i("F6 = DM(I0, M4), F0 = PM(I8, M8)"); // c, ti
        a.i("F8 = F0 * F4, F1 = PM(I9, M8)"); // ti/2, tf
        a.i("F9 = F1 * F4, F5 = F8 + F12, F2 = PM(I10, M8)"); // tf/2, i, tg
        a.i("F13 = F2 * F5, F1 = F9 + F12"); // i tg, f
        a.i("F14 = F1 * F6"); // f c
        a.i("F8 = F13 + F14");
        a.label(&e);
        a.i("DM(I3, M4) = F8, PM(I11, M8) = F8");
    }

    /// 5. `h = o tanh(c)`.
    // TRLC-LINKS: REQ-SND-002
    fn hidden(self, a: &mut Asm, li: usize) {
        let h = self.h;
        a.i("I1 = ls_half");
        a.i("F4 = DM(I1, M5)");
        a.i("F12 = DM(I1, M5)");
        a.i("I0 = ls_t");
        a.i(format!("I8 = ls_g + {}", 3 * h));
        a.i(format!("I3 = {}", cur(li)));
        a.i("M8 = 2");
        let e = a.fresh("hid");
        a.i(format!("LCNTR = {}, DO {e} UNTIL LCE", h / 2));
        a.i("F0 = DM(I0, M4), F1 = PM(I8, M8)");
        a.i("F8 = F1 * F4");
        a.i("F5 = F8 + F12");
        a.i("F9 = F0 * F5");
        a.label(&e);
        a.i("DM(I3, M4) = F9");
    }
}

/// The tanh loop over `count` pairs (I10 -> I11).
// TRLC-LINKS: REQ-SND-002
fn tanh(a: &mut Asm, count: &str) {
    let l = crate::kern::TanhLoop {
        count,
        head: None,
        c: "ls_tc",
        f: "ls_tf",
    };
    crate::kern::tanh_loop(a, &l);
}
