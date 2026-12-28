// ENGMODEL-OWNER-UNIT: FU-SND-BENCH
//! Budget measurements: run a kernel for a few blocks in the simulator, check it against the
//! reference, and turn the cycle count into cycles per sample and share of one DSP.

use crate::sim::{build, max_err, Bank, Dsp, Program, Src, CCLK_HZ};
use sound_ref::nam::WaveNet;

/// Sample rate of all budgets.
pub const FS: f64 = 48_000.0;

/// One measured kernel configuration.
#[derive(Clone, Debug, Default)]
pub struct Budget {
    pub name: String,
    pub block: usize,
    /// Steady-state cycles for one block (maximum over the measured blocks after the first).
    pub cycles_per_block: u64,
    pub cycles_per_sample: f64,
    /// Percent of one DSP at CCLK and 48 kHz.
    pub pct_dsp_48k: f64,
    /// Internal data memory (32-bit words) for state, weights and scratch.
    pub words_internal: usize,
    pub words_ddr2: usize,
    /// Code size in 48-bit instruction words.
    pub code_words: usize,
    /// Max |dsp - ref| / max |ref|.
    pub rel_err: f64,
    /// Free-form notes (method, what is estimated rather than simulated).
    pub note: String,
}

impl Budget {
    // TRLC-LINKS: REQ-SND-403
    pub fn finish(mut self) -> Budget {
        self.cycles_per_sample = self.cycles_per_block as f64 / self.block as f64;
        self.pct_dsp_48k = 100.0 * self.cycles_per_sample * FS / CCLK_HZ as f64;
        self
    }
    // ENGMODEL-LINKS: IF-SND-BENCH-REPORT, DO-SND-BUDGET
    // TRLC-LINKS: REQ-SND-404
    pub fn to_json(&self) -> String {
        format!(
            "{{\"name\":\"{}\",\"block\":{},\"cycles_per_block\":{},\"cycles_per_sample\":{:.2},\"pct_dsp_48k\":{:.3},\"words_internal\":{},\"words_ddr2\":{},\"code_words\":{},\"rel_err\":{:e},\"note\":\"{}\"}}",
            self.name.replace('"', "'"),
            self.block,
            self.cycles_per_block,
            self.cycles_per_sample,
            self.pct_dsp_48k,
            self.words_internal,
            self.words_ddr2,
            self.code_words,
            self.rel_err,
            self.note.replace('"', "'")
        )
    }
    /// Instances that fit in one DSP if nothing else ran (floor of 100 / pct).
    // TRLC-LINKS: REQ-SND-403
    pub fn instances(&self) -> usize {
        if self.pct_dsp_48k <= 0.0 {
            0
        } else {
            (100.0 / self.pct_dsp_48k).floor() as usize
        }
    }
}

/// Block size and number of blocks of one measurement.
#[derive(Clone, Copy, Debug)]
pub struct Run {
    pub block: usize,
    pub blocks: usize,
}

/// A voice-bank measurement: `voices` voices, `blocks` blocks of `block` samples.
#[derive(Clone, Copy, Debug)]
pub struct Voices {
    pub voices: usize,
    pub block: usize,
    pub blocks: usize,
}

/// A kernel entry point and the state (context) address it is called with.
struct Kernel<'a> {
    func: &'a str,
    state: u32,
}

/// Internal words still free in blocks 1 to 3.
// TRLC-LINKS: REQ-SND-020
fn free_words(d: &Dsp) -> u32 {
    d.free(Bank::B1) + d.free(Bank::B2) + d.free(Bank::B3)
}

/// The bench's test signal at the bench rate `FS`: `n` samples from `seed`, peak about `amp`.
// TRLC-LINKS: REQ-SND-020, REQ-SND-010
fn bench_signal(n: usize, seed: u64, amp: f32) -> Vec<f32> {
    sound_ref::rng::test_signal(sound_ref::rng::SignalSpec {
        n,
        sr: FS as f32,
        seed,
        amp,
    })
}

impl Dsp {
    /// Runs `func(x, y, n)` on `run.blocks` blocks of `x`; returns (maximum cycles over the
    /// blocks after the first, or of the only block, output).
    // TRLC-LINKS: REQ-SND-020, REQ-SND-401, REQ-SND-010
    fn run_xyn(&mut self, func: &str, x: &[f32], run: Run) -> Result<(u64, Vec<f32>), String> {
        let (block, blocks) = (run.block, run.blocks);
        let xa = self.alloc(Bank::B1, block);
        let ya = self.alloc(Bank::B1, block);
        let mut got = Vec::new();
        let mut cyc = 0u64;
        for b in 0..blocks {
            self.write_f32(xa, &x[b * block..(b + 1) * block]);
            let c = self.call(func, &[xa, ya, block as u32])?;
            if b > 0 || blocks == 1 {
                cyc = cyc.max(c);
            }
            got.extend(self.read_f32(ya, block));
        }
        Ok((cyc, got))
    }

    /// Runs a `(x, y)` block kernel on the blocks of `b` samples of `x`; returns (max cycles
    /// after the first block, output).
    // TRLC-LINKS: REQ-SND-020, REQ-SND-401, REQ-SND-010
    fn run_xy(&mut self, func: &str, x: &[f32], b: usize) -> Result<(u64, Vec<f32>), String> {
        let xa = self.alloc(Bank::B1, b);
        let ya = self.alloc(Bank::B1, b);
        let mut got = Vec::new();
        let mut cyc = 0;
        for (i, c) in x.chunks(b).enumerate() {
            self.write_f32(xa, c);
            let k = self.call(func, &[xa, ya])?;
            if i > 0 {
                cyc = cyc.max(k);
            }
            got.extend(self.read_f32(ya, b));
        }
        Ok((cyc, got))
    }

    /// Runs `func(state, x, y, n)` on the chunks of `b` samples of `x`; returns (max cycles
    /// after the first chunk, output).
    // TRLC-LINKS: REQ-SND-020, REQ-SND-401, REQ-SND-010
    fn run_state_xyn(&mut self, k: Kernel, x: &[f32], b: usize) -> Result<(u64, Vec<f32>), String> {
        let xa = self.alloc(Bank::B1, b);
        let ya = self.alloc(Bank::B1, b);
        let mut got = Vec::new();
        let mut cyc = 0;
        for (i, c) in x.chunks(b).enumerate() {
            self.write_f32(xa, c);
            let n = self.call(k.func, &[k.state, xa, ya, c.len() as u32])?;
            if i > 0 {
                cyc = cyc.max(n);
            }
            got.extend(self.read_f32(ya, c.len()));
        }
        Ok((cyc, got))
    }

    /// Runs a stereo voice-bank kernel `func(state, 0, out_l, out_r, b)` for `v.blocks` blocks
    /// against `reference(b)` (left, right); returns (max cycles after the first block, max
    /// error, max |reference|) over left then right.
    // TRLC-LINKS: REQ-SND-020, REQ-SND-401, REQ-SND-010
    fn run_stereo(
        &mut self,
        k: Kernel,
        v: Voices,
        reference: &mut dyn FnMut(usize) -> (Vec<f32>, Vec<f32>),
    ) -> Result<(u64, f32, f32), String> {
        let b = v.block;
        let ol = self.alloc(Bank::B1, b);
        let or = self.alloc(Bank::B1, b);
        let (mut gl, mut gr, mut wl, mut wr) = (vec![], vec![], vec![], vec![]);
        let mut cyc = 0;
        for i in 0..v.blocks {
            let c = self.call(k.func, &[k.state, 0, ol, or, b as u32])?;
            if i > 0 {
                cyc = cyc.max(c);
            }
            gl.extend(self.read_f32(ol, b));
            gr.extend(self.read_f32(or, b));
            let (l, rr) = reference(b);
            wl.extend(l);
            wr.extend(rr);
        }
        gl.extend(gr);
        wl.extend(wr);
        let (e, m) = max_err(&gl, &wl);
        Ok((cyc, e, m))
    }
}

/// WaveNet: generated kernel against `WaveNet::process` with DSP activations.
// TRLC-LINKS: REQ-SND-020, REQ-SND-010, REQ-SND-002
pub fn wavenet(name: &str, net: &WaveNet, run: Run) -> Result<Budget, String> {
    let k = sound_dsp::wavenet::generate(net, run.block)?;
    let p = build(&[Src::Asm("wn.s", &k.asm)])?;
    let mut d = Dsp::new(&p)?;
    let x = bench_signal(run.block * run.blocks, 3, 0.8);
    let want = net.process(&mut net.state(), &x, true);
    let (cyc, got) = d.run_xyn("_wn_process", &x, run)?;
    let (e, m) = max_err(&got, &want);
    Ok(Budget {
        name: name.into(),
        block: run.block,
        cycles_per_block: cyc,
        words_internal: k.mem.data_words(),
        code_words: k.mem.code_words,
        rel_err: (e / m.max(1e-9)) as f64,
        note: format!(
            "hist {}K b1 + {}K b3, weights {}K",
            k.mem.hist_block1 / 1024,
            k.mem.hist_block3 / 1024,
            k.mem.weights / 1024
        ),
        ..Default::default()
    }
    .finish())
}

/// LSTM: generated kernel against `Lstm::process` with DSP activations.
// TRLC-LINKS: REQ-SND-020, REQ-SND-010, REQ-SND-002
pub fn lstm(name: &str, m: &sound_ref::nam::Lstm, run: Run) -> Result<Budget, String> {
    let k = sound_dsp::lstm::generate(m, run.block)?;
    let p = build(&[Src::Asm("ls.s", &k.asm)])?;
    let mut d = Dsp::new(&p)?;
    let x = bench_signal(run.block * run.blocks, 4, 0.8);
    let want = m.process(&mut m.state(), &x, true);
    let (cyc, got) = d.run_xyn("_ls_process", &x, run)?;
    let (e, mx) = max_err(&got, &want);
    Ok(Budget {
        name: name.into(),
        block: run.block,
        cycles_per_block: cyc,
        words_internal: k.data_words,
        code_words: k.code_words,
        rel_err: (e / mx.max(1e-9)) as f64,
        note: format!("{} MAC/sample", m.macs()),
        ..Default::default()
    }
    .finish())
}

