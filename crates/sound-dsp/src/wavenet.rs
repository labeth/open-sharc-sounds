// ENGMODEL-OWNER-UNIT: FU-SND-DSP
//! NAM WaveNet inference on the SHARC: a generator that turns a model into model-specific
//! assembly (code plus packed weights and state buffers).
//!
//! # Method
//!
//! Every layer of a layer array runs over the whole block in three passes:
//!
//! 1. dilated convolution + bias + input mixin into a scratch `Z` (frames x channels),
//! 2. activation over the block, `Z <- tanh(Z)`, and `head += Z`,
//! 3. residual 1x1, `x_next[t] = x[t] + b1 + W1 Z[t]`, written into the next layer's history.
//!
//! The SIMD unit computes two output channels at once (PEx channel 2j, PEy channel 2j+1); the
//! input value is broadcast to both (MODE1 BDCST1 on I1, PGR 6-28) and the weights are
//! fetched as pairs, so each multiply-accumulate instruction does two MACs and two loads
//! (`F12 = F0 * F4, F8 = F8 + F12, F0 = DM(I1, Mx), F4 = PM(I8, M8)`). Inputs come from the
//! layer's history ring (circular buffer B1/L1); tap and pair boundaries are crossed with
//! post-modify values so the inner code is straight-line for a whole frame. The weight streams
//! are circular too (B8/L8), so they rewind by themselves at the end of a frame.
//!
//! Channels are padded to even counts with zero weights, which leaves the result unchanged.
//! The head scale is folded into the last head rechannel.
//!
//! Supported: condition size 1, first array input size 1, gated or non-gated layers, activation Tanh or
//! FastTanh (both evaluated as [`sound_ref::act::tanh_wn`], 14 instructions per channel pair),
//! any kernel size and dilations.

use crate::asm::{Asm, ABI_INC};
use crate::mac::{last_acc, loads, pair_open, PairRegs};
use sound_ref::act::Act;
use sound_ref::nam::WaveNet;

/// Words of block 1 the generator fills with layer histories before moving to block 3.
pub const BLOCK1_BUDGET: usize = 44 * 1024;

/// Memory use of a generated kernel, in 32-bit words (code in 48-bit instruction words).
#[derive(Clone, Debug, Default)]
pub struct MemUse {
    pub weights: usize,
    pub hist_block1: usize,
    pub hist_block3: usize,
    pub scratch: usize,
    pub code_words: usize,
}

impl MemUse {
    // TRLC-LINKS: REQ-SND-002
    pub fn data_words(&self) -> usize {
        self.weights + self.hist_block1 + self.hist_block3 + self.scratch
    }

    // TRLC-LINKS: REQ-SND-002
    fn add(&mut self, o: &MemUse) {
        self.weights += o.weights;
        self.hist_block1 += o.hist_block1;
        self.hist_block3 += o.hist_block3;
        self.scratch += o.scratch;
        self.code_words += o.code_words;
    }
}

#[derive(Debug)]
pub struct WnKernel {
    /// Assembly source (includes the ABI macros); entry `_wn_process(x, y, n)`.
    pub asm: String,
    pub bmax: usize,
    pub mem: MemUse,
}

// TRLC-LINKS: REQ-SND-002
fn even(n: usize) -> usize {
    n.div_ceil(2) * 2
}

/// Shape of a [`pair_stream`]: `out_pad` output rows (even), `nin` inputs per row, `rows` real
/// rows (the rest are zero padding).
#[derive(Clone, Copy)]
struct Shape {
    out_pad: usize,
    nin: usize,
    rows: usize,
}

/// The pair `(f(2j), f(2j+1))`, zero for rows beyond `rows`.
// TRLC-LINKS: REQ-SND-002
#[inline]
fn pair(j: usize, rows: usize, f: &dyn Fn(usize) -> f32) -> [f32; 2] {
    [2 * j, 2 * j + 1].map(|o| if o < rows { f(o) } else { 0.0 })
}

/// Stream of output-channel pairs: per pair the (bias, bias) pair, then for every input `m`
/// the weight pair `(w(2j, m), w(2j+1, m))`; rows beyond `rows` are zero.
// TRLC-LINKS: REQ-SND-002
fn pair_stream(
    s: Shape,
    pre: &[&dyn Fn(usize) -> f32],
    w: &dyn Fn(usize, usize) -> f32,
) -> Vec<f32> {
    let mut v = Vec::new();
    for j in 0..s.out_pad / 2 {
        for p in pre {
            v.extend(pair(j, s.rows, p));
        }
        for m in 0..s.nin {
            v.extend(pair(j, s.rows, &|o| w(o, m)));
        }
    }
    v
}

const PEYEN: u32 = 0x20_0000;
const PE: u32 = PEYEN | 0x800000 | 0x1000000; // PEYEN | BDCST1 | CBUFEN

/// A dense layer (1x1 conv) of [`dense`]: `nin` inputs, `npairs` output pairs, with or without
/// the residual input.
#[derive(Clone, Copy)]
struct Dense {
    nin: usize,
    npairs: usize,
    residual: bool,
}

