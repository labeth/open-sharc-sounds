// ENGMODEL-OWNER-UNIT: FU-SND-DSP
//! Code shared by the recurrent generators ([`crate::lstm`], [`crate::gru`]): the entries
//! that copy an instance context and run the per-sample loop, the output dot product and the
//! copy of the output pairs (SIMD semantics: PGR chapter 2 and 6).

use crate::asm::Asm;

const PE: u32 = 0x200000 | 0x800000 | 0x1000000; // PEYEN | BDCST1 | CBUFEN

/// The entries of a recurrent kernel: data symbols `<sym>_...`, entries `_<entry>_process`
/// and `_<entry>_run`, a context of `ctx_words` words (the last: the frame count), and the
/// entries' comments.
pub(crate) struct Entry<'a> {
    pub sym: &'a str,
    pub entry: &'a str,
    pub ctx_words: usize,
    pub process_note: &'a str,
    pub run_note: &'a str,
}

/// `_<entry>_process(x, y, n)`: the static instance through `_<entry>_run`.
// TRLC-LINKS: REQ-SND-002, REQ-SND-210
// ENGMODEL-LINKS: IF-SND-DSP-PROCESS-CALL, FLOW-SND-DSP-BLOCK-PROCESS, DO-SND-BLOCK-IO, DO-SND-DSP-STATE
pub(crate) fn process_entry(a: &mut Asm, e: &Entry) {
    let (s, en) = (e.sym, e.entry);
    a.i(format!(".global _{en}_process"));
    a.label(&format!("_{en}_process"));
    a.comment(e.process_note);
    a.i(format!("DM({s}_ctx0 + {}) = R12", e.ctx_words - 1));
    a.i("R12 = PASS R8");
    a.i("R8 = PASS R4");
    a.i(format!("JUMP _{en}_run (DB)"));
    a.i(format!("R4 = {s}_ctx0"));
    a.i("NOP");
}

/// `_<entry>_run(ctx, x, y)` up to the start of the per-sample loop: copies the context to
/// `<sym>_cur`, the input to condition pairs, then opens the sample loop with the input pair
/// in F2 (I5). Returns the sample loop's end label.
// TRLC-LINKS: REQ-SND-002, REQ-SND-210
// ENGMODEL-LINKS: IF-SND-DSP-PROCESS-CALL, FLOW-SND-DSP-BLOCK-PROCESS, DO-SND-BLOCK-IO, DO-SND-DSP-STATE, SM-SND-DSP-INSTANCE, STATE-SND-DSP-INST-ACTIVE, TR-SND-DSP-INST-PROCESS, EVT-SND-DSP-PROCESS, TR-SND-DSP-INST-ACTIVATE, TR-SND-DSP-INST-DEACTIVATE, EVT-SND-DSP-ACTIVATE, EVT-SND-DSP-DEACTIVATE
pub(crate) fn run_entry(a: &mut Asm, e: &Entry) -> String {
    let (s, en) = (e.sym, e.entry);
    a.i(format!(".global _{en}_run"));
    a.label(&format!("_{en}_run"));
    a.comment(e.run_note);
    a.i("ENTER");
    a.i("I0 = R4");
    a.i(format!("I1 = {s}_cur"));
    let ce = a.fresh("ctx");
    a.i(format!("LCNTR = {}, DO {ce} UNTIL LCE", e.ctx_words));
    a.i("R0 = DM(I0, M6)");
    a.label(&ce);
    a.i("DM(I1, M6) = R0");
    a.i("R4 = PASS R8");
    a.i("R8 = PASS R12");
    a.i(format!("R12 = DM({s}_cur + {})", e.ctx_words - 1));
    a.i(format!("DM({s}_n) = R12"));
    a.i(format!("DM({s}_xy) = R4"));
    a.i(format!("DM({s}_xy + 1) = R8"));
    a.i(format!("BIT SET MODE1 {PE:#x}"));
    a.i("NOP");
    cond_pairs(a, s);
    a.i(format!("I5 = {s}_cond"));
    a.i(format!("I15 = {s}_y2"));
    a.i("M12 = 2");
    a.i("L15 = 0");
    let sample_end = a.fresh("sample");
    a.i(format!("LCNTR = R12, DO {sample_end} UNTIL LCE"));
    a.i("F2 = DM(I5, M4)");
    sample_end
}

