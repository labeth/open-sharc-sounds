// ENGMODEL-OWNER-UNIT: FU-SND-DSP
//! Uniformly partitioned overlap-save convolution (UPOLS) on the SHARC, the algorithm of
//! `sound_ref::conv` step for step (Wefers 2015, ch. 4), as generated assembly for one
//! block size B (= partition size) and one IR.
//!
//! Per block of B samples:
//!
//! 1. pack the frame (previous block, current block) as B complex values (even samples real,
//!    odd imaginary),
//! 2. complex FFT of size B, radix-2 decimation in frequency: stages of span >= 2 in SIMD
//!    (PEx butterfly j, PEy butterfly j+1, real and imaginary parts in different memory
//!    blocks so every instruction does one DM and one PM access, PGR 4-110), the span-1 stage
//!    in SISD; the loop order per stage puts the longer of (butterflies per group, groups) in
//!    the inner hardware loop,
//! 3. real-spectrum split into the newest slot of the frequency-domain delay line (B+2
//!    slots, bit-reversed order: no reordering pass),
//! 4. complex multiply-accumulate over all partitions, two bins per instruction pair in SIMD,
//!    4 instructions per bin pair and partition (software-pipelined),
//! 5. merge to the conjugated half spectrum, decimation-in-time FFT (bit-reversed input),
//! 6. unpack the second half of the frame as the output block.

use crate::asm::{Asm, ABI_INC};
use sound_ref::conv::{split_pairs, split_twiddles, twiddles, Upols};

#[derive(Debug)]
pub struct ConvKernel {
    /// Entries `_cv_run(ctx, x, y)` and, with a static IR, `_cv_process(x, y)`; one block of
    /// B samples.
    pub asm: String,
    pub b: usize,
    pub partitions: usize,
    pub data_words: usize,
    pub code_words: usize,
}

const SIMD: u32 = 0x200000 | 0x1000000; // PEYEN | CBUFEN

#[derive(Clone, Copy, PartialEq)]
enum Fft {
    Dif,
    Dit,
}

/// Butterfly of a DIF stage (one SIMD butterfly pair per pass).
const DIF_BODY: &[&str] = &[
    "F8 = DM(I0, M0), F9 = PM(I8, M8)",               // ar, ai
    "F12 = DM(I1, M0), F13 = PM(I9, M8)",             // br, bi
    "F10 = F8 + F12, F0 = F8 - F12",                  // sr, dr
    "F11 = F9 + F13, F1 = F9 - F13, F4 = DM(I4, M4)", // si, di; wr
    "DM(I2, M0) = F10, F5 = PM(I12, M12)",            // ar' = sr; wi
    "F8 = F0 * F4, PM(I10, M8) = F11",                // dr wr; ai' = si
    "F13 = F1 * F5",                                  // di wi
    "F9 = F0 * F5, F10 = F8 - F13",                   // dr wi; br'
    "F15 = F1 * F4, DM(I3, M0) = F10",                // di wr
    "F11 = F9 + F15",                                 // bi'
    "PM(I11, M8) = F11",
];

/// Butterfly of a DIT stage.
const DIT_BODY: &[&str] = &[
    "F0 = DM(I1, M0), F1 = PM(I9, M8)",   // br, bi
    "F4 = DM(I4, M4), F9 = PM(I8, M8)",   // wr, ai
    "F8 = DM(I0, M0), F5 = PM(I12, M12)", // ar, wi
    "F10 = F0 * F4",                      // br wr
    "F13 = F1 * F5",                      // bi wi
    "F11 = F0 * F5, F10 = F10 - F13",     // br wi; tr
    "F15 = F1 * F4",                      // bi wr
    "F11 = F11 + F15",                    // ti
    "F12 = F8 + F10, F13 = F8 - F10",     // ar +- tr
    "F14 = F9 + F11, F15 = F9 - F11, DM(I2, M0) = F12",
    "DM(I3, M0) = F13, PM(I10, M8) = F14",
    "PM(I11, M8) = F15",
];

/// One SIMD radix-2 stage of span `h` (>= 2) over the n-point arrays `cv_zr`/`cv_zi`.
#[derive(Clone, Copy)]
struct Stage {
    kind: Fft,
    n: usize,
    h: usize,
}

impl Stage {
    // TRLC-LINKS: REQ-SND-003
    fn groups(self) -> usize {
        self.n / (2 * self.h)
    }

    /// Butterflies per group in the inner loop (else the groups).
    // TRLC-LINKS: REQ-SND-003
    fn j_inner(self) -> bool {
        self.h / 2 >= self.groups()
    }

    // TRLC-LINKS: REQ-SND-003
    fn emit(self, a: &mut Asm) {
        let h = self.h;
        let name = if self.kind == Fft::Dif { "DIF" } else { "DIT" };
        a.comment(&format!("{name:?} stage span {h}"));
        // data pointers: a read/write I0/I2 (re) I8/I10 (im); b read/write I1/I3, I9/I11
        a.i("I0 = cv_zr");
        a.i("I2 = cv_zr");
        a.i(format!("I1 = cv_zr + {h}"));
        a.i(format!("I3 = cv_zr + {h}"));
        a.i("I8 = cv_zi");
        a.i("I10 = cv_zi");
        a.i(format!("I9 = cv_zi + {h}"));
        a.i(format!("I11 = cv_zi + {h}"));
        if self.j_inner() {
            self.twiddles_circular(a);
        } else {
            self.twiddles_linear(a);
        }
        let (groups, jp) = (self.groups(), h / 2);
        let (outer, inner) = if self.j_inner() {
            (groups, jp)
        } else {
            (jp, groups)
        };
        let oe = a.fresh("so");
        let ie = a.fresh("si");
        a.i(format!("LCNTR = {outer}, DO {oe} UNTIL LCE"));
        a.i(format!("LCNTR = {inner}, DO {ie} UNTIL LCE"));
        let body = match self.kind {
            Fft::Dif => DIF_BODY,
            Fft::Dit => DIT_BODY,
        };
        let (last, head) = body.split_last().unwrap();
        for s in head {
            a.i(s);
        }
        a.label(&ie);
        a.i(last);
        self.advance(a, &oe);
    }