// TRLC-LINKS: REQ-SND-020, REQ-SND-010
fn test_ir(n: usize, seed: u64) -> Vec<f32> {
    let mut r = sound_ref::rng::Rng::new(seed);
    (0..n)
        .map(|k| r.uniform(1.0) * (-(k as f32) / n as f32 * 6.0).exp())
        .collect()
}

/// Uniformly partitioned FFT convolution of an `n`-tap IR, block `b`.
// TRLC-LINKS: REQ-SND-020, REQ-SND-010, REQ-SND-003
pub fn upols(n: usize, b: usize) -> Result<Budget, String> {
    let h = test_ir(n, 5);
    let k = sound_dsp::conv::generate(&h, b)?;
    let p = build(&[Src::Asm("cv.s", &k.asm)])?;
    let mut d = Dsp::new(&p)?;
    let blocks = (n / b + 3).clamp(4, 12);
    let x = bench_signal(b * blocks, 8, 0.8);
    let want = sound_ref::conv::Upols::new(&h, b).process(&x);
    let (cyc, got) = d.run_xy("_cv_process", &x, b)?;
    let (e, m) = max_err(&got, &want);
    Ok(Budget {
        name: format!("conv-upols-{n}"),
        block: b,
        cycles_per_block: cyc,
        words_internal: k.data_words,
        code_words: k.code_words,
        rel_err: (e / m.max(1e-9)) as f64,
        note: format!("{} partitions of {}", k.partitions, b),
        ..Default::default()
    }
    .finish())
}

/// Direct SIMD FIR on the core.
// TRLC-LINKS: REQ-SND-020, REQ-SND-010
pub fn fir(n: usize, b: usize) -> Result<Budget, String> {
    let h = test_ir(n, 6);
    let k = sound_dsp::fir::generate(&h, b)?;
    let p = build(&[Src::Asm("fir.s", &k.asm)])?;
    let mut d = Dsp::new(&p)?;
    let x = bench_signal(b * 4, 8, 0.8);
    let want = sound_ref::conv::fir_direct(&h, &x);
    let (cyc, got) = d.run_xy("_fir_process", &x, b)?;
    let (e, m) = max_err(&got, &want);
    Ok(Budget {
        name: format!("conv-fir-core-{n}"),
        block: b,
        cycles_per_block: cyc,
        words_internal: k.data_words,
        code_words: k.code_words,
        rel_err: (e / m.max(1e-9)) as f64,
        note: "direct form, 2 outputs per instruction".into(),
        ..Default::default()
    }
    .finish())
}

/// FIR accelerator (HWR ch. 7 "FIR Throughput"): PCLK cycles per channel and window W for
/// N <= 1024 taps: `49 + 4 N + W (N/4 + 2)`; longer filters run as ceil(N/1024) passes with
/// partial sums. PCLK = CCLK/2. Returned as the accelerator's busy share (the core only
/// sets up the TCB chain and takes one interrupt per block, about 100 CCLK).
// TRLC-LINKS: REQ-SND-020
pub fn fir_accel(n: usize, b: usize) -> Budget {
    let passes = n.div_ceil(1024);
    let per = n.div_ceil(passes);
    let pclk = passes * (49 + 4 * per + b * (per / 4 + 2));
    let cclk_equiv = 2 * pclk as u64;
    Budget {
        name: format!("conv-fir-accel-{n}"),
        block: b,
        cycles_per_block: cclk_equiv,
        words_internal: n + n + 2 * b,
        note: format!(
            "HWR formula, accelerator busy share (runs beside the core; core cost ~100 CCLK/block); {} pass(es)",
            passes
        ),
        ..Default::default()
    }
    .finish()
}

/// Measured transform cost (everything except the MAC) and MAC cost per bin and partition of
/// the UPOLS kernel at partition size `p`.
// TRLC-LINKS: REQ-SND-020, REQ-SND-003
pub fn upols_parts(p: usize) -> Result<(f64, f64), String> {
    let one = upols(p, p)?.cycles_per_block as f64;
    let four = upols(4 * p, p)?.cycles_per_block as f64;
    let mac = (four - one) / (3.0 * (p + 2) as f64);
    Ok((one - mac * (p + 2) as f64, mac))
}

/// Non-uniform partitioning (Garcia 2002; Wefers 2015 ch. 5): the cheapest scheme over all
/// sets of partition sizes `B 2^i` (i <= 5, P <= 1024), where a segment of size P > B starts
/// at an offset >= 2P (so its transforms can be spread over its P/B blocks) and each size
/// gets the fewest partitions that reach the next size's start. Costs from measured UPOLS
/// parts (`parts(P)` = transform cycles per block of P, MAC cycles per bin and partition).
// TRLC-LINKS: REQ-SND-020, REQ-SND-003
pub fn nupols(n: usize, b: usize, parts: &dyn Fn(usize) -> (f64, f64)) -> Budget {
    let (cps, scheme) = nupols_scheme(n, b, parts);
    let words: usize = scheme.iter().map(|&(p, c)| 4 * c * (p + 2) + 8 * p).sum();
    let mut bdg = Budget {
        name: format!("conv-nupols-{n}"),
        block: b,
        cycles_per_block: (cps * b as f64).round() as u64,
        words_internal: words,
        note: format!(
            "computed from measured UPOLS parts, best scheme {:?} (size, count), transforms spread evenly",
            scheme
        ),
        ..Default::default()
    }
    .finish();
    bdg.cycles_per_sample = cps;
    bdg.pct_dsp_48k = 100.0 * cps * FS / CCLK_HZ as f64;
    bdg
}

/// The cheapest scheme and its cycles per sample (see [`nupols`]).
// TRLC-LINKS: REQ-SND-020, REQ-SND-003
pub fn nupols_scheme(
    n: usize,
    b: usize,
    parts: &dyn Fn(usize) -> (f64, f64),
) -> (f64, Vec<(usize, usize)>) {
    let sizes: Vec<usize> = (0..6)
        .map(|i| b << i)
        .filter(|&p| p <= 1024.max(b))
        .collect();
    let mut best: Option<(f64, Vec<(usize, usize)>)> = None;
    for mask in 0..(1u32 << (sizes.len() - 1)) {
        let scheme = scheme_of(&size_set(&sizes, b, mask), n);
        let cps = scheme_cost(&scheme, parts);
        if best.as_ref().is_none_or(|(c, _)| cps < *c) {
            best = Some((cps, scheme));
        }
    }
    best.unwrap()
}

/// The partition sizes `mask` selects from `sizes` (bit i - 1 for `sizes[i]`), after `b`.
// TRLC-LINKS: REQ-SND-003
fn size_set(sizes: &[usize], b: usize, mask: u32) -> Vec<usize> {
    let mut set = vec![b];
    for (i, &p) in sizes.iter().enumerate().skip(1) {
        if mask & (1 << (i - 1)) != 0 {
            set.push(p);
        }
    }
    set
}

/// (size, count) per partition size of `set` for an `n`-tap IR: each size gets the fewest
/// partitions that reach the next size's start (twice that size).
// TRLC-LINKS: REQ-SND-003
fn scheme_of(set: &[usize], n: usize) -> Vec<(usize, usize)> {
    let mut scheme = Vec::new();
    let mut off = 0usize;
    for (k, &p) in set.iter().enumerate() {
        if off >= n {
            break;
        }
        let target = if k + 1 < set.len() {
            (2 * set[k + 1]).min(n)
        } else {
            n
        };
        let mut c = 0;
        while off < target {
            off += p;
            c += 1;
        }
        if c > 0 {
            scheme.push((p, c));
        }
    }
    scheme
}

/// Cycles per sample of a scheme from the measured UPOLS parts.
// TRLC-LINKS: REQ-SND-020, REQ-SND-003
fn scheme_cost(scheme: &[(usize, usize)], parts: &dyn Fn(usize) -> (f64, f64)) -> f64 {
    scheme
        .iter()
        .map(|&(p, c)| {
            let (t, mac) = parts(p);
            (t + c as f64 * (p + 2) as f64 * mac) / p as f64
        })
        .sum()
}

impl sound_dsp::blocks::Mem for Dsp {
    // TRLC-LINKS: REQ-SND-020
    fn alloc(&mut self, bank: u8, init: &[u32]) -> u32 {
        let b = match bank {
            1 => Bank::B1,
            2 => Bank::B2,
            4 => Bank::Ext,
            _ => Bank::B3,
        };
        let a = Dsp::alloc(self, b, init.len());
        self.write_u32(a, init);
        a
    }
    // TRLC-LINKS: REQ-SND-020
    fn write(&mut self, addr: u32, w: &[u32]) {
        self.write_u32(addr, w);
    }
}

/// An effect/instrument block for [`fx_block`]: kernel `name` with state built by `state`,
/// against the reference block `reference`, reported as `label`.
pub struct Fx<'a> {
    pub label: &'a str,
    pub name: &'a str,
    pub reference: &'a mut dyn sound_ref::fx::Block,
    pub state: &'a dyn Fn(&mut Dsp) -> u32,
}

impl std::fmt::Debug for Fx<'_> {
    // TRLC-LINKS: REQ-SND-010
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Fx")
            .field("label", &self.label)
            .field("name", &self.name)
            .finish_non_exhaustive()
    }
}

/// FX_ONLY=prefix measures only the blocks whose label starts with it.
fn fx_skipped(label: &str) -> bool {
    std::env::var("FX_ONLY").is_ok_and(|only| !label.starts_with(&only))
}

/// The kernel source of block `name` (the plate's is generated per instance).
// TRLC-LINKS: REQ-SND-020
fn fx_source(name: &str) -> String {
    if name == "plate" {
        PLATE_SRC.with(|p| p.borrow().clone())
    } else {
        sound_dsp::blocks::source(name)
    }
}