impl Dense {
    /// Input post-modify after input `m` of a pair (`last_pair`: the frame's last pair).
    // TRLC-LINKS: REQ-SND-002
    fn post(self, m: usize, last_pair: bool) -> &'static str {
        if m + 1 < self.nin {
            "M1"
        } else if last_pair {
            "M3"
        } else {
            "M2"
        }
    }

    /// The loads that follow the multiply of input `m` (none after the last input).
    // TRLC-LINKS: REQ-SND-002
    fn next_loads(self, m: usize, last_pair: bool) -> String {
        if m + 1 < self.nin {
            loads(self.post(m + 1, last_pair))
        } else {
            String::new()
        }
    }

    /// Bias (and residual) into the accumulator of pair `j`, first input and weight loaded.
    // TRLC-LINKS: REQ-SND-002
    fn open(self, a: &mut Asm, j: usize) {
        let r = PairRegs::of(j);
        let post = self.post(0, j + 1 == self.npairs);
        if self.residual {
            a.i(format!("{} = DM(I0, M4), F4 = PM(I8, M8)", r.fa));
            a.i(format!(
                "{fa} = {fa} + F4, F0 = DM(I1, {post}), F4 = PM(I8, M8)",
                fa = r.fa
            ));
        } else {
            pair_open(a, j);
            a.i(format!("F0 = DM(I1, {post}), F4 = PM(I8, M8)"));
        }
    }

    /// Output pair `j`: bias, the `nin` multiply-accumulates, the final add (with the store of
    /// the previous pair when residual).
    // TRLC-LINKS: REQ-SND-002
    fn pair(self, a: &mut Asm, j: usize) {
        let r = PairRegs::of(j);
        let lp = j + 1 == self.npairs;
        self.open(a, j);
        let (fa, fp) = (r.fa, r.fp);
        for m in 0..self.nin {
            let ld = self.next_loads(m, lp);
            if m == 0 {
                a.i(format!("{fp} = F0 * F4{ld}"));
            } else {
                a.i(format!("{fp} = F0 * F4, {fa} = {fa} + {fp}{ld}"));
            }
        }
        let store_prev = self.residual && j > 0;
        if store_prev {
            a.i(format!("{fa} = {fa} + {fp}, DM(I3, M4) = {}", r.prev));
        } else {
            a.i(format!("{fa} = {fa} + {fp}"));
        }
    }
}

/// Emits the frame loop of a dense layer (1x1 conv): for every frame `out = [res +] b + W in`.
/// Expects: I1 = input frame (broadcast), I8/B8/L8 = weight stream, I3 = output (M4 = 2),
/// I0 = residual (when `residual`), R2 = frame count. Sets M1-M3.
// TRLC-LINKS: REQ-SND-002
fn dense(a: &mut Asm, d: Dense) {
    a.i("M1 = 1");
    a.i(format!("M2 = {}", -(d.nin as i64 - 1)));
    a.i("M3 = 1");
    a.i("M8 = 2");
    a.i("M4 = 2");
    let end = a.fresh("dense");
    a.i(format!("LCNTR = R2, DO {} UNTIL LCE", end));
    for j in 0..d.npairs {
        d.pair(a, j);
    }
    a.label(&end);
    a.i(format!("DM(I3, M4) = {}", last_acc(d.npairs)));
}

/// Receives the per-model data of a WaveNet (streams, histories, descriptors).
pub trait Sink {
    fn floats(&mut self, sec: &str, name: &str, v: &[f32]);
    /// A layer history; returns true when it went to block 1.
    fn space_hist(&mut self, name: &str, n: usize) -> bool;
    /// Words that may be `label`, `label + k` or integers.
    fn words(&mut self, name: &str, w: &[String]);
}

struct AsmSink<'a> {
    a: &'a mut Asm,
    b1_used: usize,
}

impl Sink for AsmSink<'_> {
    // TRLC-LINKS: REQ-SND-002
    fn floats(&mut self, sec: &str, name: &str, v: &[f32]) {
        self.a.floats(sec, name, v);
    }
    // TRLC-LINKS: REQ-SND-002
    fn space_hist(&mut self, name: &str, n: usize) -> bool {
        let b1 = self.b1_used + n <= BLOCK1_BUDGET;
        if b1 {
            self.b1_used += n;
        }
        self.a.space(if b1 { ".bss" } else { ".bss3" }, name, n);
        b1
    }
    // TRLC-LINKS: REQ-SND-002
    fn words(&mut self, name: &str, w: &[String]) {
        self.a.words(".data", name, w);
    }
}

/// Allocates an instance through [`crate::blocks::Mem`]; symbols of the shared code (the
/// per-array output buffers) are resolved by `shared`.
pub struct MemSink<'a> {
    pub m: &'a mut dyn crate::blocks::Mem,
    pub shared: &'a dyn Fn(&str) -> Option<u32>,
    pub syms: std::collections::HashMap<String, u32>,
    /// Words still allowed in block 1 for histories.
    pub b1_left: usize,
    /// Then words allowed in block 2 (shared with the weights: DM/PM conflicts cost cycles);
    /// the rest goes to block 3.
    pub b2_left: usize,
}

impl MemSink<'_> {
    // TRLC-LINKS: REQ-SND-002
    fn resolve(&self, w: &str) -> u32 {
        if let Ok(v) = w.parse::<i64>() {
            return v as u32;
        }
        let (n, off) = match w.split_once(" + ") {
            Some((n, o)) => (n, o.parse::<u32>().unwrap()),
            None => (w, 0),
        };
        let base = self
            .syms
            .get(n)
            .copied()
            .or_else(|| n.starts_with("wn_out").then(|| (self.shared)(n)).flatten())
            .unwrap_or_else(|| panic!("unresolved {n}"));
        base + off
    }
}