    /// Butterflies inner: the twiddles in circular buffers of `h` pairs.
    // TRLC-LINKS: REQ-SND-003
    fn twiddles_circular(self, a: &mut Asm) {
        let h = self.h;
        a.i(format!("B4 = cv_twr{h}"));
        a.i(format!("L4 = {h}"));
        a.i(format!("B12 = cv_twi{h}"));
        a.i(format!("L12 = {h}"));
        a.i("M0 = 2");
        a.i("M8 = 2");
        a.i(format!("M1 = {h}"));
        a.i(format!("M9 = {h}"));
        a.i("M4 = 2");
        a.i("M12 = 2");
    }

    /// Groups inner: one twiddle per inner loop, advanced between them.
    // TRLC-LINKS: REQ-SND-003
    fn twiddles_linear(self, a: &mut Asm) {
        let (h, n) = (self.h, self.n);
        a.i(format!("I4 = cv_twr{h}"));
        a.i("L4 = 0");
        a.i(format!("I12 = cv_twi{h}"));
        a.i("L12 = 0");
        a.i(format!("M0 = {}", 2 * h));
        a.i(format!("M8 = {}", 2 * h));
        a.i(format!("M1 = {}", 2 - n as i64));
        a.i(format!("M9 = {}", 2 - n as i64));
        a.i("M4 = 0");
        a.i("M12 = 0");
        a.i("M2 = 2");
        a.i("M10 = 2");
    }

    /// Between inner loops: data pointers jump, twiddles advance (groups-inner order); the
    /// outer loop ends at `oe`.
    // TRLC-LINKS: REQ-SND-003
    fn advance(self, a: &mut Asm, oe: &str) {
        for r in ["I0", "I1", "I2", "I3"] {
            a.i(format!("MODIFY({r}, M1)"));
        }
        a.i("MODIFY(I8, M9)");
        a.i("MODIFY(I9, M9)");
        a.i("MODIFY(I10, M9)");
        if self.j_inner() {
            a.label(oe);
            a.i("MODIFY(I11, M9)");
        } else {
            a.i("MODIFY(I11, M9)");
            a.i("MODIFY(I4, M2)");
            a.label(oe);
            a.i("MODIFY(I12, M10)");
        }
        a.i("L4 = 0");
        a.i("L12 = 0");
    }
}

/// The span-1 stage (w = 1, `a +- b`) in SISD.
// TRLC-LINKS: REQ-SND-003
fn stage_span1(a: &mut Asm, n: usize) {
    a.comment("span-1 stage (SISD)");
    a.i("BIT CLR MODE1 0x200000");
    a.i("NOP");
    a.i("I0 = cv_zr");
    a.i("I2 = cv_zr");
    a.i("I8 = cv_zi");
    a.i("I10 = cv_zi");
    let e = a.fresh("s1");
    a.i(format!("LCNTR = {}, DO {e} UNTIL LCE", n / 2));
    a.i("F8 = DM(I0, M6), F12 = PM(I8, M14)");
    a.i("F9 = DM(I0, M6), F13 = PM(I8, M14)");
    a.i("F10 = F8 + F9, F11 = F8 - F9");
    a.i("F14 = F12 + F13, F15 = F12 - F13, DM(I2, M6) = F10");
    a.i("DM(I2, M6) = F11, PM(I10, M14) = F14");
    a.label(&e);
    a.i("PM(I10, M14) = F15");
    a.i(format!("BIT SET MODE1 {:#x}", 0x200000));
    a.i("NOP");
}

// TRLC-LINKS: REQ-SND-003
pub fn generate(h: &[f32], b: usize) -> Result<ConvKernel, String> {
    generate_upto(h, b, 99)
}

/// Words of an instance context (`[xr, xi, fdl length, hr, hi, partitions, MAC jump, pe, po,
/// newest slot re, newest slot im, spare]`).
pub const CTX_WORDS: usize = 12;

/// One convolver instance for the shared kernel of [`generate_shared`]: allocates the
/// delay line, IR spectra and overlap halves and returns the context address. Call
/// `_cv_run(ctx, x, y)`.
// TRLC-LINKS: REQ-SND-003
pub fn instance(m: &mut dyn crate::blocks::Mem, h: &[f32], b: usize) -> u32 {
    let up = Upols::new(h, b);
    let np = up.partitions();
    let slot = b + 2;
    let xr = m.alloc(1, &vec![0; np * slot]);
    let xi = m.alloc(1, &vec![0; np * slot]);
    let mut hr: Vec<u32> = up.hr.concat().iter().map(|v| v.to_bits()).collect();
    let mut hi: Vec<u32> = up.hi.concat().iter().map(|v| v.to_bits()).collect();
    hr.extend(vec![0; slot]);
    hi.extend(vec![0; slot]);
    let hra = m.alloc(2, &hr);
    let hia = m.alloc(2, &hi);
    let pe = m.alloc(1, &vec![0; b / 2]);
    let po = m.alloc(1, &vec![0; b / 2]);
    let jump = (2 - ((np + 1) * slot) as i64) as u32;
    m.alloc(
        1,
        &[
            xr,
            xi,
            (np * slot) as u32,
            hra,
            hia,
            np as u32,
            jump,
            pe,
            po,
            xr,
            xi,
            0,
        ],
    )
}