/// Code words of the program's text sections.
// TRLC-LINKS: REQ-SND-020
fn code_words(p: &Program) -> usize {
    p.section_sizes()
        .iter()
        .filter(|s| s.0.starts_with(".text"))
        .map(|s| s.2)
        .sum::<usize>()
}

/// An effect/instrument block (see [`Fx`]) on input `x`, block size `b`.
// TRLC-LINKS: REQ-SND-020, REQ-SND-010
pub fn fx_block(fx: Fx, b: usize, x: &[f32]) -> Result<Budget, String> {
    if fx_skipped(fx.label) {
        return Err(format!("{}: skipped (FX_ONLY)", fx.label));
    }
    let src = fx_source(fx.name);
    let p = build(&[Src::Asm(fx.name, &src)])?;
    let mut d = Dsp::new(&p)?;
    let used0 = free_words(&d);
    let s = (fx.state)(&mut d);
    let used = used0 - free_words(&d);
    let want = fx.reference.process(x);
    let func = format!("_{}_process", fx.name);
    let (cyc, got) = d.run_state_xyn(
        Kernel {
            func: &func,
            state: s,
        },
        x,
        b,
    )?;
    let (e, m) = max_err(&got, &want);
    Ok(Budget {
        name: fx.label.into(),
        block: b,
        cycles_per_block: cyc,
        words_internal: used as usize,
        code_words: code_words(&p),
        rel_err: (e / m.max(1e-9)) as f64,
        ..Default::default()
    }
    .finish())
}

thread_local! {
    static PLATE_SRC: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) };
}

/// The [`fx_block`] results at one block size, on the test signal or a constant 1 input.
struct FxSet<'a> {
    b: usize,
    x: &'a [f32],
    ones: &'a [f32],
    out: Vec<Result<Budget, String>>,
}

impl FxSet<'_> {
    /// Measures `fx` on the test signal.
    // TRLC-LINKS: REQ-SND-020, REQ-SND-010
    fn on_x(&mut self, fx: Fx) {
        let r = fx_block(fx, self.b, self.x);
        self.out.push(r);
    }
    /// Measures `fx` on a constant 1 input (oscillators, envelopes, drums).
    // TRLC-LINKS: REQ-SND-020, REQ-SND-010
    fn on_ones(&mut self, fx: Fx) {
        let r = fx_block(fx, self.b, self.ones);
        self.out.push(r);
    }
}

/// All effect blocks at block size `b`.
// TRLC-LINKS: REQ-SND-020, REQ-SND-010
pub fn fx_all(b: usize) -> Vec<Result<Budget, String>> {
    let fs = FS as f32;
    // long enough for the reverbs' feedback (longest FDN line 3169 samples)
    let n = b * (8192 / b);
    let x = bench_signal(n, 11, 0.8);
    let ones = vec![1.0f32; n];
    let mut set = FxSet {
        b,
        x: &x,
        ones: &ones,
        out: Vec::new(),
    };
    fx_filters(&mut set, fs);
    fx_modulation(&mut set, fs);
    fx_sources(&mut set, fs);
    fx_drums(&mut set, fs);
    fx_plate_and_env(&mut set, fs);
    fx_ports(&mut set, fs);
    fx_firmware(&mut set);
    let sv = sound_ref::fx::Svf::lowpass(1200.0, 2.0, fs);
    let mut r = sv.clone();
    set.on_x(Fx {
        label: "svf",
        name: "svf",
        reference: &mut r,
        state: &|d| sound_dsp::blocks::svf(d, &sv),
    });
    set.out
}

/// Biquad cascades of 1, 4 and 10 sections.
// TRLC-LINKS: REQ-SND-020, REQ-SND-010
fn fx_filters(set: &mut FxSet, fs: f32) {
    use sound_ref::fx::*;
    for ns in [1usize, 4, 10] {
        let mut secs = vec![rbj_highpass(80.0, 0.7, fs), rbj_lowpass(6000.0, 0.7, fs)];
        for k in 0..ns {
            secs.push(rbj_peak((200.0 * (k + 1) as f32, 1.2, 3.0), fs));
        }
        secs.truncate(ns);
        let bq = BiquadCascade::new(secs);
        let mut r = bq.clone();
        set.on_x(Fx {
            label: &format!("biquad-x{ns}"),
            name: "biquad",
            reference: &mut r,
            state: &|d| sound_dsp::blocks::biquad(d, &bq),
        });
    }
}

/// Chorus, flanger, phaser, FDN reverb, gate and compressor.
// TRLC-LINKS: REQ-SND-020, REQ-SND-010
fn fx_modulation(set: &mut FxSet, fs: f32) {
    use sound_ref::fx::*;
    for (label, md) in [
        ("chorus", ModDelay::chorus(fs)),
        ("flanger", ModDelay::flanger(fs)),
    ] {
        let mut r = md.clone();
        set.on_x(Fx {
            label,
            name: "moddelay",
            reference: &mut r,
            state: &|d| sound_dsp::blocks::moddelay(d, &md),
        });
    }
    let ph = Phaser::new(6, fs);
    let mut r = ph.clone();
    set.on_x(Fx {
        label: "phaser-6",
        name: "phaser",
        reference: &mut r,
        state: &|d| sound_dsp::blocks::phaser(d, &ph),
    });
    let fdn = Fdn::new(1.8, fs, 0.3);
    let mut r = fdn.clone();
    set.on_x(Fx {
        label: "fdn-8",
        name: "fdn",
        reference: &mut r,
        state: &|d| sound_dsp::blocks::fdn(d, &fdn),
    });
    fx_dynamics(set, fs);
}

/// Gate and compressor.
// TRLC-LINKS: REQ-SND-020, REQ-SND-010
fn fx_dynamics(set: &mut FxSet, fs: f32) {
    use sound_ref::fx::*;
    let g = Gate::new(fs);
    let mut r = g.clone();
    set.on_x(Fx {
        label: "gate",
        name: "gate",
        reference: &mut r,
        state: &|d| sound_dsp::blocks::gate(d, &g),
    });
    let c = Compressor::new(fs);
    let mut r = c.clone();
    set.on_x(Fx {
        label: "compressor",
        name: "comp",
        reference: &mut r,
        state: &|d| sound_dsp::blocks::comp(d, &c),
    });
}

/// Oscillators and the ADSR envelope.
// TRLC-LINKS: REQ-SND-020, REQ-SND-010
fn fx_sources(set: &mut FxSet, fs: f32) {
    use sound_ref::fx::*;
    let n = set.ones.len();
    for (label, o) in [
        ("osc-saw", Osc::new(220.0, fs, false)),
        ("osc-square", Osc::new(330.0, fs, true)),
    ] {
        let mut r = o.clone();
        set.on_ones(Fx {
            label,
            name: "osc",
            reference: &mut r,
            state: &|d| sound_dsp::blocks::osc(d, &o),
        });
    }
    let e = Adsr::new(AdsrMs::new([5.0, 50.0, 0.5, 100.0]), n / 2, fs);
    let mut r = e.clone();
    set.on_ones(Fx {
        label: "adsr",
        name: "adsr",
        reference: &mut r,
        state: &|d| sound_dsp::blocks::adsr(d, &e),
    });
}

/// Kick, snare, tom and perc.
// TRLC-LINKS: REQ-SND-020, REQ-SND-010
fn fx_drums(set: &mut FxSet, fs: f32) {
    use sound_ref::fx::*;
    let k = Kick::new(fs);
    let mut r = k.clone();
    set.on_ones(Fx {
        label: "kick",
        name: "kick",
        reference: &mut r,
        state: &|d| sound_dsp::blocks::kick(d, &k),
    });
    let sn = Snare::new(fs);
    let mut r = sn.clone();
    set.on_ones(Fx {
        label: "snare",
        name: "snare",
        reference: &mut r,
        state: &|d| sound_dsp::blocks::snare(d, &sn),
    });
    let tom = Kick::tom(140.0, fs);
    let mut r = tom.clone();
    set.on_ones(Fx {
        label: "tom",
        name: "kick",
        reference: &mut r,
        state: &|d| sound_dsp::blocks::kick(d, &tom),
    });
    let pc = Snare::perc(560.0, 845.0, fs);
    let mut r = pc.clone();
    set.on_ones(Fx {
        label: "perc",
        name: "snare",
        reference: &mut r,
        state: &|d| sound_dsp::blocks::snare(d, &pc),
    });
    fx_noise_drums(set, fs);
}

/// Clap and hat.
// TRLC-LINKS: REQ-SND-020, REQ-SND-010
fn fx_noise_drums(set: &mut FxSet, fs: f32) {
    use sound_ref::fx::*;
    let cl = Clap::new(fs);
    let mut r = cl.clone();
    set.on_ones(Fx {
        label: "clap",
        name: "clap",
        reference: &mut r,
        state: &|d| sound_dsp::blocks::clap(d, &cl),
    });
    let h = Hat::new(fs);
    let mut r = h.clone();
    set.on_ones(Fx {
        label: "hat",
        name: "hat",
        reference: &mut r,
        state: &|d| sound_dsp::blocks::hat(d, &h),
    });
}

/// The plate reverb (generated kernel), octaver and envelope filter.
// TRLC-LINKS: REQ-SND-020, REQ-SND-010
fn fx_plate_and_env(set: &mut FxSet, fs: f32) {
    use sound_ref::fx::*;
    let pl = Plate::new(fs);
    let k = sound_dsp::plate::generate(&pl);
    PLATE_SRC.with(|p| *p.borrow_mut() = k.asm.clone());
    let mut r = pl.clone();
    let plate = fx_block(
        Fx {
            label: "plate",
            name: "plate",
            reference: &mut r,
            state: &|_| 0,
        },
        set.b,
        set.x,
    )
    .map(|mut bd| {
        bd.words_internal = k.data_words;
        bd
    });
    set.out.push(plate);
    let oc = Octaver::new(fs);
    let mut r = oc.clone();
    set.on_x(Fx {
        label: "octaver",
        name: "octaver",
        reference: &mut r,
        state: &|d| sound_dsp::blocks::octaver(d, &oc),
    });
    let ef = EnvFilter::new(fs);
    let mut r = ef.clone();
    set.on_x(Fx {
        label: "envfilter",
        name: "envfilter",
        reference: &mut r,
        state: &|d| sound_dsp::blocks::envfilter(d, &ef),
    });
}