impl Sink for MemSink<'_> {
    // TRLC-LINKS: REQ-SND-002
    fn floats(&mut self, _sec: &str, name: &str, v: &[f32]) {
        let w: Vec<u32> = v.iter().map(|x| x.to_bits()).collect();
        let a = self.m.alloc(2, &w);
        self.syms.insert(name.into(), a);
    }
    // TRLC-LINKS: REQ-SND-002
    fn space_hist(&mut self, name: &str, n: usize) -> bool {
        let b1 = n <= self.b1_left;
        let bank = if b1 {
            self.b1_left -= n;
            1
        } else if n <= self.b2_left {
            self.b2_left -= n;
            2
        } else {
            3
        };
        let a = self.m.alloc(bank, &vec![0; n]);
        self.syms.insert(name.into(), a);
        b1
    }
    // TRLC-LINKS: REQ-SND-002
    fn words(&mut self, name: &str, w: &[String]) {
        let v: Vec<u32> = w.iter().map(|x| self.resolve(x)).collect();
        let a = self.m.alloc(1, &v);
        self.syms.insert(name.into(), a);
    }
}

/// A WaveNet with its block size and padded (even) channel counts per layer array.
struct Gen<'a> {
    net: &'a WaveNet,
    bmax: usize,
    cp: Vec<usize>,
}