/// A convolver instance whose IR arrives at run time: room for `max_taps` taps (zero
/// spectra until `_cv_load(ctx, taps, n)` fills them, n <= max_taps). Same context as
/// [`instance`].
// TRLC-LINKS: REQ-SND-206
// ENGMODEL-LINKS: IF-SND-DSP-RUNTIME-LOAD, FLOW-SND-DSP-RUNTIME-LOAD, DO-SND-DSP-STATE, SM-SND-DSP-INSTANCE, STATE-SND-DSP-INST-UNPLACED, STATE-SND-DSP-INST-PLACED, TR-SND-DSP-INST-RESERVE, EVT-SND-DSP-RESERVE
pub fn instance_runtime(m: &mut dyn crate::blocks::Mem, max_taps: usize, b: usize) -> u32 {
    instance(m, &vec![0.0; max_taps.max(1)], b)
}

/// The convolution code and shared scratch for block size `b`, without any IR: entry
/// `_cv_run(ctx, x, y)` with contexts from [`instance`], so one code copy serves any
/// number of IRs (each with its own length).
// TRLC-LINKS: REQ-SND-003, REQ-SND-206, REQ-SND-207
// ENGMODEL-LINKS: SM-SND-DSP-INSTANCE, TR-SND-DSP-INST-ACTIVATE, TR-SND-DSP-INST-DEACTIVATE, STATE-SND-DSP-INST-ACTIVE
pub fn generate_shared(b: usize) -> Result<ConvKernel, String> {
    generate_inner(None, b, 99)
}

/// [`generate`] returning after step `stop` (1 pack, 2 forward FFT, 3 split, 4 MAC,
/// 5 merge, 6 inverse FFT) for stage-by-stage checks.
// TRLC-LINKS: REQ-SND-003, REQ-SND-010
pub fn generate_upto(h: &[f32], b: usize, stop: u32) -> Result<ConvKernel, String> {
    generate_inner(Some(h), b, stop)
}

// TRLC-LINKS: REQ-SND-003
fn generate_inner(h: Option<&[f32]>, b: usize, stop: u32) -> Result<ConvKernel, String> {
    if !b.is_power_of_two() || b < 8 {
        return Err("block size must be a power of two >= 8".into());
    }
    let mut a = Asm::new();
    a.raw(ABI_INC);
    let mut data = work_arrays(&mut a, b);
    let np = match h {
        Some(h) => {
            let (np, words) = static_instance(&mut a, h, b);
            data += words;
            np
        }
        None => {
            data += load_scratch(&mut a, b);
            0
        }
    };
    data += twiddle_tables(&mut a, b);
    a.i(".section .text");
    let code_start = a.text.len();
    if h.is_some() {
        process_entry(&mut a);
    }
    let r = Run { b, stop };
    r.entry(&mut a);
    r.pack(&mut a);
    r.forward(&mut a);
    r.split(&mut a);
    r.mac(&mut a);
    r.merge(&mut a);
    r.inverse(&mut a);
    r.output(&mut a);
    if h.is_none() {
        cv_load(&mut a, b);
    }
    let code_words = crate::asm::code_words(&a.text[code_start..]);
    Ok(ConvKernel {
        asm: a.text,
        b,
        partitions: np,
        data_words: data,
        code_words,
    })
}

/// Work arrays: re in block 1 (DM), im in block 3 (PM); returns the data words.
// TRLC-LINKS: REQ-SND-003
fn work_arrays(a: &mut Asm, b: usize) -> usize {
    let slot = b + 2;
    a.space(".bss", "cv_zr", b);
    a.space(".bss3", "cv_zi", b);
    a.space(".bss", "cv_yr", slot);
    a.space(".bss3", "cv_yi", slot);
    a.words(".data", "cv_y", &["0".into()]);
    2 * b + 2 * slot + 2
}

/// The static instance's data for the IR `h` (block `b`); returns (partitions, data words).
// TRLC-LINKS: REQ-SND-003
fn static_instance(a: &mut Asm, h: &[f32], b: usize) -> (usize, usize) {
    let slot = b + 2;
    let up = Upols::new(h, b);
    let np = up.partitions();
    a.space(".bss", "cv_pe", b / 2);
    a.space(".bss", "cv_po", b / 2);
    a.space(".bss", "cv_xr", np * slot);
    a.space(".bss", "cv_xi", np * slot);
    let mut hr: Vec<f32> = up.hr.concat();
    let mut hi: Vec<f32> = up.hi.concat();
    hr.extend(vec![0.0; slot]);
    hi.extend(vec![0.0; slot]);
    a.floats(".pmdata", "cv_hr", &hr);
    a.floats(".pmdata", "cv_hi", &hi);
    a.words(
        ".data",
        "cv_ctx0",
        &[
            "cv_xr".into(),
            "cv_xi".into(),
            (np * slot).to_string(),
            "cv_hr".into(),
            "cv_hi".into(),
            np.to_string(),
            (2 - ((np + 1) * slot) as i64).to_string(),
            "cv_pe".into(),
            "cv_po".into(),
            "cv_xr".into(),
            "cv_xi".into(),
            "0".into(),
        ],
    );
    (np, b + 2 * np * slot + hr.len() + hi.len() + CTX_WORDS)
}