/// Condition pairs (x, x) of the R12 input samples (I1 = R4) into `<sym>_cond`.
// TRLC-LINKS: REQ-SND-002, REQ-SND-210
fn cond_pairs(a: &mut Asm, s: &str) {
    a.i("I1 = R4");
    a.i("L1 = 0");
    a.i(format!("I2 = {s}_cond"));
    a.i("M1 = 1");
    a.i("M4 = 2");
    let end = a.fresh("cond");
    a.i(format!("LCNTR = R12, DO {end} UNTIL LCE"));
    a.i("F0 = DM(I1, M1)");
    a.label(&end);
    a.i("DM(I2, M4) = F0");
}

/// The output `b + w . h` (+ x with `skip`) of `h` hidden units: `hid`, `w` and `b` are the
/// context words (`DM(...)`) holding the state, head weight and head bias pair addresses;
/// `swap_note` adds the comment on the PE swap.
pub(crate) struct Head {
    pub h: usize,
    pub hid: String,
    pub w: String,
    pub b: String,
    pub swap_note: bool,
    pub skip: bool,
}

/// The output of one sample, stored as a pair through I15, closing the sample loop
/// `sample_end`.
// TRLC-LINKS: REQ-SND-002, REQ-SND-210
pub(crate) fn head_out(a: &mut Asm, hd: &Head, sample_end: &str) {
    a.i(format!("I0 = {}", hd.hid));
    a.i(format!("I8 = {}", hd.w));
    a.i("M8 = 2");
    a.i("R8 = R8 - R8, F0 = DM(I0, M4), F4 = PM(I8, M8)");
    a.i("R12 = R12 - R12");
    let e = a.fresh("dot");
    a.i(format!("LCNTR = {}, DO {e} UNTIL LCE", hd.h / 2));
    a.label(&e);
    a.i("F12 = F0 * F4, F8 = F8 + F12, F0 = DM(I0, M4), F4 = PM(I8, M8)");
    a.i("F8 = F8 + F12");
    if hd.swap_note {
        a.comment("PEx/PEy swap (SIMD complementary move), then both PEs hold the sum");
    }
    a.i("R1 = S8");
    a.i("F8 = F8 + F1");
    a.i(format!("I4 = {}", hd.b));
    a.i("NOP");
    a.i("F1 = DM(0, I4)");
    a.i("F8 = F8 + F1");
    if hd.skip {
        a.i("F2 = DM(-2, I5)");
        a.i("F8 = F8 + F2");
    }
    a.label(sample_end);
    a.i("PM(I15, M12) = F8");
}

/// `y[t] = y2[2t]` (SISD) and the return.
// TRLC-LINKS: REQ-SND-002, REQ-SND-210
pub(crate) fn copy_out(a: &mut Asm, s: &str) {
    a.i(format!("BIT CLR MODE1 {:#x}", 0x200000 | 0x800000));
    a.i("NOP");
    a.i(format!("I0 = {s}_y2"));
    a.i(format!("I1 = DM({s}_xy + 1)"));
    a.i("L0 = 0");
    a.i("L1 = 0");
    a.i("M4 = 2");
    a.i(format!("R2 = DM({s}_n)"));
    let end = a.fresh("out");
    a.i(format!("LCNTR = R2, DO {end} UNTIL LCE"));
    a.i("F0 = DM(I0, M4)");
    a.label(&end);
    a.i("DM(I1, M6) = F0");
    a.i("LEAVE");
}