/// The ported blocks: ladder filter, tone stack, tube stage.
// TRLC-LINKS: REQ-SND-020, REQ-SND-010
fn fx_ports(set: &mut FxSet, fs: f32) {
    use sound_ref::port::*;
    let ld = Ladder::new(
        LadderKnobs {
            cutoff: 900.0,
            reso: 0.6,
            gain_comp: false,
        },
        fs,
    );
    let mut r = ld.clone();
    set.on_x(Fx {
        label: "ladder (Surge Huovilainen)",
        name: "ladder",
        reference: &mut r,
        state: &|d| sound_dsp::blocks::ladder(d, &ld),
    });
    let ts = Tonestack::new(
        &STACK_TWEED,
        Knobs {
            bass: 0.6,
            middle: 0.4,
            treble: 0.7,
        },
        fs as f64,
    );
    let mut r = ts.clone();
    set.on_x(Fx {
        label: "tonestack (Guitarix, tweed-style)",
        name: "iir3",
        reference: &mut r,
        state: &|d| sound_dsp::blocks::tonestack(d, &ts),
    });
    let tb = TubeStage::new_12ax7(3.0, fs);
    let mut r = tb.clone();
    set.on_x(Fx {
        label: "tube stage (Guitarix 12AX7)",
        name: "tube",
        reference: &mut r,
        state: &|d| sound_dsp::blocks::tube(d, &tb),
    });
}

/// A firmware engine block (its own state struct and process function) as a reference block.
struct FwBlock<T>(T, fn(&mut T, &[f32]) -> Vec<f32>);

impl<T> sound_ref::fx::Block for FwBlock<T> {
    // TRLC-LINKS: REQ-SND-010
    fn process(&mut self, x: &[f32]) -> Vec<f32> {
        (self.1)(&mut self.0, x)
    }
}

/// The firmware engine's octaver and envelope filter (its own state structs).
// TRLC-LINKS: REQ-SND-020, REQ-SND-010
fn fx_firmware(set: &mut FxSet) {
    let fo = sound_ref::fw::Octaver::new([1.0, 0.7, 0.3, 0.2, 600.0, 400.0]);
    let mut r = FwBlock(fo.clone(), sound_ref::fw::Octaver::process);
    set.on_x(Fx {
        label: "fw octaver (engine semantics)",
        name: "fwoct",
        reference: &mut r,
        state: &|d| sound_dsp::blocks::fw_octaver(d, &fo),
    });
    for mode in 0..3 {
        let fe = sound_ref::fw::EnvFilter::new([
            0.6,
            200.0,
            4.0,
            4.0,
            mode as f32,
            0.0,
            5.0,
            150.0,
            0.8,
        ]);
        let mut r = FwBlock(fe.clone(), sound_ref::fw::EnvFilter::process);
        set.on_x(Fx {
            label: &format!("fw envfilter mode {mode}"),
            name: "fwenv",
            reference: &mut r,
            state: &|d| sound_dsp::blocks::fw_envfilter(d, &fe),
        });
    }
}

/// GRU: generated kernel against `Gru::process` with DSP activations.
// TRLC-LINKS: REQ-SND-020, REQ-SND-010, REQ-SND-002
pub fn gru(name: &str, m: &sound_ref::nam::Gru, run: Run) -> Result<Budget, String> {
    let k = sound_dsp::gru::generate(m, run.block)?;
    let p = build(&[Src::Asm("gr.s", &k.asm)])?;
    let mut d = Dsp::new(&p)?;
    let x = bench_signal(run.block * run.blocks, 4, 0.8);
    let want = m.process(&mut vec![0.0; m.hidden], &x, true);
    let (cyc, got) = d.run_xyn("_gru_process", &x, run)?;
    let (e, mx) = max_err(&got, &want);
    Ok(Budget {
        name: name.into(),
        block: run.block,
        cycles_per_block: cyc,
        words_internal: k.data_words,
        code_words: k.code_words,
        rel_err: (e / mx.max(1e-9)) as f64,
        note: format!("{} MAC/sample", m.macs()),
        ..Default::default()
    }
    .finish())
}

/// Cab IR on the FIR accelerator, simulated (adsp2146x FIR model, HWR ch. 7 timing), through
/// the libsharc-rt polling driver: cycles are the core's wait for the accelerator.
// TRLC-LINKS: REQ-SND-020, REQ-SND-010
#[cfg(feature = "cc")]
pub fn fir_accel_sim(n: usize, b: usize) -> Result<Budget, String> {
    let h = test_ir(n, 6);
    let src = include_str!("../../sound-dsp/c/cab_accel.c");
    let p = build(&[
        Src::C("cab_accel.c", src),
        Src::C("accel.c", libsharc_rt::ACCEL_C),
        Src::C("rt.c", libsharc_rt::RT_C),
    ])?;
    let mut d = Dsp::new(&p)?;
    let ha = d.put_f32(Bank::B2, &h);
    let st = d.put_f32(Bank::B1, &vec![0.0; n.max(2) - 1]);
    let wk = d.alloc(Bank::B3, 2 * n - 1 + b);
    let s = d.alloc(Bank::B1, 4);
    d.write_u32(s, &[ha, n as u32, st, wk]);
    let x = bench_signal(b * 4, 8, 0.8);
    let want = sound_ref::conv::fir_direct(&h, &x);
    let xa = d.alloc(Bank::B1, b);
    let ya = d.alloc(Bank::B1, b);
    let mut got = Vec::new();
    let mut cyc = 0;
    for (i, c) in x.chunks(b).enumerate() {
        d.write_f32(xa, c);
        let k = d.call("_cab_accel_process", &[s, xa, ya, b as u32])?;
        if i > 0 {
            cyc = cyc.max(k);
        }
        got.extend(d.read_f32(ya, b));
    }
    let (e, m) = max_err(&got, &want);
    Ok(Budget {
        name: format!("conv-fir-accel-sim-{n}"),
        block: b,
        cycles_per_block: cyc,
        words_internal: 3 * n + b,
        rel_err: (e / m.max(1e-9)) as f64,
        note: "simulated accelerator, polling driver (core waits); C driver compiled by sharc-cc"
            .into(),
        ..Default::default()
    }
    .finish())
}

/// VA voice bank: `voices` voices (even), stereo, against `sound_ref::synth::VaBank`.
// TRLC-LINKS: REQ-SND-020, REQ-SND-010
pub fn va_bank(voices: usize, b: usize, blocks: usize) -> Result<Budget, String> {
    let bank = sound_ref::synth::VaBank::demo(voices, FS as f32);
    let p = build(&[Src::Asm("va.s", &sound_dsp::synth::va_bank_asm())])?;
    let mut d = Dsp::new(&p)?;
    let s = sound_dsp::synth::va_state(&mut d, &bank, b);
    let ol = d.alloc(Bank::B1, b);
    let or = d.alloc(Bank::B1, b);
    let mut r = bank.clone();
    let (mut gl, mut gr, mut wl, mut wr) = (vec![], vec![], vec![], vec![]);
    let mut cyc = 0;
    for i in 0..blocks {
        let k = d.call("_va_bank", &[s, 0, ol, or, b as u32])?;
        if i > 0 {
            cyc = cyc.max(k);
        }
        gl.extend(d.read_f32(ol, b));
        gr.extend(d.read_f32(or, b));
        let (l, rr) = r.block(b);
        wl.extend(l);
        wr.extend(rr);
    }
    gl.extend(gr);
    wl.extend(wr);
    let (e, m) = max_err(&gl, &wl);
    Ok(Budget {
        name: format!("va-bank-{voices}"),
        block: b,
        cycles_per_block: cyc,
        words_internal: 4 + voices * sound_dsp::synth::va::N + 4 * b,
        rel_err: (e / m.max(1e-9)) as f64,
        note: format!("{} voices, stereo, SIMD voice pairs", voices),
        ..Default::default()
    }
    .finish())
}

/// FM 4-operator bank: `voices` voices (even), stereo, against `sound_ref::synth::FmBank`.
// TRLC-LINKS: REQ-SND-020, REQ-SND-010
pub fn fm_bank(voices: usize, b: usize, blocks: usize) -> Result<Budget, String> {
    let bank = sound_ref::synth::FmBank::demo(voices, FS as f32, b);
    let p = build(&[Src::Asm("fm.s", &sound_dsp::synth::fm_bank_asm())])?;
    let mut d = Dsp::new(&p)?;
    let s = sound_dsp::synth::fm_state(&mut d, &bank, b);
    let ol = d.alloc(Bank::B1, b);
    let or = d.alloc(Bank::B1, b);
    let mut r = bank.clone();
    let (mut gl, mut gr, mut wl, mut wr) = (vec![], vec![], vec![], vec![]);
    let mut cyc = 0;
    for i in 0..blocks {
        let k = d.call("_fm_bank", &[s, 0, ol, or, b as u32])?;
        if i > 0 {
            cyc = cyc.max(k);
        }
        gl.extend(d.read_f32(ol, b));
        gr.extend(d.read_f32(or, b));
        let (l, rr) = r.block(b);
        wl.extend(l);
        wr.extend(rr);
    }
    gl.extend(gr);
    wl.extend(wr);
    let (e, m) = max_err(&gl, &wl);
    Ok(Budget {
        name: format!("fm4-bank-{voices}"),
        block: b,
        cycles_per_block: cyc,
        words_internal: 8 + voices * sound_dsp::synth::fm::N + 4 * b,
        rel_err: (e / m.max(1e-9)) as f64,
        note: format!(
            "{} voices, 4 operators, 8 algorithms, stereo, SIMD voice pairs",
            voices
        ),
        ..Default::default()
    }
    .finish())
}