/// `_cv_load` scratch: a context, the zero-padded partition, its halves, x = 0, y; returns
/// the data words.
// TRLC-LINKS: REQ-SND-206
fn load_scratch(a: &mut Asm, b: usize) -> usize {
    a.space(".bss", "cv_lctx", CTX_WORDS);
    a.space(".bss", "cv_lbuf", b);
    a.space(".bss", "cv_lpe", b / 2);
    a.space(".bss", "cv_lpo", b / 2);
    a.space(".bss", "cv_lzero", b);
    a.space(".bss", "cv_ldummy", b);
    CTX_WORDS + 4 * b
}

/// FFT twiddles per stage span h (`w^(j n/(2h))`, j < h) and the split / merge twiddles per
/// position; returns the data words.
// TRLC-LINKS: REQ-SND-003
fn twiddle_tables(a: &mut Asm, b: usize) -> usize {
    let mut data = 0;
    let (wr, wi) = twiddles(b);
    let mut hh = 2;
    while hh < b {
        let step = b / (2 * hh);
        let r: Vec<f32> = (0..hh).map(|j| wr[j * step]).collect();
        let i: Vec<f32> = (0..hh).map(|j| wi[j * step]).collect();
        a.floats(".pmdata", &format!("cv_twr{hh}"), &r);
        a.floats(".pmdata", &format!("cv_twi{hh}"), &i);
        data += 2 * hh;
        hh *= 2;
    }
    let (s0, s1) = split_twiddles(b);
    let inv = 1.0 / b as f32;
    let m0: Vec<f32> = s0.iter().map(|v| v * inv).collect();
    let m1: Vec<f32> = s1.iter().map(|v| v * inv).collect();
    a.floats(".pmdata", "cv_s0", &s0);
    a.floats(".pmdata", "cv_s1", &s1);
    a.floats(".pmdata", "cv_m0", &m0);
    a.floats(".pmdata", "cv_m1", &m1);
    a.floats(".data", "cv_k", &[0.5, 0.5 * inv, -0.5 * inv, 0.0]);
    data + 4 * b + 4
}

/// `_cv_process(x, y)`: the static instance through `_cv_run`.
// TRLC-LINKS: REQ-SND-003
// ENGMODEL-LINKS: IF-SND-DSP-PROCESS-CALL, FLOW-SND-DSP-BLOCK-PROCESS, DO-SND-BLOCK-IO, DO-SND-DSP-STATE
fn process_entry(a: &mut Asm) {
    a.i(".global _cv_process");
    a.label("_cv_process");
    a.comment("R4 = x, R8 = y: the static instance");
    a.i("R12 = PASS R8");
    a.i("R8 = PASS R4");
    a.i("JUMP _cv_run (DB)");
    a.i("R4 = cv_ctx0");
    a.i("NOP");
}

/// `_cv_run` for block size `b`, returning after step `stop` (see [`generate_upto`]).
#[derive(Clone, Copy)]
struct Run {
    b: usize,
    stop: u32,
}

impl Run {
    /// Returns here when the run stops before `step`.
    // TRLC-LINKS: REQ-SND-003
    fn stop_before(self, a: &mut Asm, step: u32) {
        if self.stop < step {
            a.i("LEAVE");
        }
    }

    // TRLC-LINKS: REQ-SND-003
    // ENGMODEL-LINKS: IF-SND-DSP-PROCESS-CALL, FLOW-SND-DSP-BLOCK-PROCESS, DO-SND-BLOCK-IO, DO-SND-DSP-STATE, SM-SND-DSP-INSTANCE, STATE-SND-DSP-INST-ACTIVE, TR-SND-DSP-INST-PROCESS, EVT-SND-DSP-PROCESS, TR-SND-DSP-INST-ACTIVATE, TR-SND-DSP-INST-DEACTIVATE, EVT-SND-DSP-ACTIVATE, EVT-SND-DSP-DEACTIVATE
    fn entry(self, a: &mut Asm) {
        a.i(".global _cv_run");
        a.label("_cv_run");
        a.comment("R4 = instance context, R8 = x (B samples), R12 = y (B samples)");
        a.i("ENTER");
        a.i("I15 = R4");
        a.i("L0 = 0; L1 = 0; L2 = 0; L3 = 0; L4 = 0; L5 = 0");
        a.i("L8 = 0; L9 = 0; L10 = 0; L11 = 0; L12 = 0; L13 = 0; L15 = 0");
    }