impl<'a> Gen<'a> {
    // TRLC-LINKS: REQ-SND-002
    fn new(net: &'a WaveNet, bmax: usize) -> Gen<'a> {
        let cp = net.arrays.iter().map(|a| even(a.cfg.channels)).collect();
        Gen { net, bmax, cp }
    }

    /// Words of the history ring of a layer with dilation `d` in array `ai`.
    // TRLC-LINKS: REQ-SND-002
    fn hist_len(&self, ai: usize, d: usize) -> usize {
        let k = self.net.arrays[ai].cfg.kernel_size;
        ((k - 1) * d + self.bmax) * self.cp[ai]
    }

    /// Emits the per-model data; returns (rechannel, head) stream lengths per layer array.
    // TRLC-LINKS: REQ-SND-002
    fn emit_instance(&self, sink: &mut dyn Sink, mem: &mut MemUse) -> Vec<(usize, usize)> {
        (0..self.net.arrays.len())
            .map(|ai| self.emit_array(ai, sink, mem))
            .collect()
    }

    /// The data of layer array `ai`: rechannel and head streams, then per layer its history
    /// and streams, then the layer descriptors.
    // TRLC-LINKS: REQ-SND-002
    fn emit_array(&self, ai: usize, sink: &mut dyn Sink, mem: &mut MemUse) -> (usize, usize) {
        let la = &self.net.arrays[ai];
        let rs = self.rechannel_stream(ai);
        mem.weights += rs.len();
        sink.floats(".pmdata", &format!("wn_rw{ai}"), &rs);
        let hst = self.head_stream(ai);
        mem.weights += hst.len();
        sink.floats(".pmdata", &format!("wn_hw{ai}"), &hst);
        for li in 0..la.layers.len() {
            mem.add(&self.emit_layer(ai, li, sink));
        }
        // descriptors (after all hist labels exist), last layer first: each refers to the
        // next layer's descriptor
        for li in (0..la.layers.len()).rev() {
            sink.words(&format!("wn_d{ai}_{li}"), &self.descriptor(ai, li));
        }
        (rs.len(), hst.len())
    }

    /// Rechannel stream of array `ai` (input: the previous array's output, or the signal).
    // TRLC-LINKS: REQ-SND-002
    fn rechannel_stream(&self, ai: usize) -> Vec<f32> {
        let la = &self.net.arrays[ai];
        let cfg = &la.cfg;
        let nin = if ai == 0 { 1 } else { self.cp[ai - 1] };
        let rin = cfg.input_size;
        let shape = Shape {
            out_pad: self.cp[ai],
            nin,
            rows: cfg.channels,
        };
        pair_stream(shape, &[&|_| 0.0], &|o, m| {
            if m < rin {
                la.rechannel[o * rin + m]
            } else {
                0.0
            }
        })
    }

    /// Head rechannel stream of array `ai` (head scale folded into the last array's).
    // TRLC-LINKS: REQ-SND-002
    fn head_stream(&self, ai: usize) -> Vec<f32> {
        let la = &self.net.arrays[ai];
        let cfg = &la.cfg;
        let c = cfg.channels;
        let hs = cfg.head_size;
        let scale = if ai + 1 == self.net.arrays.len() {
            self.net.head_scale
        } else {
            1.0
        };
        let shape = Shape {
            out_pad: even(hs),
            nin: self.cp[ai],
            rows: hs,
        };
        pair_stream(shape, &[&|o| la.head_b[o] * scale], &|o, m| {
            if m < c {
                la.head_w[o * c + m] * scale
            } else {
                0.0
            }
        })
    }

    /// History, conv stream and 1x1 stream of layer `li` of array `ai`; returns the memory
    /// they use.
    // TRLC-LINKS: REQ-SND-002
    fn emit_layer(&self, ai: usize, li: usize, sink: &mut dyn Sink) -> MemUse {
        let mut mem = MemUse::default();
        let hl = self.hist_len(ai, self.net.arrays[ai].layers[li].dilation);
        if sink.space_hist(&format!("wn_h{ai}_{li}"), hl) {
            mem.hist_block1 += hl;
        } else {
            mem.hist_block3 += hl;
        }
        let cs = self.conv_stream(ai, li);
        let ws = self.res_stream(ai, li);
        mem.weights += cs.len() + ws.len();
        sink.floats(".pmdata", &format!("wn_cw{ai}_{li}"), &cs);
        sink.floats(".pmdata", &format!("wn_1w{ai}_{li}"), &ws);
        mem
    }

    /// Conv stream: bias pair, mixin pair, then (tap, input) weight pairs. Rows of Z: 0..p the
    /// activation rows, p..2p (gated) the gate rows, scaled 1/2 so that one tanh pass gives
    /// sigmoid(x) = (tanh(x/2) + 1) / 2 exactly.
    // TRLC-LINKS: REQ-SND-002
    fn conv_stream(&self, ai: usize, li: usize) -> Vec<f32> {
        let la = &self.net.arrays[ai];
        let l = &la.layers[li];
        let (c, k, p) = (la.cfg.channels, la.cfg.kernel_size, self.cp[ai]);
        let zr = if la.cfg.gated { 2 * p } else { p };
        let row = |r: usize| -> Option<(usize, f32)> {
            let (half, ch) = (r / p, r % p);
            (ch < c).then_some((half * c + ch, if half == 1 { 0.5 } else { 1.0 }))
        };
        let shape = Shape {
            out_pad: zr,
            nin: k * p,
            rows: zr,
        };
        pair_stream(
            shape,
            &[&|r| row(r).map_or(0.0, |(o, sc)| sc * l.conv_b[o]), &|r| {
                row(r).map_or(0.0, |(o, sc)| sc * l.mixin[o])
            }],
            &|r, m| {
                let (t, i) = (m / p, m % p);
                match row(r) {
                    Some((o, sc)) if i < c => sc * l.conv_w[(o * c + i) * k + t],
                    _ => 0.0,
                }
            },
        )
    }

    /// Residual 1x1 stream of layer `li` of array `ai`.
    // TRLC-LINKS: REQ-SND-002
    fn res_stream(&self, ai: usize, li: usize) -> Vec<f32> {
        let la = &self.net.arrays[ai];
        let l = &la.layers[li];
        let c = la.cfg.channels;
        let p = self.cp[ai];
        let shape = Shape {
            out_pad: p,
            nin: p,
            rows: c,
        };
        pair_stream(shape, &[&|o| l.b1[o]], &|o, i| {
            if i < c {
                l.w1[o * c + i]
            } else {
                0.0
            }
        })
    }

    /// Descriptor words of layer `li` of array `ai` (see `wn_layer`).
    // TRLC-LINKS: REQ-SND-002
    fn descriptor(&self, ai: usize, li: usize) -> Vec<String> {
        let la = &self.net.arrays[ai];
        let (k, p) = (la.cfg.kernel_size, self.cp[ai]);
        let dc = (la.layers[li].dilation * p) as i64;
        let hl = self.hist_len(ai, la.layers[li].dilation);
        let last_layer = li + 1 == la.layers.len();
        let (nb, nl, np) = self.next_hist(ai, li);
        let do1x1 = !(last_layer && ai + 1 == self.net.arrays.len());
        let pi = p as i64;
        let kk = (k - 1) as i64;
        vec![
            format!("wn_h{ai}_{li}"),
            hl.to_string(),
            format!("wn_h{ai}_{li}"),
            nb,
            nl.to_string(),
            np,
            format!("wn_cw{ai}_{li}"),
            ((if la.cfg.gated { p } else { p / 2 }) * (4 + 2 * k * p)).to_string(),
            format!("wn_1w{ai}_{li}"),
            (p / 2 * (2 + 2 * p)).to_string(),
            (dc - (pi - 1)).to_string(),
            (-(kk * dc - 1)).to_string(),
            (-(kk * dc + pi - 1)).to_string(),
            (-(kk * dc)).to_string(),
            (do1x1 as i32).to_string(),
            (do1x1 as i32).to_string(),
            (kk * dc).to_string(),
        ]
    }

    /// Where layer `li` of array `ai` writes: (buffer, length, write-pointer word) of the next
    /// layer's history, or the array output after the last layer.
    // TRLC-LINKS: REQ-SND-002
    fn next_hist(&self, ai: usize, li: usize) -> (String, usize, String) {
        let layers = &self.net.arrays[ai].layers;
        if li + 1 < layers.len() {
            (
                format!("wn_h{ai}_{}", li + 1),
                self.hist_len(ai, layers[li + 1].dilation),
                format!("wn_d{ai}_{} + 2", li + 1),
            )
        } else {
            (format!("wn_out{ai}"), 0, format!("wn_outp{ai}"))
        }
    }
}

/// Context of the static instance (labels): per array `[rw, rw length, hw, hw length,
/// descriptors...]`.
// TRLC-LINKS: REQ-SND-002
fn ctx_words_static(net: &WaveNet, lens: &[(usize, usize)]) -> Vec<String> {
    let mut v = Vec::new();
    for (ai, la) in net.arrays.iter().enumerate() {
        v.push(format!("wn_rw{ai}"));
        v.push(lens[ai].0.to_string());
        v.push(format!("wn_hw{ai}"));
        v.push(lens[ai].1.to_string());
        for li in 0..la.layers.len() {
            v.push(format!("wn_d{ai}_{li}"));
        }
    }
    v.push("0".into()); // frames per call
    v
}

/// Words of an instance context; the last one holds the frames per call.
// TRLC-LINKS: REQ-SND-002
pub fn ctx_len(net: &WaveNet) -> usize {
    ctx_base(net, net.arrays.len()) + 1
}

/// Offset of layer array `ai`'s part of the context.
// TRLC-LINKS: REQ-SND-002
fn ctx_base(net: &WaveNet, ai: usize) -> usize {
    net.arrays[..ai].iter().map(|a| 4 + a.layers.len()).sum()
}

/// Where an instance goes: block size `bmax`, `shared` looking up symbols of the linked
/// program (`wn_out0`, `wn_outp0`, ...), and the history budgets: `block1_words` of block 1,
/// then `block2_words` of block 2, the rest in block 3.
#[derive(Clone, Copy)]
pub struct Placement<'a> {
    pub bmax: usize,
    pub shared: &'a dyn Fn(&str) -> Option<u32>,
    pub block1_words: usize,
    pub block2_words: usize,
}