/// Wavetable bank (SISD per voice), against `sound_ref::synth::WtBank`.
// TRLC-LINKS: REQ-SND-020, REQ-SND-010
pub fn wt_bank(voices: usize, b: usize, blocks: usize) -> Result<Budget, String> {
    wt_bank_in(
        Voices {
            voices,
            block: b,
            blocks,
        },
        false,
        4,
    )
}

/// The demo wavetable bank, with a table of `frames` frames instead of the default 4.
// TRLC-LINKS: REQ-SND-020, REQ-SND-010
fn wt_demo(voices: usize, b: usize, frames: usize) -> sound_ref::synth::WtBank {
    let mut bank = sound_ref::synth::WtBank::demo(voices, FS as f32, b);
    if frames != 4 {
        bank.table = sound_ref::synth::wt_table(frames, 24);
        for (i, v) in bank.v.iter_mut().enumerate() {
            v.frame = (i * 7) % (frames - 1);
        }
    }
    bank
}

/// The wavetable bank with `frames` frames, internal or in DDR2.
// TRLC-LINKS: REQ-SND-020, REQ-SND-010
pub fn wt_bank_in(v: Voices, ext: bool, frames: usize) -> Result<Budget, String> {
    let (voices, b) = (v.voices, v.block);
    let bank = wt_demo(voices, b, frames);
    let p = build(&[Src::Asm("wt.s", &sound_dsp::synth::wt_bank_asm())])?;
    let mut d = Dsp::new(&p)?;
    let s = sound_dsp::synth::wt_state_in(
        &mut d,
        sound_dsp::synth::WtLayout { bank: &bank, n: b },
        ext,
    );
    let mut r = bank.clone();
    let k = Kernel {
        func: "_wt_bank",
        state: s,
    };
    let (cyc, e, m) = d.run_stereo(k, v, &mut |n| r.block(n))?;
    Ok(Budget {
        name: format!("wavetable-bank-{voices}{}", if ext { "-ddr2" } else { "" }),
        block: b,
        cycles_per_block: cyc,
        words_internal: 4
            + voices * sound_dsp::synth::wt::N
            + bank.table.len() * sound_ref::synth::WT_LEN,
        rel_err: (e / m.max(1e-9)) as f64,
        note: format!(
            "{} voices, {} frames of 2048 (internal memory)",
            voices,
            bank.table.len()
        ),
        ..Default::default()
    }
    .finish())
}

/// One segment of [`nupols_sim`]: a UPOLS of partition `p` at IR offset `off` (context `ctx`),
/// its input collector `inbuf`, output block `zbuf` and delay ring `ring` of `rlen` words
/// (segments after the first).
struct Seg {
    p: usize,
    off: usize,
    ctx: u32,
    inbuf: u32,
    zbuf: u32,
    ring: u32,
    rlen: usize,
}

/// The simulated non-uniform convolution: its segments and the block input/output buffers.
struct Nupols {
    segs: Vec<Seg>,
    xa: u32,
    ya: u32,
    b: usize,
}

impl Seg {
    /// Collects block `k` of the input; on the segment's last block of a partition runs its
    /// UPOLS and stores the output in the ring.
    // TRLC-LINKS: REQ-SND-020, REQ-SND-010, REQ-SND-003
    fn feed(&self, d: &mut Dsp, nu: &Nupols, k: usize) -> Result<u64, String> {
        let b = nu.b;
        let per = self.p / b;
        let pos = (k % per) * b;
        let mut cyc = d.call("_vec_copy", &[self.inbuf + pos as u32, nu.xa, b as u32])?;
        // per >= 1 here: `k % per` above
        if (k + 1).is_multiple_of(per) {
            cyc += self.run_partition(d, k, per)?;
        }
        Ok(cyc)
    }

    /// The segment's UPOLS on the collected input, its output copied into the ring.
    // TRLC-LINKS: REQ-SND-020, REQ-SND-010, REQ-SND-003
    fn run_partition(&self, d: &mut Dsp, k: usize, per: usize) -> Result<u64, String> {
        let mut cyc = d.call(
            &format!("_cv{}_run", self.p),
            &[self.ctx, self.inbuf, self.zbuf],
        )?;
        // the z block covers samples [m P, (m + 1) P), m = (k + 1) / per - 1
        let m = (k + 1) / per - 1;
        let start = (m * self.p) % self.rlen;
        let first = (self.rlen - start).min(self.p);
        cyc += d.call(
            "_vec_copy",
            &[self.ring + start as u32, self.zbuf, first as u32],
        )?;
        if first < self.p {
            cyc += d.call(
                "_vec_copy",
                &[self.ring, self.zbuf + first as u32, (self.p - first) as u32],
            )?;
        }
        Ok(cyc)
    }

    /// y(t) += z(t - off) for t in block `k`, once that z exists.
    // TRLC-LINKS: REQ-SND-020, REQ-SND-010, REQ-SND-003
    fn add_out(&self, d: &mut Dsp, nu: &Nupols, k: usize) -> Result<u64, String> {
        let b = nu.b;
        let t0 = k * b;
        if t0 < self.off {
            return Ok(0);
        }
        let r = (t0 - self.off) % self.rlen;
        let first = (self.rlen - r).min(b);
        let mut cyc = d.call("_vec_add", &[nu.ya, self.ring + r as u32, first as u32])?;
        if first < b {
            cyc += d.call(
                "_vec_add",
                &[nu.ya + first as u32, self.ring, (b - first) as u32],
            )?;
        }
        Ok(cyc)
    }
}

impl Nupols {
    /// One block (input in `xa`, output to `ya`); returns its cycles.
    // TRLC-LINKS: REQ-SND-020, REQ-SND-010, REQ-SND-003
    fn block(&self, d: &mut Dsp, k: usize) -> Result<u64, String> {
        // segment 0 writes the block output
        let s0 = &self.segs[0];
        let mut cyc = d.call(&format!("_cv{}_run", s0.p), &[s0.ctx, self.xa, self.ya])?;
        for s in self.segs.iter().skip(1) {
            cyc += s.feed(d, self, k)?;
            cyc += s.add_out(d, self, k)?;
        }
        Ok(cyc)
    }
}

/// The vector helpers and one UPOLS code copy per partition size of `scheme`.
// TRLC-LINKS: REQ-SND-020, REQ-SND-010, REQ-SND-003
fn nupols_image(scheme: &[(usize, usize)]) -> Result<Program, String> {
    let mut srcs: Vec<(String, String)> = vec![("vec.s".into(), sound_dsp::blocks::source("vec"))];
    for &(p, _) in scheme {
        let k = sound_dsp::conv::generate_shared(p)?;
        srcs.push((
            format!("cv{p}.s"),
            sound_dsp::asm::instance(&k.asm, "cv_", &format!("cv{p}")),
        ));
    }
    let src: Vec<Src> = srcs.iter().map(|(a, b)| Src::Asm(a, b)).collect();
    build(&src)
}

/// The segments of `scheme` for the IR `h`, with their contexts and buffers.
// TRLC-LINKS: REQ-SND-020, REQ-SND-010, REQ-SND-003
fn nupols_segs(d: &mut Dsp, h: &[f32], scheme: &[(usize, usize)]) -> Vec<Seg> {
    let n = h.len();
    let mut segs = Vec::new();
    let mut off = 0;
    for &(p, c) in scheme {
        let piece: Vec<f32> = h[off.min(n)..(off + c * p).min(n)].to_vec();
        let ctx = sound_dsp::conv::instance(d, &piece, p);
        let rlen = off + 3 * p;
        segs.push(Seg {
            p,
            off,
            ctx,
            inbuf: d.alloc(Bank::B1, p),
            zbuf: d.alloc(Bank::B1, p),
            ring: if off > 0 { d.alloc(Bank::B3, rlen) } else { 0 },
            rlen,
        });
        off += c * p;
    }
    segs
}

/// A real non-uniformly partitioned convolution in the simulator: segment 0 is a UPOLS of
/// partition `b`, every further segment (size P, offset off >= 2P) a UPOLS of partition P on
/// its own code copy, run once every P/B blocks on the collected input; its output goes to a
/// delay ring and is added `off` samples later. The firmware performs exactly this call
/// sequence. Returns the budget with the mean cycles per block and the peak in the note;
/// the output is checked against direct convolution.
// TRLC-LINKS: REQ-SND-020, REQ-SND-010, REQ-SND-003
pub fn nupols_sim(n: usize, b: usize, scheme: &[(usize, usize)]) -> Result<Budget, String> {
    let h = test_ir(n, 5);
    let prog = nupols_image(scheme)?;
    let mut d = Dsp::new(&prog)?;
    let used0 = free_words(&d);
    let segs = nupols_segs(&mut d, &h, scheme);
    let words = (used0 - free_words(&d)) as usize;
    let blocks = (n / b + 8).max(16);
    let x = bench_signal(b * blocks, 8, 0.8);
    let want = sound_ref::conv::fir_direct(&h, &x);
    let nu = Nupols {
        segs,
        xa: d.alloc(Bank::B1, b),
        ya: d.alloc(Bank::B1, b),
        b,
    };
    let mut got = Vec::new();
    let (mut total, mut peak) = (0u64, 0u64);
    for k in 0..blocks {
        d.write_f32(nu.xa, &x[k * b..(k + 1) * b]);
        let cyc = nu.block(&mut d, k)?;
        if k > 0 {
            total += cyc;
            peak = peak.max(cyc);
        }
        got.extend(d.read_f32(nu.ya, b));
    }
    let (e, m) = max_err(&got, &want);
    let mean = total / (blocks as u64 - 1);
    let mut bd = Budget {
        name: format!("conv-nupols-sim-{n}"),
        block: b,
        cycles_per_block: mean,
        words_internal: words,
        rel_err: (e / m.max(1e-9)) as f64,
        ..Default::default()
    }
    .finish();
    bd.note = format!(
        "simulated, scheme {:?}; mean shown, peak block {} cycles ({:.1}% if not spread)",
        scheme,
        peak,
        100.0 * peak as f64 / b as f64 * FS / CCLK_HZ as f64
    );
    Ok(bd)
}