    /// 1. pack.
    // TRLC-LINKS: REQ-SND-003
    fn pack(self, a: &mut Asm) {
        let hb = self.b / 2;
        a.comment("pack: z = (previous evens/odds, current evens/odds)");
        a.i("I0 = PM(7, I15)");
        a.i("I1 = PM(8, I15)");
        a.i("I2 = cv_zr");
        a.i("I8 = cv_zi");
        let e = a.fresh("pk");
        a.i(format!("LCNTR = {hb}, DO {e} UNTIL LCE"));
        a.i("F0 = DM(I0, M6)");
        a.i("F1 = DM(I1, M6)");
        a.label(&e);
        a.i("DM(I2, M6) = F0, PM(I8, M14) = F1");
        a.i("I0 = R8");
        a.i("I1 = PM(7, I15)");
        a.i("I3 = PM(8, I15)");
        let e = a.fresh("pk");
        a.i(format!("LCNTR = {hb}, DO {e} UNTIL LCE"));
        a.i("F0 = DM(I0, M6)");
        a.i("F1 = DM(I0, M6)");
        a.i("DM(I2, M6) = F0, PM(I8, M14) = F1");
        a.i("DM(I1, M6) = F0");
        a.label(&e);
        a.i("DM(I3, M6) = F1");
        a.i("DM(cv_y) = R12");
        self.stop_before(a, 2);
    }

    /// 2. forward FFT.
    // TRLC-LINKS: REQ-SND-003
    fn forward(self, a: &mut Asm) {
        let b = self.b;
        a.i(format!("BIT SET MODE1 {SIMD:#x}"));
        a.i("NOP");
        let mut hh = b / 2;
        while hh >= 2 {
            let st = Stage {
                kind: Fft::Dif,
                n: b,
                h: hh,
            };
            st.emit(a);
            hh /= 2;
        }
        stage_span1(a, b);
        a.i("BIT CLR MODE1 0x200000");
        a.i("NOP");
        self.stop_before(a, 3);
    }

    /// 3. new FDL slot (moves backwards), split into it.
    // TRLC-LINKS: REQ-SND-003
    fn split(self, a: &mut Asm) {
        let (b, slot) = (self.b, self.b + 2);
        a.comment("newest delay-line slot: one slot back, circular");
        a.i("B5 = PM(0, I15)");
        a.i("L5 = PM(2, I15)");
        a.i("I5 = PM(9, I15)");
        a.i(format!("MODIFY(I5, {})", -(slot as i64)));
        a.i("PM(9, I15) = I5");
        a.i("B5 = PM(1, I15)");
        a.i("I5 = PM(10, I15)");
        a.i(format!("MODIFY(I5, {})", -(slot as i64)));
        a.i("PM(10, I15) = I5");
        a.i("L5 = 0");
        a.comment("split: slots 0 and B");
        a.i("I2 = PM(9, I15)");
        a.i("I3 = PM(10, I15)");
        a.i("F8 = DM(cv_zr)");
        a.i("F9 = PM(cv_zi)");
        a.i("F10 = F8 + F9, F11 = F8 - F9");
        a.i("R12 = R12 - R12");
        a.i("DM(0, I2) = F10");
        a.i("DM(0, I3) = F12");
        a.i(format!("DM({b}, I2) = F11"));
        a.i(format!("DM({b}, I3) = F12"));
        a.i(format!("DM({}, I2) = F12", b + 1));
        a.i(format!("DM({}, I3) = F12", b + 1));
        a.i("F7 = DM(cv_k)"); // 0.5
        SplitMerge { fwd: true }.emit(a, b);
        self.stop_before(a, 4);
    }

    /// 4. complex MAC over partitions (skipped with context word 11 set).
    // TRLC-LINKS: REQ-SND-003, REQ-SND-204
    fn mac(self, a: &mut Asm) {
        let slot = self.b + 2;
        a.comment(
            "context word 11 set: stop after the split (_cv_load builds IR spectra this way)",
        );
        // a DAG1 copy of the context for the DAG2 registers below (not loaded through I15, their
        // own DAG, PGR 6-15)
        a.i("I4 = I15");
        a.i("R0 = PM(11, I15)");
        a.i("R0 = PASS R0");
        a.i("IF NE JUMP .Lcv_exit");
        a.comment("complex multiply-accumulate, two bins per SIMD instruction");
        a.i(format!("BIT SET MODE1 {SIMD:#x}"));
        a.i("NOP");
        a.i("B0 = PM(0, I15)");
        a.i("L0 = PM(2, I15)");
        a.i("B1 = PM(1, I15)");
        a.i("L1 = PM(2, I15)");
        a.i("I0 = PM(9, I15)");
        a.i("I1 = PM(10, I15)");
        a.i("I8 = DM(3, I4)");
        a.i("I9 = DM(4, I4)");
        a.i("R7 = PM(5, I15)");
        a.i(format!("M0 = {slot}"));
        a.i(format!("M8 = {slot}"));
        // after a bin pair the pointers are np + 1 slots on: H (linear) jumps back by that, the
        // delay line (circular, |M| < L required, PGR 6-26) by the same amount modulo its length
        a.i(format!("M1 = {}", 2 - slot as i64));
        a.i("M9 = DM(6, I4)");
        a.i("I2 = cv_yr");
        a.i("I10 = cv_yi");
        a.i("M2 = 2");
        a.i("M10 = 2");
        mac_loops(a, slot);
        a.i("L0 = 0");
        a.i("L1 = 0");
        a.i("BIT CLR MODE1 0x200000");
        a.i("NOP");
        self.stop_before(a, 5);
    }

    /// 5. merge.
    // TRLC-LINKS: REQ-SND-003
    fn merge(self, a: &mut Asm) {
        let b = self.b;
        a.comment("merge: slot 0 and B");
        a.i("F8 = DM(cv_yr)");
        a.i(format!("F9 = DM(cv_yr + {b})"));
        a.i("F4 = DM(cv_k + 1)");
        a.i("F10 = F8 + F9, F11 = F8 - F9");
        a.i("F10 = F10 * F4");
        a.i("F11 = F11 * F4");
        a.i("F11 = -F11");
        a.i("DM(cv_zr) = F10");
        a.i("PM(cv_zi) = F11");
        a.i("F7 = DM(cv_k + 1)"); // 0.5 / B
        SplitMerge { fwd: false }.emit(a, b);
        self.stop_before(a, 6);
    }