impl<'a> Placement<'a> {
    /// Histories in block 1 up to `block1_words`, the rest in block 3.
    // TRLC-LINKS: REQ-SND-002
    pub fn block1(
        bmax: usize,
        shared: &'a dyn Fn(&str) -> Option<u32>,
        block1_words: usize,
    ) -> Placement<'a> {
        Placement {
            bmax,
            shared,
            block1_words,
            block2_words: 0,
        }
    }
}

/// One more WaveNet instance (same architecture as the generated code: channels, kernel,
/// dilations, gating) for `_wn_run(ctx, x, y, n)`, placed as `place` says. Returns the
/// context address.
// TRLC-LINKS: REQ-SND-002
pub fn instance(m: &mut dyn crate::blocks::Mem, net: &WaveNet, place: &Placement) -> u32 {
    let g = Gen::new(net, place.bmax);
    let mut mem = MemUse::default();
    let mut sink = MemSink {
        m,
        shared: place.shared,
        syms: Default::default(),
        b1_left: place.block1_words,
        b2_left: place.block2_words,
    };
    let lens = g.emit_instance(&mut sink, &mut mem);
    let ctx: Vec<String> = ctx_words_static(net, &lens);
    let v: Vec<u32> = ctx.iter().map(|w| sink.resolve(w)).collect();
    sink.m.alloc(1, &v)
}

/// Generates the kernel for `net` and blocks of up to `bmax` frames (even).
// TRLC-LINKS: REQ-SND-002
pub fn generate(net: &WaveNet, bmax: usize) -> Result<WnKernel, String> {
    generate_inner(net, bmax, true)
}

/// The WaveNet code for the architecture `cfg` without any instance: entry
/// `_wn_run(ctx, x, y)` only, contexts from [`instance`] or a run-time image
/// (`crate::wload::instance_image`).
// TRLC-LINKS: REQ-SND-002, REQ-SND-207
// ENGMODEL-LINKS: SM-SND-DSP-INSTANCE, TR-SND-DSP-INST-ACTIVATE, TR-SND-DSP-INST-DEACTIVATE, STATE-SND-DSP-INST-ACTIVE
pub fn generate_shared(cfg: &sound_ref::nam::WaveNetCfg, bmax: usize) -> Result<WnKernel, String> {
    let net = WaveNet::from_weights(cfg.clone(), &vec![0.0; cfg.num_weights()])?;
    generate_inner(&net, bmax, false)
}

/// Checks that array `i` runs on the DSP.
// TRLC-LINKS: REQ-SND-002
fn check_array(i: usize, c: &sound_ref::nam::LayerArrayCfg) -> Result<(), String> {
    if c.condition_size != 1 {
        return Err("condition_size != 1".into());
    }
    if !matches!(c.activation, Act::Tanh | Act::FastTanh) {
        return Err(format!("activation {} not on the DSP", c.activation.name()));
    }
    if i == 0 && c.input_size != 1 {
        return Err("first array input_size != 1".into());
    }
    Ok(())
}

// TRLC-LINKS: REQ-SND-002
fn generate_inner(net: &WaveNet, bmax: usize, with_static: bool) -> Result<WnKernel, String> {
    if bmax == 0 || !bmax.is_multiple_of(2) {
        return Err("bmax must be even".into());
    }
    for (i, la) in net.arrays.iter().enumerate() {
        check_array(i, &la.cfg)?;
    }
    let g = Gen::new(net, bmax);
    let mut a = Asm::new();
    let mut mem = MemUse::default();
    a.raw(ABI_INC);
    g.emit_data(&mut a, &mut mem);
    let lens = g.emit_static(&mut a, &mut mem, with_static);
    // ------------------------------------------------------------------ code
    a.i(".section .text");
    let code_start = a.text.len();
    // layer routines, one per array
    for ai in 0..net.arrays.len() {
        g.layer_routine(&mut a, ai);
    }
    let kctx = ctx_words_static(net, &lens).len();
    if with_static {
        process_entry(&mut a, kctx);
    }
    g.run_entry(&mut a, kctx);
    mem.code_words = crate::asm::code_words(&a.text[code_start..]);
    Ok(WnKernel {
        asm: a.text,
        bmax,
        mem,
    })
}

/// `_wn_process(x, y, n)`: the static instance through `_wn_run`.
// TRLC-LINKS: REQ-SND-002
// ENGMODEL-LINKS: IF-SND-DSP-PROCESS-CALL, FLOW-SND-DSP-BLOCK-PROCESS, DO-SND-BLOCK-IO, DO-SND-DSP-STATE
fn process_entry(a: &mut Asm, kctx: usize) {
    a.i(".global _wn_process");
    a.label("_wn_process");
    a.comment("R4 = x, R8 = y, R12 = frames (even, <= bmax): the static instance");
    a.i(format!("DM(wn_ctx0 + {}) = R12", kctx - 1));
    a.i("R12 = PASS R8");
    a.i("R8 = PASS R4");
    a.i("JUMP _wn_run (DB)");
    a.i("R4 = wn_ctx0");
    a.i("NOP");
}

/// Zeroes the head accumulator of the first array (`p` channels per frame).
// TRLC-LINKS: REQ-SND-002
fn zero_head(a: &mut Asm, p: usize) {
    a.i("I0 = wn_head0");
    a.i("R0 = R0 - R0");
    let end = a.fresh("zh");
    a.i(format!("LCNTR = R2, DO {} UNTIL LCE", end));
    for j in 0..p / 2 {
        if j + 1 == p / 2 {
            a.label(&end);
        }
        a.i("DM(I0, M4) = F0");
    }
}