/// Sample-player bank (data in internal memory), against `sound_ref::fx::Sampler`.
// TRLC-LINKS: REQ-SND-020, REQ-SND-010
pub fn sampler(voices: usize, b: usize, blocks: usize) -> Result<Budget, String> {
    sampler_in(
        Voices {
            voices,
            block: b,
            blocks,
        },
        false,
    )
}

/// The sampler bank with the sample data internal or in DDR2.
// TRLC-LINKS: REQ-SND-020, REQ-SND-010
pub fn sampler_in(v: Voices, ext: bool) -> Result<Budget, String> {
    let (voices, b) = (v.voices, v.block);
    let sm = sound_ref::fx::Sampler::demo(voices, FS as f32);
    let p = build(&[Src::Asm("sampler.s", &sound_dsp::blocks::source("sampler"))])?;
    let mut d = Dsp::new(&p)?;
    let s = sound_dsp::blocks::sampler_in(&mut d, &sm, ext);
    let mut r = sm.clone();
    let k = Kernel {
        func: "_sampler_bank",
        state: s,
    };
    let (cyc, e, m) = d.run_stereo(k, v, &mut |n| r.block(n))?;
    Ok(Budget {
        name: format!("sampler-bank-{voices}{}", if ext { "-ddr2" } else { "" }),
        block: b,
        cycles_per_block: cyc,
        words_internal: 4 + 8 * voices,
        rel_err: (e / m.max(1e-9)) as f64,
        note: if ext {
            "16-bit samples in DDR2 (one per word), core reads timed by the DDR2 model".into()
        } else {
            "16-bit data in internal memory".into()
        },
        ..Default::default()
    }
    .finish())
}

/// 6-operator FM bank against `sound_ref::synth::FmNBank`.
// TRLC-LINKS: REQ-SND-020, REQ-SND-010
pub fn fm6_bank(voices: usize, b: usize, blocks: usize) -> Result<Budget, String> {
    fm6_bank_alg(
        Voices {
            voices,
            block: b,
            blocks,
        },
        None,
    )
}

/// The 6-operator kernel, specialised for algorithm `alg` when given (all voices of `bank`
/// set to it).
// TRLC-LINKS: REQ-SND-020, REQ-SND-010
fn fm6_source(bank: &mut sound_ref::synth::FmNBank, alg: Option<usize>) -> String {
    match alg {
        Some(a) => {
            let mc = sound_ref::synth::fm6_algorithm(a);
            for v in bank.v.iter_mut() {
                v.m = mc.0.clone();
                v.c = mc.1.clone();
            }
            sound_dsp::synth::fmn_bank_asm_for(6, Some(&mc))
        }
        None => sound_dsp::synth::fmn_bank_asm(6),
    }
}

/// 6-operator FM bank, all voices on algorithm `alg` when given (a patch), with the kernel
/// specialised for it.
// TRLC-LINKS: REQ-SND-020, REQ-SND-010
pub fn fm6_bank_alg(v: Voices, alg: Option<usize>) -> Result<Budget, String> {
    let (voices, b) = (v.voices, v.block);
    let mut bank = sound_ref::synth::FmNBank::demo6(voices, FS as f32, b);
    let src = fm6_source(&mut bank, alg);
    let p = build(&[Src::Asm("fm6.s", &src)])?;
    let mut d = Dsp::new(&p)?;
    let s = sound_dsp::synth::fmn_state(&mut d, &bank, b);
    let mut r = bank.clone();
    let k = Kernel {
        func: "_fmn_bank",
        state: s,
    };
    let (cyc, e, m) = d.run_stereo(k, v, &mut |n| r.block(n))?;
    Ok(Budget {
        name: match alg {
            Some(a) => format!("fm6-patch-alg{a}-{voices}"),
            None => format!("fm6-bank-{voices}"),
        },
        block: b,
        cycles_per_block: cyc,
        words_internal: 8 + voices * sound_dsp::synth::FmN { k: 6 }.n() + 4 * b,
        rel_err: (e / m.max(1e-9)) as f64,
        note: format!(
            "{} voices, 6 operators, 8 algorithms, SIMD voice pairs",
            voices
        ),
        ..Default::default()
    }
    .finish())
}

/// Hall-size FDN: line lengths times `scale` (3: 64-200 ms), lines in DDR2 or internal.
// TRLC-LINKS: REQ-SND-020, REQ-SND-010
pub fn fdn_hall(b: usize, scale: usize, ext: bool) -> Result<Budget, String> {
    use sound_ref::fx::*;
    let fs = FS as f32;
    let mut f = Fdn::new(3.5, fs, 0.4);
    f.lines = FDN_LEN.iter().map(|&n| vec![0.0; n * scale]).collect();
    for (g, n) in f.g.iter_mut().zip(FDN_LEN) {
        *g = 10f32.powf(-3.0 * (n * scale) as f32 / (3.5 * fs));
    }
    let n = b * (16384 / b);
    let x = bench_signal(n, 11, 0.8);
    let mut r = f.clone();
    let words: usize = f.lines.iter().map(|l| l.len()).sum();
    let mut bd = fx_block(
        Fx {
            label: &format!("fdn-hall-x{scale}{}", if ext { "-ddr2" } else { "" }),
            name: "fdn",
            reference: &mut r,
            state: &|d| sound_dsp::blocks::fdn_in(d, &f, if ext { 4 } else { 3 }),
        },
        b,
        &x,
    )?;
    bd.note = format!(
        "{} words of delay lines {}",
        words,
        if ext { "in DDR2" } else { "internal" }
    );
    if ext {
        bd.words_ddr2 = words;
        bd.words_internal -= words.min(bd.words_internal);
    }
    Ok(bd)
}

/// One stage of the light-amp chain: (name, kernel, state).
type Stage = (&'static str, &'static str, u32);

/// The light-amp chain's kernels in one image (`cv`, `pl`: the cab and plate kernels).
// TRLC-LINKS: REQ-SND-020, REQ-SND-010
fn light_amp_image(cv: &str, pl: &str) -> Result<Program, String> {
    use sound_dsp::blocks as bl;
    let srcs = [
        ("gate", bl::source("gate")),
        ("tube", bl::source("tube")),
        ("iir3", bl::source("iir3")),
        ("biquad", bl::source("biquad")),
        ("moddelay", bl::source("moddelay")),
        ("plate", pl.to_string()),
        ("cv", cv.to_string()),
    ];
    let src: Vec<Src> = srcs.iter().map(|(n, t)| Src::Asm(n, t)).collect();
    build(&src)
}

/// The chain's stages in order, their states built from `amp`.
// TRLC-LINKS: REQ-SND-020, REQ-SND-010
fn light_amp_stages(d: &mut Dsp, amp: &sound_ref::patch::LightAmp) -> [Stage; 9] {
    use sound_dsp::blocks as bl;
    let sg = bl::gate(d, &amp.gate);
    let s1 = bl::tube(d, &amp.pre1);
    let s2 = bl::tube(d, &amp.pre2);
    let st = bl::tonestack(d, &amp.tone);
    let sp = bl::tube(d, &amp.power);
    let se = bl::biquad(d, &amp.eq);
    let sc = bl::moddelay(d, &amp.chorus);
    [
        ("gate", "_gate_process", sg),
        ("preamp 1 (12AX7)", "_tube_process", s1),
        ("preamp 2 (12AX7)", "_tube_process", s2),
        ("tone stack", "_iir3_process", st),
        ("power stage", "_tube_process", sp),
        ("cab 1024 (UPOLS)", "_cv_process", 0),
        ("EQ 3 bands", "_biquad_process", se),
        ("chorus", "_moddelay_process", sc),
        ("plate", "_plate_process", 0),
    ]
}

/// The light-amp chain on one buffer of `b` samples (`nb` as the call argument).
struct Chain {
    stages: [Stage; 9],
    buf: u32,
    nb: u32,
}

impl Chain {
    /// One block through every stage in place; the per-stage cycles.
    // TRLC-LINKS: REQ-SND-020, REQ-SND-010
    fn block(&self, d: &mut Dsp, c: &[f32]) -> Result<Vec<u64>, String> {
        d.write_f32(self.buf, c);
        let mut cyc = Vec::with_capacity(self.stages.len());
        for (_, f, s) in self.stages.iter() {
            cyc.push(if *f == "_cv_process" {
                d.call(f, &[self.buf, self.buf])?
            } else {
                d.call(f, &[*s, self.buf, self.buf, self.nb])?
            });
        }
        Ok(cyc)
    }
}

/// The worst block per stage and of the whole chain.
struct Peaks {
    per: Vec<u64>,
    total: u64,
}

impl Peaks {
    // TRLC-LINKS: REQ-SND-020, REQ-SND-401
    fn add(&mut self, cyc: &[u64]) {
        for (p, c) in self.per.iter_mut().zip(cyc) {
            *p = (*p).max(*c);
        }
        self.total = self.total.max(cyc.iter().sum());
    }
}