    /// Inverse FFT.
    // TRLC-LINKS: REQ-SND-003
    fn inverse(self, a: &mut Asm) {
        let b = self.b;
        a.i(format!("BIT SET MODE1 {SIMD:#x}"));
        a.i("NOP");
        stage_span1(a, b);
        let mut hh = 2;
        while hh < b {
            let st = Stage {
                kind: Fft::Dit,
                n: b,
                h: hh,
            };
            st.emit(a);
            hh *= 2;
        }
        a.i("BIT CLR MODE1 0x200000");
        a.i("NOP");
        self.stop_before(a, 7);
    }

    /// 6. output: `y[2m] = zr[B/2 + m]`, `y[2m+1] = -zi[B/2 + m]`.
    // TRLC-LINKS: REQ-SND-003
    fn output(self, a: &mut Asm) {
        let hb = self.b / 2;
        a.i(format!("I0 = cv_zr + {hb}"));
        a.i(format!("I8 = cv_zi + {hb}"));
        a.i("I1 = DM(cv_y)");
        let e = a.fresh("out");
        a.i(format!("LCNTR = {hb}, DO {e} UNTIL LCE"));
        a.i("F0 = DM(I0, M6), F1 = PM(I8, M14)");
        a.i("F1 = -F1, DM(I1, M6) = F0");
        a.label(&e);
        a.i("DM(I1, M6) = F1");
        a.label(".Lcv_exit");
        a.i("LEAVE");
    }
}

/// The MAC loops: bin pairs outer, partitions inner (software-pipelined).
// TRLC-LINKS: REQ-SND-003
fn mac_loops(a: &mut Asm, slot: usize) {
    let oe = a.fresh("mo");
    let ie = a.fresh("mi");
    a.i(format!("LCNTR = {}, DO {oe} UNTIL LCE", slot / 2));
    a.i("R8 = R8 - R8");
    a.i("R9 = R9 - R9");
    a.i("R13 = R13 - R13");
    a.i("R14 = R14 - R14");
    a.i("R15 = R15 - R15");
    a.i("F0 = DM(I0, M0), F4 = PM(I8, M8)");
    a.i("F1 = DM(I1, M0), F5 = PM(I9, M8)");
    a.i(format!("LCNTR = R7, DO {ie} UNTIL LCE"));
    a.i("F12 = F0 * F4, F8 = F8 - F13");
    a.i("F13 = F1 * F5, F9 = F9 + F14");
    a.i("F14 = F0 * F5, F9 = F9 + F15, F0 = DM(I0, M0), F5 = PM(I9, M8)");
    a.label(&ie);
    a.i("F15 = F1 * F4, F8 = F8 + F12, F1 = DM(I1, M0), F4 = PM(I8, M8)");
    a.i("F8 = F8 - F13");
    a.i("F9 = F9 + F14");
    a.i("F9 = F9 + F15");
    a.i("DM(I2, M2) = F8, PM(I10, M10) = F9");
    a.i("MODIFY(I0, M1)");
    a.i("MODIFY(I1, M1)");
    a.i("MODIFY(I8, M9)");
    a.label(&oe);
    a.i("MODIFY(I9, M9)");
}

/// `void cv_load(ctx *c, const float *h, int n)`: fills the IR spectra of a context from
/// [`instance_runtime`] with `n` float taps (n <= partitions x B) on the DSP: per partition
/// the frame (h_p, 0) goes through the kernel's own pack, FFT and split (`_cv_run` on a
/// scratch context with the stop flag), exactly as `sound_ref::conv::Upols::new` forms it.
// TRLC-LINKS: REQ-SND-206, REQ-SND-214
// ENGMODEL-LINKS: IF-SND-DSP-RUNTIME-LOAD, FLOW-SND-DSP-RUNTIME-LOAD, DO-SND-DSP-IR-TAPS, DO-SND-DSP-STATE, SM-SND-DSP-INSTANCE, STATE-SND-DSP-INST-LOADED, TR-SND-DSP-INST-LOAD, TR-SND-DSP-INST-RELOAD, EVT-SND-DSP-LOAD
fn cv_load(a: &mut Asm, b: usize) {
    let slot = b + 2;
    a.i(".global _cv_load");
    a.label("_cv_load");
    a.comment("R4 = context, R8 = taps, R12 = number of taps");
    a.i("ENTER");
    a.i("I3 = R4");
    a.i("R9 = PASS R8"); // taps
    a.i("R10 = PASS R12"); // taps left
    a.i("R11 = DM(5, I3)"); // partitions
    a.i("I0 = cv_lctx");
    a.i("R0 = DM(3, I3)");
    a.i("DM(0, I0) = R0");
    a.i("R0 = DM(4, I3)");
    a.i("DM(1, I0) = R0");
    a.i("R1 = R11 + 1");
    a.i(format!("R0 = {slot}"));
    a.i("R0 = R0 * R1 (SSI)");
    a.i("DM(2, I0) = R0");
    a.i("R0 = cv_lpe");
    a.i("DM(7, I0) = R0");
    a.i("R0 = cv_lpo");
    a.i("DM(8, I0) = R0");
    a.i("R0 = 1");
    a.i("DM(11, I0) = R0");
    a.i("R0 = 0");
    a.i("I1 = cv_lzero");
    a.i(format!("LCNTR = {b}, DO .Lcl_z UNTIL LCE"));
    a.label(".Lcl_z");
    a.i("DM(I1, M6) = R0");
    a.i("R13 = 0"); // partition index
    cv_load_partition(a, b);
    a.i("LEAVE");
}