/// Output: `y[t] = y2[2t]` (SISD).
// TRLC-LINKS: REQ-SND-002
fn emit_output(a: &mut Asm) {
    a.i(format!("BIT CLR MODE1 {:#x}", 0x200000 | 0x800000));
    a.i("NOP");
    a.i("L0 = 0");
    a.i("L1 = 0");
    a.i("I0 = wn_y2");
    a.i("I1 = DM(wn_xy + 1)");
    a.i("M4 = 2");
    a.i("R2 = DM(wn_n)");
    let end = a.fresh("out");
    a.i(format!("LCNTR = R2, DO {} UNTIL LCE", end));
    a.i("F0 = DM(I0, M4)");
    a.label(&end);
    a.i("DM(I1, M6) = F0");
    a.i("LEAVE");
}

/// Input post-modify after tap word `m` of conv pair `j` (`n` words per pair, `p` per tap).
#[derive(Clone, Copy)]
struct ConvTaps {
    n: usize,
    p: usize,
    npairs: usize,
}

impl ConvTaps {
    // TRLC-LINKS: REQ-SND-002
    fn post(self, m: usize, last_pair: bool) -> &'static str {
        let last_word = m + 1 == self.n;
        match (last_word, last_pair) {
            (true, true) => "M0",
            (true, false) => "M3",
            _ if m % self.p == self.p - 1 => "M2",
            _ => "M1",
        }
    }

    /// Conv output pair `j`: bias, mixin times the condition, then every tap and input.
    // TRLC-LINKS: REQ-SND-002
    fn pair(self, a: &mut Asm, j: usize) {
        let PairRegs { fa, fp, .. } = PairRegs::of(j);
        let lp = j + 1 == self.npairs;
        pair_open(a, j);
        a.i(format!(
            "F0 = DM(I1, {}), F4 = PM(I8, M8)",
            self.post(0, lp)
        ));
        a.i(format!("{fp} = F2 * F4, F4 = PM(I8, M8)"));
        for m in 0..self.n {
            let ld = if m + 1 < self.n {
                loads(self.post(m + 1, lp))
            } else {
                String::new()
            };
            a.i(format!("{fp} = F0 * F4, {fa} = {fa} + {fp}{ld}"));
        }
        a.i(format!("{fa} = {fa} + {fp}"));
    }
}