/// The light-amp reference patch (`sound_ref::patch::LightAmp`) end to end in one image:
/// every stage a kernel call on the same buffer, in chain order. Returns the total budget
/// and the per-stage cycles.
// TRLC-LINKS: REQ-SND-020, REQ-SND-010
pub fn light_amp(b: usize, blocks: usize) -> Result<(Budget, Vec<(String, f64)>), String> {
    let fs = FS as f32;
    let amp = sound_ref::patch::LightAmp::new(fs, b);
    let cv = sound_dsp::conv::generate(&amp.ir, b)?;
    let pl = sound_dsp::plate::generate(&amp.plate);
    let p = light_amp_image(&cv.asm, &pl.asm)?;
    let mut d = Dsp::new(&p)?;
    let used0 = free_words(&d);
    let stages = light_amp_stages(&mut d, &amp);
    let words = (used0 - free_words(&d)) as usize + cv.data_words + pl.data_words;
    let x = bench_signal(b * blocks, 21, 0.5);
    let mut r = sound_ref::patch::LightAmp::new(fs, b);
    let chain = Chain {
        stages,
        buf: d.alloc(Bank::B1, b),
        nb: b as u32,
    };
    let mut peaks = Peaks {
        per: vec![0u64; stages.len()],
        total: 0,
    };
    let mut got = Vec::new();
    let mut want = Vec::new();
    for (i, c) in x.chunks(b).enumerate() {
        let cyc = chain.block(&mut d, c)?;
        if i > 0 {
            peaks.add(&cyc);
        }
        got.extend(d.read_f32(chain.buf, b));
        want.extend(r.block(c));
    }
    let (e, m) = max_err(&got, &want);
    let bd = Budget {
        name: "light amp (patch)".into(),
        block: b,
        cycles_per_block: peaks.total,
        words_internal: words,
        rel_err: (e / m.max(1e-9)) as f64,
        note: "gate, 2 x 12AX7, tone stack, power stage, cab 1024, EQ, chorus, plate".into(),
        ..Default::default()
    }
    .finish();
    let stages = stages
        .iter()
        .zip(peaks.per)
        .map(|((n, _, _), c)| (n.to_string(), c as f64 / b as f64))
        .collect();
    Ok((bd, stages))
}

/// The hall FDN of the streamed variants: line lengths `scale` x the defaults rounded up to
/// multiples of `b` and at least `min`; returns it with the line lengths.
// TRLC-LINKS: REQ-SND-020, REQ-SND-010
fn streamed_hall(b: usize, scale: usize, min: usize) -> (sound_ref::fx::Fdn, Vec<usize>) {
    use sound_ref::fx::*;
    let fs = FS as f32;
    let mut f = Fdn::new(3.5, fs, 0.4);
    let lens: Vec<usize> = FDN_LEN
        .iter()
        .map(|&n| ((n * scale).div_ceil(b) * b).max(min))
        .collect();
    f.lines = lens.iter().map(|&n| vec![0.0; n]).collect();
    f.pos = vec![0; 8];
    for (g, &n) in f.g.iter_mut().zip(&lens) {
        *g = 10f32.powf(-3.0 * n as f32 / (3.5 * fs));
    }
    (f, lens)
}

/// The hall FDN (`scale` x the default lengths, rounded up to multiples of `b`) with its lines
/// in DDR2, streamed block by block through EP DMA into B-word internal buffers
/// (`blocks::fdn_streamed`, `epdma_lines`). The cycles include the whole chain (write back +
/// read ahead) waited for synchronously, so they are an upper bound for an overlapped
/// driver; EP DMA is modelled at one PCLK per word without DDR2 page effects.
// TRLC-LINKS: REQ-SND-020, REQ-SND-010
pub fn fdn_hall_streamed(b: usize, scale: usize) -> Result<Budget, String> {
    let (f, lens) = streamed_hall(b, scale, 0);
    let n = b * (16384 / b);
    let x = bench_signal(n, 11, 0.8);
    let mut r = f.clone();
    let want = sound_ref::fx::Block::process(&mut r, &x);
    let srcs = [
        sound_dsp::blocks::source("fdn"),
        sound_dsp::blocks::source("epdma"),
    ];
    let p = build(&[Src::Asm("fdn", &srcs[0]), Src::Asm("epdma", &srcs[1])])?;
    let mut d = Dsp::new(&p)?;
    let used0 = free_words(&d);
    let (s, ctx) = sound_dsp::blocks::fdn_streamed(&mut d, &f, b);
    let used = (used0 - free_words(&d)) as usize;
    let xa = d.alloc(Bank::B1, b);
    let ya = d.alloc(Bank::B1, b);
    let (mut got, mut cyc, mut dma) = (Vec::new(), 0, 0);
    for (i, c) in x.chunks(b).enumerate() {
        d.write_f32(xa, c);
        let k = d.call("_fdn_process", &[s, xa, ya, b as u32])?;
        let e = d.call("_epdma_lines", &[ctx])?;
        if i > 0 {
            cyc = cyc.max(k + e);
            dma = dma.max(e);
        }
        got.extend(d.read_f32(ya, b));
    }
    let (e, m) = max_err(&got, &want);
    let words: usize = lens.iter().sum();
    Ok(Budget {
        name: format!("fdn-hall-x{scale}-ddr2-epdma"),
        block: b,
        cycles_per_block: cyc,
        words_internal: used,
        words_ddr2: words,
        rel_err: (e / m.max(1e-9)) as f64,
        note: format!(
            "{words} words of lines in DDR2, EP DMA block streaming ({dma} cyc/blk of it DMA, waited for)"
        ),
        ..Default::default()
    }
    .finish())
}

/// [`fdn_hall_streamed`] with the overlapped driver (`epdma_lines2`): the transfer for block
/// k+1 runs while block k is processed; the driver only waits if it has not finished.
// TRLC-LINKS: REQ-SND-020, REQ-SND-010
pub fn fdn_hall_streamed2(b: usize, scale: usize) -> Result<Budget, String> {
    let (f, lens) = streamed_hall(b, scale, 3 * b);
    let n = b * (16384 / b);
    let x = bench_signal(n, 11, 0.8);
    let mut r = f.clone();
    let want = sound_ref::fx::Block::process(&mut r, &x);
    let srcs = [
        sound_dsp::blocks::source("fdn"),
        sound_dsp::blocks::source("epdma2"),
    ];
    let p = build(&[Src::Asm("fdn", &srcs[0]), Src::Asm("epdma2", &srcs[1])])?;
    let mut d = Dsp::new(&p)?;
    let used0 = free_words(&d);
    let (s, ctx) = sound_dsp::blocks::fdn_streamed2(&mut d, &f, b);
    let used = (used0 - free_words(&d)) as usize;
    let xa = d.alloc(Bank::B1, b);
    let ya = d.alloc(Bank::B1, b);
    let (mut got, mut cyc, mut dma) = (Vec::new(), 0, 0);
    for (i, c) in x.chunks(b).enumerate() {
        d.write_f32(xa, c);
        let e = d.call("_epdma_lines2", &[ctx])?;
        let k = d.call("_fdn_process", &[s, xa, ya, b as u32])?;
        if i > 0 {
            cyc = cyc.max(k + e);
            dma = dma.max(e);
        }
        got.extend(d.read_f32(ya, b));
    }
    let (e, m) = max_err(&got, &want);
    let words: usize = lens.iter().sum();
    Ok(Budget {
        name: format!("fdn-hall-x{scale}-ddr2-epdma-overlap"),
        block: b,
        cycles_per_block: cyc,
        words_internal: used,
        words_ddr2: words,
        rel_err: (e / m.max(1e-9)) as f64,
        note: format!(
            "{words} words of lines in DDR2, EP DMA overlapped with processing (driver incl. wait {dma} cyc/blk)"
        ),
        ..Default::default()
    }
    .finish())
}

/// Sampler bank with its data in DDR2, streamed per block through EP DMA into per-voice
/// windows (`blocks::sampler_streamed`). Cycles include the fetch chain waited for (an upper
/// bound for a driver that prefetches one block ahead); EP DMA is modelled at one PCLK per
/// word without DDR2 page effects.
// TRLC-LINKS: REQ-SND-020, REQ-SND-010
pub fn sampler_streamed(voices: usize, b: usize, blocks: usize) -> Result<Budget, String> {
    let sm = sound_ref::fx::Sampler::demo(voices, FS as f32);
    let k = sound_dsp::blocks::sampler_stream_source();
    let fsrc = sound_dsp::blocks::source("samplerfetch");
    let p = build(&[Src::Asm("sstream.s", &k), Src::Asm("sfetch.s", &fsrc)])?;
    let mut d = Dsp::new(&p)?;
    let used0 = d.free(Bank::B1) + d.free(Bank::B2) + d.free(Bank::B3);
    let (s, ctx) = sound_dsp::blocks::sampler_streamed(&mut d, &sm, b);
    let used = (used0 - (d.free(Bank::B1) + d.free(Bank::B2) + d.free(Bank::B3))) as usize;
    let ol = d.alloc(Bank::B1, b);
    let or = d.alloc(Bank::B1, b);
    let mut r = sm.clone();
    let (mut gl, mut gr, mut wl, mut wr) = (vec![], vec![], vec![], vec![]);
    let (mut cyc, mut dma) = (0, 0);
    for i in 0..blocks {
        let e = d.call("_sampler_fetch", &[ctx])?;
        let k = d.call("_sampler_stream", &[s, 0, ol, or, b as u32])?;
        if i > 0 {
            cyc = cyc.max(k + e);
            dma = dma.max(e);
        }
        gl.extend(d.read_f32(ol, b));
        gr.extend(d.read_f32(or, b));
        let (l, rr) = r.block(b);
        wl.extend(l);
        wr.extend(rr);
    }
    gl.extend(gr);
    wl.extend(wr);
    let (e, m) = max_err(&gl, &wl);
    Ok(Budget {
        name: format!("sampler-bank-{voices}-ddr2-epdma"),
        block: b,
        cycles_per_block: cyc,
        words_internal: used,
        words_ddr2: sm.data.len(),
        rel_err: (e / m.max(1e-9)) as f64,
        note: format!(
            "data in DDR2, per-voice windows by EP DMA ({dma} cyc/blk of it fetch, waited for)"
        ),
        ..Default::default()
    }
    .finish())
}