/// The partition loop of `_cv_load`: the scratch context's newest slot at partition p + 1,
/// the zero-padded partition split into halves, `_cv_run` on it.
// TRLC-LINKS: REQ-SND-206
fn cv_load_partition(a: &mut Asm, b: usize) {
    let slot = b + 2;
    a.label(".Lcl_p");
    a.comment("newest slot pointers: partition p + 1 (the kernel steps one slot back)");
    a.i("R1 = R13 + 1");
    a.i(format!("R0 = {slot}"));
    a.i("R1 = R0 * R1 (SSI)");
    a.i("I0 = cv_lctx");
    a.i("R0 = DM(3, I3)");
    a.i("R0 = R0 + R1");
    a.i("DM(9, I0) = R0");
    a.i("R0 = DM(4, I3)");
    a.i("R0 = R0 + R1");
    a.i("DM(10, I0) = R0");
    cv_load_frame(a, b);
    a.i("R4 = cv_lctx");
    a.i("R8 = cv_lzero");
    a.i("R12 = cv_ldummy");
    a.i("CJUMP _cv_run (DB)");
    a.i("DM(I7, M7) = R2");
    a.i("DM(I7, M7) = PC");
    a.i(format!("R0 = {b}"));
    a.i("R9 = R9 + R0"); // next partition's taps
    a.i("R10 = R10 - R0");
    a.i("R13 = R13 + 1");
    a.i("COMP(R13, R11)");
    a.i("IF LT JUMP .Lcl_p");
}

/// `_cv_load`: the zero-padded partition (min(B, taps left) taps) split into its even and
/// odd halves.
// TRLC-LINKS: REQ-SND-206
fn cv_load_frame(a: &mut Asm, b: usize) {
    let hb = b / 2;
    a.comment("zero-padded partition: min(B, taps left) taps");
    a.i("R0 = 0");
    a.i("I1 = cv_lbuf");
    a.i(format!("LCNTR = {b}, DO .Lcl_c UNTIL LCE"));
    a.label(".Lcl_c");
    a.i("DM(I1, M6) = R0");
    a.i(format!("R14 = {b}"));
    a.i("R14 = MIN(R14, R10)");
    a.i("R14 = PASS R14");
    a.i("IF LE JUMP .Lcl_s");
    a.i("I1 = cv_lbuf");
    a.i("I2 = R9");
    a.i("LCNTR = R14, DO .Lcl_t UNTIL LCE");
    a.i("R0 = DM(I2, M6)");
    a.label(".Lcl_t");
    a.i("DM(I1, M6) = R0");
    a.label(".Lcl_s");
    a.i("I1 = cv_lbuf");
    a.i("I2 = cv_lpe");
    a.i("I5 = cv_lpo");
    a.i(format!("LCNTR = {hb}, DO .Lcl_d UNTIL LCE"));
    a.i("R0 = DM(I1, M6)");
    a.i("R1 = DM(I1, M6)");
    a.i("DM(I2, M6) = R0");
    a.label(".Lcl_d");
    a.i("DM(I5, M6) = R1");
}

/// Split (`fwd`: Z in cv_zr/zi -> X slot at cv_slot) or merge (Y in cv_yr/yi -> conj Z
/// scaled in cv_zr/zi) over the mirror pairs of every octave block, SISD. F7 holds 0.5
/// (split) or 0.5/B (merge).
///
/// With `S_r = Ar + Av`, `D_r = Ar - Av`, `S_i = Ai + Av_i`, `D_i = Ai - Av_i` (A at u, partner at v):
/// split: `X_u = (F7 S_r + w0u S_i + w1u D_r, F7 D_i + w1u S_i - w0u D_r)`,
///        `X_v = (F7 S_r + w0v S_i - w1v D_r, -F7 D_i + w1v S_i + w0v D_r)`;
/// merge (a = w0/B, b = w1/B): `Z_u = (F7 S_r + b_u D_r - a_u S_i, -F7 D_i - a_u D_r - b_u S_i)`,
///        `Z_v = (F7 S_r - b_v D_r - a_v S_i, F7 D_i + a_v D_r - b_v S_i)`.
#[derive(Clone, Copy)]
struct SplitMerge {
    fwd: bool,
}