impl Gen<'_> {
    /// The scratch buffers and per-array head / output buffers.
    // TRLC-LINKS: REQ-SND-002
    fn emit_data(&self, a: &mut Asm, mem: &mut MemUse) {
        let (bmax, cp) = (self.bmax, &self.cp);
        let cpmax = *cp.iter().max().unwrap();
        a.space(".bss", "wn_cond", 2 * bmax);
        // Z holds 2C rows per frame for gated layers (top: tanh, bottom: sigmoid)
        let zmax = self
            .net
            .arrays
            .iter()
            .zip(cp)
            .map(|(la, p)| if la.cfg.gated { 2 * p } else { *p })
            .max()
            .unwrap();
        a.space(".bss3", "wn_z", bmax * zmax);
        a.space(".bss", "wn_a", bmax * cpmax);
        mem.scratch += bmax * (zmax - cpmax) + bmax * cpmax;
        a.space(".bss", "wn_y2", 2 * bmax);
        a.words(".data", "wn_n", &["0".into()]);
        a.words(".data", "wn_xy", &["0".into(), "0".into()]);
        mem.scratch += 2 * bmax + bmax * cpmax + 2 * bmax + 4;
        crate::kern::tanh_tables_wn(a, "wn_tanhc", "wn_tanhf");
        for (ai, p) in cp.iter().enumerate() {
            a.space(".bss", &format!("wn_head{ai}"), bmax * p);
            a.space(".bss", &format!("wn_out{ai}"), bmax * p);
            a.words(".data", &format!("wn_outp{ai}"), &[format!("wn_out{ai}")]);
            mem.scratch += 2 * bmax * p + 2;
        }
    }

    /// The static instance (when `with_static`) and the current-context buffer; returns the
    /// stream lengths of [`Gen::emit_instance`] (zeros without the static instance).
    // TRLC-LINKS: REQ-SND-002
    fn emit_static(&self, a: &mut Asm, mem: &mut MemUse, with_static: bool) -> Vec<(usize, usize)> {
        let b1_start =
            4 * self.bmax + 16 + self.cp.iter().map(|p| 2 * self.bmax * p + 8).sum::<usize>();
        let lens = if with_static {
            let mut sink = AsmSink {
                a,
                b1_used: b1_start,
            };
            self.emit_instance(&mut sink, mem)
        } else {
            vec![(0, 0); self.net.arrays.len()]
        };
        let ctx = ctx_words_static(self.net, &lens);
        if with_static {
            a.words(".data", "wn_ctx0", &ctx);
        }
        a.space(".bss", "wn_cur", ctx.len());
        lens
    }

    /// `wn_layer<ai>`: one layer of array `ai` (R0 = its descriptor).
    // TRLC-LINKS: REQ-SND-002, REQ-SND-204
    fn layer_routine(&self, a: &mut Asm, ai: usize) {
        let gated = self.net.arrays[ai].cfg.gated;
        let p = self.cp[ai];
        a.i(format!(".global wn_layer{ai}"));
        a.label(&format!("wn_layer{ai}"));
        a.comment("R0 = layer descriptor");
        // two copies: DAG1 registers are read through I12 (PM), DAG2 registers through I4
        // (DM), never through their own DAG (PGR 6-15, 9-13)
        a.i("I12 = R0");
        a.i("I4 = R0");
        a.i("NOP");
        let npairs = self.conv_pass(a, ai);
        // new write position of this layer's history: oldest-tap pointer + (K-1) D C
        a.i("M0 = PM(16, I12)");
        a.i("MODIFY(I1, M0)");
        a.i("I9 = I1");
        // pass 2: activation, head accumulation
        a.i("I10 = wn_z");
        a.i("I11 = wn_z");
        a.i("R2 = DM(wn_n)");
        a.i(format!("R1 = {}", npairs));
        a.i("R2 = R2 * R1 (SSI)");
        let head = format!("wn_head{ai}");
        let tanh = crate::kern::TanhLoop {
            count: "R2",
            head: (!gated).then_some(head.as_str()),
            c: "wn_tanhc",
            f: "wn_tanhf",
        };
        crate::kern::tanh_loop_wn(a, &tanh);
        if gated {
            gating_pass(a, ai, p);
        }
        residual_pass(a, p, gated);
    }

    /// Pass 1: dilated conv + bias + mixin -> Z; returns the output pairs per frame.
    // TRLC-LINKS: REQ-SND-002
    fn conv_pass(&self, a: &mut Asm, ai: usize) -> usize {
        let la = &self.net.arrays[ai];
        let p = self.cp[ai];
        for s in [
            "B1 = PM(0, I12)",
            "L1 = PM(1, I12)",
            "I1 = PM(2, I12)",
            "M0 = PM(13, I12)",
            "M2 = PM(10, I12)",
            "M3 = PM(12, I12)",
            "MODIFY(I1, M0)",
            "M0 = PM(11, I12)",
            "M1 = 1",
            "B8 = DM(6, I4)",
            "L8 = DM(7, I4)",
            "M8 = 2",
            "I3 = wn_z",
            "L3 = 0",
            "M4 = 2",
            "I5 = wn_cond",
            "R2 = DM(wn_n)",
        ] {
            a.i(s);
        }
        let end = a.fresh("conv");
        a.i(format!("LCNTR = R2, DO {} UNTIL LCE", end));
        a.i("F2 = DM(I5, M4)");
        let npairs = if la.cfg.gated { p } else { p / 2 };
        let taps = ConvTaps {
            n: la.cfg.kernel_size * p,
            p,
            npairs,
        };
        for j in 0..npairs {
            taps.pair(a, j);
        }
        a.label(&end);
        a.i(format!("DM(I3, M4) = {}", last_acc(npairs)));
        npairs
    }

    /// `_wn_run(ctx, x, y)`: copies the context, then the condition pairs, the layer arrays and
    /// the output.
    // TRLC-LINKS: REQ-SND-002
    // ENGMODEL-LINKS: IF-SND-DSP-PROCESS-CALL, FLOW-SND-DSP-BLOCK-PROCESS, DO-SND-BLOCK-IO, DO-SND-DSP-STATE, SM-SND-DSP-INSTANCE, STATE-SND-DSP-INST-ACTIVE, TR-SND-DSP-INST-PROCESS, EVT-SND-DSP-PROCESS, TR-SND-DSP-INST-ACTIVATE, TR-SND-DSP-INST-DEACTIVATE, EVT-SND-DSP-ACTIVATE, EVT-SND-DSP-DEACTIVATE
    fn run_entry(&self, a: &mut Asm, kctx: usize) {
        a.i(".global _wn_run");
        a.label("_wn_run");
        a.comment("R4 = context (frames in its last word), R8 = x, R12 = y");
        a.i("ENTER");
        a.i("I0 = R4");
        a.i("I1 = wn_cur");
        let ce = a.fresh("ctx");
        a.i(format!("LCNTR = {kctx}, DO {ce} UNTIL LCE"));
        a.i("R0 = DM(I0, M6)");
        a.label(&ce);
        a.i("DM(I1, M6) = R0");
        a.i("R4 = PASS R8");
        a.i("R8 = PASS R12");
        a.i(format!("R12 = DM(wn_cur + {})", kctx - 1));
        // stores of data registers before SIMD is on (in SIMD they write a pair)
        a.i("DM(wn_n) = R12");
        a.i("DM(wn_xy) = R4");
        a.i("DM(wn_xy + 1) = R8");
        a.i(format!("BIT SET MODE1 {:#x}", PE));
        a.i("NOP");
        // condition pairs
        a.i("I1 = R4");
        a.i("L1 = 0");
        a.i("I2 = wn_cond");
        a.i("M1 = 1");
        a.i("M4 = 2");
        let end = a.fresh("cond");
        a.i("LCNTR = R12, DO ".to_string() + &end + " UNTIL LCE");
        a.i("F0 = DM(I1, M1)");
        a.label(&end);
        a.i("DM(I2, M4) = F0");
        for ai in 0..self.net.arrays.len() {
            self.run_array(a, ai);
        }
        emit_output(a);
    }

    /// Layer array `ai` in `_wn_run`: rechannel, the layers, the head rechannel.
    // TRLC-LINKS: REQ-SND-002, REQ-SND-204
    fn run_array(&self, a: &mut Asm, ai: usize) {
        let p = self.cp[ai];
        let nin = if ai == 0 { 1 } else { self.cp[ai - 1] };
        a.comment(&format!("layer array {}", ai));
        a.i("L0 = 0");
        a.i("L1 = 0");
        a.i("L3 = 0");
        a.i("R2 = DM(wn_n)");
        // rechannel into the first layer's history
        if ai == 0 {
            zero_head(a, p);
            a.i("I1 = DM(wn_xy)");
        } else {
            a.i(format!("I1 = wn_out{}", ai - 1));
        }
        let cb = ctx_base(self.net, ai);
        // the descriptor through I12 (DAG2): B3, L3, I3 are not read through their own DAG
        a.i(format!("I12 = DM(wn_cur + {})", cb + 4));
        a.i("NOP");
        a.i("NOP");
        a.i("B3 = PM(0, I12)");
        a.i("L3 = PM(1, I12)");
        a.i("I3 = PM(2, I12)");
        a.i(format!("B8 = DM(wn_cur + {cb})"));
        a.i(format!("L8 = DM(wn_cur + {})", cb + 1));
        a.i("R2 = DM(wn_n)");
        let rechannel = Dense {
            nin,
            npairs: p / 2,
            residual: false,
        };
        dense(a, rechannel);
        for li in 0..self.net.arrays[ai].layers.len() {
            a.i(format!("R0 = DM(wn_cur + {})", cb + 4 + li));
            a.i(format!("CALL wn_layer{ai}"));
        }
        self.head_rechannel(a, ai);
    }

    /// Head rechannel of array `ai`: into the next array's head accumulator, or the output
    /// pairs.
    // TRLC-LINKS: REQ-SND-002
    fn head_rechannel(&self, a: &mut Asm, ai: usize) {
        let cb = ctx_base(self.net, ai);
        a.i("L1 = 0");
        a.i("L3 = 0");
        a.i(format!("I1 = wn_head{ai}"));
        if ai + 1 < self.net.arrays.len() {
            a.i(format!("I3 = wn_head{}", ai + 1));
        } else {
            a.i("I3 = wn_y2");
        }
        a.i(format!("B8 = DM(wn_cur + {})", cb + 2));
        a.i(format!("L8 = DM(wn_cur + {})", cb + 3));
        a.i("R2 = DM(wn_n)");
        let head = Dense {
            nin: self.cp[ai],
            npairs: even(self.net.arrays[ai].cfg.head_size) / 2,
            residual: false,
        };
        dense(a, head);
    }
}