/// [`sampler_streamed`] with the overlapped driver (`sampler_fetch2`): windows prefetched one
/// block ahead during processing, checked against the actual positions.
// TRLC-LINKS: REQ-SND-020, REQ-SND-010
pub fn sampler_streamed2(voices: usize, b: usize, blocks: usize) -> Result<Budget, String> {
    let sm = sound_ref::fx::Sampler::demo(voices, FS as f32);
    let k = sound_dsp::blocks::sampler_stream_source();
    let fsrc = sound_dsp::blocks::source("samplerfetch2");
    let p = build(&[Src::Asm("sstream.s", &k), Src::Asm("sfetch.s", &fsrc)])?;
    let mut d = Dsp::new(&p)?;
    let used0 = d.free(Bank::B1) + d.free(Bank::B2) + d.free(Bank::B3);
    let (s, ctx) = sound_dsp::blocks::sampler_streamed2(&mut d, &sm, b);
    let used = (used0 - (d.free(Bank::B1) + d.free(Bank::B2) + d.free(Bank::B3))) as usize;
    let ol = d.alloc(Bank::B1, b);
    let or = d.alloc(Bank::B1, b);
    let mut r = sm.clone();
    let (mut gl, mut gr, mut wl, mut wr) = (vec![], vec![], vec![], vec![]);
    let (mut cyc, mut dma, mut dsum) = (0, 0, 0u64);
    for i in 0..blocks {
        let e = d.call("_sampler_fetch2", &[ctx])?;
        let k = d.call("_sampler_stream", &[s, 0, ol, or, b as u32])?;
        if i > 0 {
            cyc = cyc.max(k + e);
            dma = dma.max(e);
            dsum += e;
        }
        gl.extend(d.read_f32(ol, b));
        gr.extend(d.read_f32(or, b));
        let (l, rr) = r.block(b);
        wl.extend(l);
        wr.extend(rr);
    }
    gl.extend(gr);
    wl.extend(wr);
    let (e, m) = max_err(&gl, &wl);
    Ok(Budget {
        name: format!("sampler-bank-{voices}-ddr2-epdma-overlap"),
        block: b,
        cycles_per_block: cyc,
        words_internal: used,
        words_ddr2: sm.data.len(),
        rel_err: (e / m.max(1e-9)) as f64,
        note: format!(
            "data in DDR2, per-voice windows prefetched one block ahead by EP DMA (driver {} cyc/blk mean, {dma} worst incl. refetches)",
            dsum / (blocks as u64 - 1)
        ),
        ..Default::default()
    }
    .finish())
}

/// The frame cache of [`wt_bank_cached`]: `slots` internal frames; `spread`: voices on
/// different frames (the demo layout), otherwise a patch with all voices on one frame pair;
/// every `step` blocks every voice moves one frame.
#[derive(Clone, Copy, Debug)]
pub struct WtCache {
    pub slots: usize,
    pub spread: bool,
    pub step: usize,
}

/// Wavetable bank with frames in DDR2 behind the EP DMA frame cache (`synth::wt_cached`,
/// see [`WtCache`]; the frame steps are a table-position sweep). Returns the budget (worst
/// block, i.e. a block with fetches) and the mean cycles per block.
// TRLC-LINKS: REQ-SND-020, REQ-SND-010
pub fn wt_bank_cached(v: Voices, c: WtCache) -> Result<(Budget, f64), String> {
    wt_bank_cached_mode(v, c, false)
}

/// [`wt_bank_cached`] with the non-blocking cache (`wt_cache2`): a missing frame is read from
/// DDR2 for one block while EP DMA fills its slot during that block's processing.
// TRLC-LINKS: REQ-SND-020, REQ-SND-010
pub fn wt_bank_cached2(v: Voices, c: WtCache) -> Result<(Budget, f64), String> {
    wt_bank_cached_mode(v, c, true)
}

/// Frames of the cached wavetable's table (in DDR2).
const WT_CACHED_FRAMES: usize = 64;

/// The demo bank on a [`WT_CACHED_FRAMES`]-frame table, voices spread over the frames or all
/// on frame 5.
// TRLC-LINKS: REQ-SND-020, REQ-SND-010
fn wt_cached_bank(v: Voices, spread: bool) -> sound_ref::synth::WtBank {
    let frames = WT_CACHED_FRAMES;
    let mut bank = sound_ref::synth::WtBank::demo(v.voices, FS as f32, v.block);
    bank.table = sound_ref::synth::wt_table(frames, 24);
    for (i, vc) in bank.v.iter_mut().enumerate() {
        vc.frame = if spread { (i * 7) % (frames - 1) } else { 5 };
    }
    bank
}

/// The bank and frame-cache kernels (blocking or overlapped) and the cache's entry point.
// TRLC-LINKS: REQ-SND-020, REQ-SND-010
fn wt_cache_image(overlap: bool) -> Result<(Program, &'static str), String> {
    let src = [
        sound_dsp::synth::wt_bank_asm(),
        if overlap {
            sound_dsp::synth::wt_cache2_asm()
        } else {
            sound_dsp::synth::wt_cache_asm()
        },
    ];
    let cache_fn = if overlap { "_wt_cache2" } else { "_wt_cache" };
    let p = build(&[Src::Asm("wt.s", &src[0]), Src::Asm("wtc.s", &src[1])])?;
    Ok((p, cache_fn))
}

/// The cached wavetable bank in the simulator: bank state `s`, cache context `ctx`, the
/// voices' frame words at `fr`, stereo output `ol`/`or`.
struct WtCachedRun {
    cache_fn: &'static str,
    s: u32,
    ctx: u32,
    fr: u32,
    ol: u32,
    or: u32,
    b: usize,
    step: usize,
}

impl WtCachedRun {
    /// Every voice one frame on (reference and DSP).
    // TRLC-LINKS: REQ-SND-020, REQ-SND-010
    fn next_frames(&self, d: &mut Dsp, r: &mut sound_ref::synth::WtBank) {
        for (k, v) in r.v.iter_mut().enumerate() {
            v.frame = (v.frame + 1) % (WT_CACHED_FRAMES - 1);
            d.write_u32(self.fr + 2 * k as u32, &[v.frame as u32]);
        }
    }

    /// Whether the voices move one frame before block `i` (every `step` blocks after the
    /// first; a zero `step` panics there, as the remainder does).
    // TRLC-LINKS: REQ-SND-020, REQ-SND-010
    fn step_due(&self, i: usize) -> bool {
        if i == 0 {
            return false;
        }
        let phase = i % self.step;
        phase == 0
    }

    /// Block `i`: the frame step when due, the cache, the bank; returns the cycles.
    // TRLC-LINKS: REQ-SND-020, REQ-SND-010
    fn block(
        &self,
        d: &mut Dsp,
        r: &mut sound_ref::synth::WtBank,
        i: usize,
    ) -> Result<u64, String> {
        if self.step_due(i) {
            self.next_frames(d, r);
        }
        let e = d.call(self.cache_fn, &[self.ctx])?;
        let k = d.call("_wt_bank", &[self.s, 0, self.ol, self.or, self.b as u32])?;
        Ok(k + e)
    }

    /// Runs `blocks` blocks against `bank`; returns (worst and summed cycles after the first
    /// block, max error, max |reference|).
    // TRLC-LINKS: REQ-SND-020, REQ-SND-010
    fn measure(
        &self,
        d: &mut Dsp,
        bank: &sound_ref::synth::WtBank,
        blocks: usize,
    ) -> Result<(u64, u64, f32, f32), String> {
        let b = self.b;
        let mut r = bank.clone();
        let (mut gl, mut gr, mut wl, mut wr) = (vec![], vec![], vec![], vec![]);
        let (mut cyc, mut sum) = (0, 0u64);
        for i in 0..blocks {
            let ke = self.block(d, &mut r, i)?;
            if i > 0 {
                cyc = cyc.max(ke);
                sum += ke;
            }
            gl.extend(d.read_f32(self.ol, b));
            gr.extend(d.read_f32(self.or, b));
            let (l, rr) = r.block(b);
            wl.extend(l);
            wr.extend(rr);
        }
        gl.extend(gr);
        wl.extend(wr);
        let (e, m) = max_err(&gl, &wl);
        Ok((cyc, sum, e, m))
    }
}

/// The budget name of a cached wavetable bank.
// TRLC-LINKS: REQ-SND-020
fn wt_cached_name(voices: usize, c: WtCache, overlap: bool) -> String {
    format!(
        "wavetable-{voices}-ddr2-cache{}{}-{}",
        c.slots,
        if overlap { "-overlap" } else { "" },
        if c.spread { "spread" } else { "patch" }
    )
}

// TRLC-LINKS: REQ-SND-020, REQ-SND-010
fn wt_bank_cached_mode(v: Voices, c: WtCache, overlap: bool) -> Result<(Budget, f64), String> {
    let (frames, slots, step, b) = (WT_CACHED_FRAMES, c.slots, c.step, v.block);
    let bank = wt_cached_bank(v, c.spread);
    let (p, cache_fn) = wt_cache_image(overlap)?;
    let mut d = Dsp::new(&p)?;
    let used0 = free_words(&d);
    let (s, ctx, fr) = sound_dsp::synth::wt_cached(
        &mut d,
        sound_dsp::synth::WtLayout { bank: &bank, n: b },
        slots,
    );
    let used = (used0 - free_words(&d)) as usize;
    let run = WtCachedRun {
        cache_fn,
        s,
        ctx,
        fr,
        ol: d.alloc(Bank::B1, b),
        or: d.alloc(Bank::B1, b),
        b,
        step,
    };
    let (cyc, sum, e, m) = run.measure(&mut d, &bank, v.blocks)?;
    let bd = Budget {
        name: wt_cached_name(v.voices, c, overlap),
        block: b,
        cycles_per_block: cyc,
        words_internal: used,
        words_ddr2: frames * (sound_ref::synth::WT_LEN + 1),
        rel_err: (e / m.max(1e-9)) as f64,
        note: format!(
            "{frames} frames in DDR2, {slots} cached slots, frame step every {step} blocks; worst block (fetches waited for)"
        ),
        ..Default::default()
    }
    .finish();
    let _ = ctx;
    Ok((bd, sum as f64 / (v.blocks - 1) as f64))
}