/// Products of the split / merge loop body: `F8 = F7 S_r`, `F11 = F7 D_i`, then
/// w0u S_i, w1u D_r, w1u S_i, w0u D_r, w0v S_i, w1v D_r, w1v S_i, w0v D_r.
const SM_PRODUCTS: &[&str] = &[
    // loads: Ar F0, Av F1 (re); Ai F2, Avi F3 (im); w0u F4, w0v F5 (PM); w1u F6, w1v F14 (DM)
    "F0 = DM(I0, M6), F2 = PM(I8, M14)",
    "F1 = DM(I1, M7), F3 = PM(I9, M15)",
    "F8 = F0 + F1, F9 = F0 - F1, F4 = PM(I12, M14)", // S_r, D_r
    "F10 = F2 + F3, F11 = F2 - F3, F5 = PM(I13, M15)", // S_i, D_i
    "F8 = F8 * F7, F6 = DM(I4, M6)",                 // F7 S_r
    "F11 = F11 * F7, F14 = DM(I5, M7)",              // F7 D_i
    "F12 = F4 * F10",                                // w0u S_i
    "F13 = F6 * F9",                                 // w1u D_r
    "F15 = F6 * F10",                                // w1u S_i
    "F0 = F4 * F9",                                  // w0u D_r
    "F1 = F5 * F10",                                 // w0v S_i
    "F2 = F14 * F9",                                 // w1v D_r
    "F3 = F14 * F10",                                // w1v S_i
    "F4 = F5 * F9",                                  // w0v D_r
];

/// Split sums: X_u re, X_u im, X_v re, X_v im (stored as they are ready).
const SPLIT_SUMS: &[&str] = &[
    "F12 = F8 + F12",
    "F12 = F12 + F13", // X_u re
    "F15 = F11 + F15",
    "F15 = F15 - F0, DM(I2, M6) = F12", // X_u im
    "F1 = F8 + F1, DM(I3, M6) = F15",
    "F1 = F1 - F2", // X_v re
    "F3 = F3 - F11",
    "F3 = F3 + F4, PM(I10, M15) = F1", // X_v im
];

/// Merge sums: Z_u re, Z_u im, Z_v re, Z_v im.
const MERGE_SUMS: &[&str] = &[
    "F13 = F8 + F13",
    "F13 = F13 - F12", // Z_u re
    "F0 = -F0",
    "F0 = F0 - F11, DM(I2, M6) = F13",
    "F0 = F0 - F15", // Z_u im
    "F1 = F8 - F1, PM(I10, M14) = F0",
    "F1 = F1 - F2", // Z_v re
    "F3 = F11 - F3, DM(I3, M7) = F1",
    "F3 = F3 + F4", // Z_v im
];

impl SplitMerge {
    // TRLC-LINKS: REQ-SND-003
    fn emit(self, a: &mut Asm, b: usize) {
        for (m, cnt) in octave_blocks(b) {
            self.pointers(a, m);
            let e = a.fresh("sm");
            a.i(format!("LCNTR = {cnt}, DO {e} UNTIL LCE"));
            for s in SM_PRODUCTS {
                a.i(s);
            }
            let sums = if self.fwd { SPLIT_SUMS } else { MERGE_SUMS };
            for s in sums {
                a.i(s);
            }
            a.label(&e);
            a.i("PM(I11, M15) = F3");
        }
    }

    /// Pointers for the octave block at `m`: u from m upwards, v from 2m-1 downwards.
    // TRLC-LINKS: REQ-SND-003
    fn pointers(self, a: &mut Asm, m: usize) {
        let (t0, t1) = if self.fwd {
            ("cv_s0", "cv_s1")
        } else {
            ("cv_m0", "cv_m1")
        };
        let (sr, si) = if self.fwd {
            ("cv_zr", "cv_zi")
        } else {
            ("cv_yr", "cv_yi")
        };
        a.i(format!("I0 = {sr} + {m}"));
        a.i(format!("I1 = {sr} + {}", 2 * m - 1));
        a.i(format!("I8 = {si} + {m}"));
        a.i(format!("I9 = {si} + {}", 2 * m - 1));
        a.i(format!("I12 = {t0} + {m}"));
        a.i(format!("I13 = {t0} + {}", 2 * m - 1));
        a.i(format!("I4 = {t1} + {m}"));
        a.i(format!("I5 = {t1} + {}", 2 * m - 1));
        if self.fwd {
            slot_pointers(a, m);
        } else {
            a.i(format!("I2 = cv_zr + {m}"));
            a.i(format!("I3 = cv_zr + {}", 2 * m - 1));
            a.i(format!("I10 = cv_zi + {m}"));
            a.i(format!("I11 = cv_zi + {}", 2 * m - 1));
        }
    }
}

/// Split destinations in the newest slot. The slot pointers go through R0, R1 (free until
/// the loop loads them): I10, I11 are not loaded through I15, their own DAG (PGR 6-15), and
/// the MODIFYs no longer wait for the loads (DAG register load stall, PGR 4-111).
// TRLC-LINKS: REQ-SND-003, REQ-SND-204
fn slot_pointers(a: &mut Asm, m: usize) {
    a.i("R0 = PM(9, I15)");
    a.i("R1 = PM(10, I15)");
    a.i("I2 = R0");
    a.i("I3 = R1");
    a.i("I10 = R0");
    a.i("I11 = R1");
    a.i(format!("MODIFY(I2, {m})"));
    a.i(format!("MODIFY(I3, {m})"));
    a.i(format!("MODIFY(I10, {})", 2 * m - 1));
    a.i(format!("MODIFY(I11, {})", 2 * m - 1));
}

/// Octave blocks `(m, pairs)` of the split: positions [m, 2m), m = 1, 2, 4, ..., B/2.
// TRLC-LINKS: REQ-SND-003
fn octave_blocks(b: usize) -> Vec<(usize, usize)> {
    let mut v = Vec::new();
    let mut m = 1;
    while m < b {
        v.push((m, m.div_ceil(2)));
        m *= 2;
    }
    debug_assert_eq!(v.iter().map(|x| x.1).sum::<usize>(), split_pairs(b).len());
    v
}