/// Gating: `a = t (s/2 + 1/2)`, `head += a`; Z frame `[t | s]` -> A frame.
// TRLC-LINKS: REQ-SND-002
fn gating_pass(a: &mut Asm, ai: usize, p: usize) {
    a.comment("gating pass");
    a.i("I10 = wn_z");
    a.i(format!("I11 = wn_z + {p}"));
    a.i("I1 = wn_a");
    a.i(format!("I0 = wn_head{ai}"));
    a.i("L0 = 0");
    a.i("L1 = 0");
    a.i("M4 = 2");
    a.i("M10 = 2");
    a.i(format!("M11 = {}", 2 * p));
    a.i("M9 = 2");
    a.i("F4 = 0.5");
    a.i("R2 = DM(wn_n)");
    let ge = a.fresh("gate_f");
    let gi = a.fresh("gate_c");
    a.i(format!("LCNTR = R2, DO {ge} UNTIL LCE"));
    a.i(format!("LCNTR = {}, DO {gi} UNTIL LCE", p / 2));
    a.i("F0 = PM(I10, M10)"); // t
    a.i("F1 = PM(I11, M10)"); // tanh(gate/2)
    a.i("F1 = F1 * F4, F8 = DM(I0, M5)");
    a.i("F1 = F1 + F4");
    a.i("F0 = F0 * F1"); // a
    a.i("F8 = F8 + F0, DM(I1, M4) = F0");
    a.label(&gi);
    a.i("DM(I0, M4) = F8");
    // next frame: both Z pointers skip the other half
    a.i(format!("MODIFY(I10, {p})"));
    a.label(&ge);
    a.i(format!("MODIFY(I11, {p})"));
}

/// Pass 3: residual 1x1 into the next history (skipped when the descriptor says so), then the
/// new write position into the descriptor.
// TRLC-LINKS: REQ-SND-002
fn residual_pass(a: &mut Asm, p: usize, gated: bool) {
    let skip = a.fresh("no1x1");
    a.comment("flag duplicated in words 14 and 15: the SIMD load fills R0 and S0");
    a.i("R0 = DM(14, I4)");
    a.i("R0 = PASS R0");
    a.i(format!("IF EQ JUMP {}", skip));
    a.i("B0 = PM(0, I12)");
    a.i("L0 = PM(1, I12)");
    a.i("I0 = PM(2, I12)");
    a.i("B3 = PM(3, I12)");
    a.i("L3 = PM(4, I12)");
    a.i("I13 = DM(5, I4)"); // pointer to the I3 start (I3 then not read through DAG1)
    a.i("B8 = DM(8, I4)");
    a.i("L8 = DM(9, I4)");
    a.i("NOP");
    a.i("I3 = PM(0, I13)");
    a.i(if gated { "I1 = wn_a" } else { "I1 = wn_z" });
    a.i("L1 = 0");
    a.i("R2 = DM(wn_n)");
    let res = Dense {
        nin: p,
        npairs: p / 2,
        residual: true,
    };
    dense(a, res);
    a.label(&skip);
    a.comment("in SISD: a SIMD store of I9 would write it to word 3 as well (PGR 2-13, 6-4)");
    a.i(format!("BIT CLR MODE1 {PEYEN:#x}"));
    a.i("NOP");
    a.i("DM(2, I4) = I9");
    a.i(format!("BIT SET MODE1 {PEYEN:#x}"));
    a.comment("(takes effect after the next instruction)");
    a.i("RTS");
}
