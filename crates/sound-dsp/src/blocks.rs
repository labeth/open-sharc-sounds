// ENGMODEL-OWNER-UNIT: FU-SND-DSP
//! Effect and instrument blocks for the SHARC (`asm/blocks/*.s`), all with the C-callable
//! interface `void <name>_process(state *s, const float *in, float *out, int n)` (sharc-cc
//! ABI, open-sharc-toolchain docs/abi.md: R4 = s, R8 = in, R12 = out, n on the stack), and
//! the builders that lay out their state from the `sound_ref::fx` models.
//!
//! The builders place words through [`Mem`], so the same code fills simulator memory (tests,
//! budgets) or a firmware image.

use crate::asm::ABI_INC;
use sound_ref::fx;

/// Memory to place state in: `bank` 1 (DM data), 2 (PM data, coefficients), 3 (DM data),
/// 4 (external DDR2).
pub trait Mem {
    fn alloc(&mut self, bank: u8, init: &[u32]) -> u32;
    /// Overwrite words already allocated.
    fn write(&mut self, addr: u32, w: &[u32]);
}

// TRLC-LINKS: REQ-SND-200, REQ-SND-201, REQ-SND-203
fn f(v: f32) -> u32 {
    v.to_bits()
}

/// The block kernels' assembly sources by name.
const SOURCES: &[(&str, &str)] = &[
    ("biquad", include_str!("../asm/blocks/biquad.s")),
    ("svf", include_str!("../asm/blocks/svf.s")),
    ("moddelay", include_str!("../asm/blocks/moddelay.s")),
    ("phaser", include_str!("../asm/blocks/phaser.s")),
    ("fdn", include_str!("../asm/blocks/fdn.s")),
    ("gate", include_str!("../asm/blocks/gate.s")),
    ("comp", include_str!("../asm/blocks/comp.s")),
    ("osc", include_str!("../asm/blocks/osc.s")),
    ("adsr", include_str!("../asm/blocks/adsr.s")),
    ("kick", include_str!("../asm/blocks/kick.s")),
    ("snare", include_str!("../asm/blocks/snare.s")),
    ("hat", include_str!("../asm/blocks/hat.s")),
    ("vec", include_str!("../asm/blocks/vec.s")),
    ("clap", include_str!("../asm/blocks/clap.s")),
    ("sampler", include_str!("../asm/blocks/sampler.s")),
    ("octaver", include_str!("../asm/blocks/octaver.s")),
    ("envfilter", include_str!("../asm/blocks/envfilter.s")),
    ("ladder", include_str!("../asm/blocks/ladder.s")),
    ("iir3", include_str!("../asm/blocks/iir3.s")),
    ("tube", include_str!("../asm/blocks/tube.s")),
    ("fwoct", include_str!("../asm/blocks/fwoct.s")),
    ("fwenv", include_str!("../asm/blocks/fwenv.s")),
    ("epdma", include_str!("../asm/blocks/epdma.s")),
    ("epdma2", include_str!("../asm/blocks/epdma2.s")),
    ("samplerfetch", include_str!("../asm/blocks/samplerfetch.s")),
    (
        "samplerfetch2",
        include_str!("../asm/blocks/samplerfetch2.s"),
    ),
];

/// Source text of a block kernel, with the ABI macros prepended.
// TRLC-LINKS: REQ-SND-200, REQ-SND-201, REQ-SND-203, REQ-SND-208, REQ-SND-209
// ENGMODEL-LINKS: IF-SND-DSP-PROCESS-CALL, FLOW-SND-DSP-BLOCK-PROCESS, DO-SND-BLOCK-IO, DO-SND-DSP-STATE, SM-SND-DSP-STREAM, TR-SND-DSP-STREAM-START, TR-SND-DSP-STREAM-WAIT-RESTART, TR-SND-DSP-STREAM-RESTART, TR-SND-DSP-STREAM-FINISH, EVT-SND-DSP-STREAM-CALL, EVT-SND-DSP-CHAIN-DONE
pub fn source(name: &str) -> String {
    let body = SOURCES
        .iter()
        .find(|(n, _)| *n == name)
        .map(|(_, body)| *body)
        .unwrap_or_else(|| panic!("no block {name}"));
    format!("{ABI_INC}\n{body}")
}

/// Names of all block kernels.
pub const NAMES: &[&str] = &[
    "biquad", "svf", "moddelay", "phaser", "fdn", "gate", "comp", "osc", "adsr", "kick", "snare",
    "hat",
];

// TRLC-LINKS: REQ-SND-200
// ENGMODEL-LINKS: DO-SND-DSP-STATE
pub fn biquad(m: &mut dyn Mem, b: &fx::BiquadCascade) -> u32 {
    let c: Vec<u32> = b.sec.iter().flat_map(|s| s.iter().map(|&v| f(v))).collect();
    let z: Vec<u32> = b.z.iter().flat_map(|s| s.iter().map(|&v| f(v))).collect();
    let ca = m.alloc(2, &c);
    let za = m.alloc(1, &z);
    m.alloc(1, &[b.sec.len() as u32, ca, za])
}

// TRLC-LINKS: REQ-SND-200
pub fn svf(m: &mut dyn Mem, s: &fx::Svf) -> u32 {
    m.alloc(
        1,
        &[s.a1, s.a2, s.a3, s.m[0], s.m[1], s.m[2], s.ic1, s.ic2].map(f),
    )
}

// TRLC-LINKS: REQ-SND-200
pub fn moddelay(m: &mut dyn Mem, d: &fx::ModDelay) -> u32 {
    let buf: Vec<u32> = d.buf.iter().map(|&v| f(v)).collect();
    let b = m.alloc(3, &buf);
    m.alloc(
        1,
        &[
            b,
            d.buf.len() as u32,
            b + d.w as u32,
            f(d.base),
            f(d.depth),
            f(d.lfo.c),
            f(d.lfo.s),
            f(d.lfo.cw),
            f(d.lfo.sw),
            f(d.fb),
            f(d.dry),
            f(d.wet),
        ],
    )
}

// TRLC-LINKS: REQ-SND-200
pub fn phaser(m: &mut dyn Mem, p: &fx::Phaser) -> u32 {
    let x1: Vec<u32> = p.x1.iter().map(|&v| f(v)).collect();
    let y1: Vec<u32> = p.y1.iter().map(|&v| f(v)).collect();
    let xa = m.alloc(2, &x1);
    let ya = m.alloc(1, &y1);
    m.alloc(
        1,
        &[
            p.x1.len() as u32,
            xa,
            ya,
            f(p.center),
            f(p.width),
            f(p.fb),
            f(p.last),
            f(p.lfo.c),
            f(p.lfo.s),
            f(p.lfo.cw),
            f(p.lfo.sw),
        ],
    )
}

// TRLC-LINKS: REQ-SND-200
pub fn fdn(m: &mut dyn Mem, r: &fx::Fdn) -> u32 {
    fdn_in(m, r, 3)
}

/// [`fdn`] with the delay lines in memory `bank` (4: DDR2).
// TRLC-LINKS: REQ-SND-200, REQ-SND-208
pub fn fdn_in(m: &mut dyn Mem, r: &fx::Fdn, bank: u8) -> u32 {
    let damp: Vec<u32> = r.damp.iter().map(|&v| f(v)).collect();
    let s = 1.0 / 8f32.sqrt();
    let g: Vec<u32> = r.g.iter().map(|&v| f(v * s)).collect();
    let da = m.alloc(1, &damp);
    let ga = m.alloc(1, &g);
    let mut st = vec![da, ga, f(r.c), f(r.dry), f(r.wet * 0.125)];
    for (i, l) in r.lines.iter().enumerate() {
        let w: Vec<u32> = l.iter().map(|&v| f(v)).collect();
        let a = m.alloc(bank, &w);
        st.extend([a, l.len() as u32, a + r.pos[i] as u32]);
    }
    m.alloc(1, &st)
}

// TRLC-LINKS: REQ-SND-200
pub fn gate(m: &mut dyn Mem, g: &fx::Gate) -> u32 {
    m.alloc(1, &gate_words(g))
}

/// The gate kernel's state words.
// TRLC-LINKS: REQ-SND-200
pub fn gate_words(g: &fx::Gate) -> [u32; 8] {
    [
        f(g.env.e),
        f(g.env.att),
        f(g.env.rel),
        f(g.open),
        f(g.close),
        f(g.k),
        f(g.g),
        f(if g.on { 1.0 } else { 0.0 }),
    ]
}

// TRLC-LINKS: REQ-SND-200
pub fn comp(m: &mut dyn Mem, c: &fx::Compressor) -> u32 {
    let p = fx::LOG2_P;
    let q = fx::EXP2_P;
    let t: Vec<u32> = [
        1e-6,
        1.0,
        p[4],
        p[3],
        p[2],
        p[1],
        p[0],
        6.0206,
        c.thresh_db,
        1.0 - 1.0 / c.ratio,
        c.makeup_db,
        0.166_096_4,
        126.0,
        128.0,
        q[4],
        q[3],
        q[2],
        q[1],
        q[0],
    ]
    .iter()
    .map(|&v| f(v))
    .collect();
    let ta = m.alloc(1, &t);
    m.alloc(1, &[f(c.env.e), f(c.env.att), f(c.env.rel), ta])
}

// TRLC-LINKS: REQ-SND-200
pub fn osc(m: &mut dyn Mem, o: &fx::Osc) -> u32 {
    m.alloc(1, &[f(o.phase), f(o.dt), f(o.idt), o.pulse as u32])
}

// TRLC-LINKS: REQ-SND-200
pub fn adsr(m: &mut dyn Mem, e: &fx::Adsr) -> u32 {
    m.alloc(
        1,
        &[
            f(e.ka),
            f(e.kd),
            f(e.kr),
            f(e.sustain),
            f(e.v),
            e.stage as u32,
            e.t as u32,
            e.gate_len as u32,
        ],
    )
}

// TRLC-LINKS: REQ-SND-200
pub fn kick(m: &mut dyn Mem, k: &fx::Kick) -> u32 {
    m.alloc(
        1,
        &[
            f(k.c),
            f(k.s),
            f(k.w),
            f(k.w_end),
            f(k.kw),
            f(k.amp),
            f(k.ka),
            f(k.click),
            f(k.kc),
            k.noise.0,
        ],
    )
}

// TRLC-LINKS: REQ-SND-200
pub fn snare(m: &mut dyn Mem, s: &fx::Snare) -> u32 {
    let mut v = Vec::new();
    for l in &s.m {
        v.extend([f(l.c), f(l.s), f(l.cw), f(l.sw)]);
    }
    v.extend([f(s.am), f(s.km), f(s.an), f(s.kn)]);
    v.extend([f(s.bp.a1), f(s.bp.a2), f(s.bp.a3), f(s.bp.ic1), f(s.bp.ic2)]);
    v.push(s.noise.0);
    m.alloc(1, &v)
}

// TRLC-LINKS: REQ-SND-200
pub fn hat(m: &mut dyn Mem, h: &fx::Hat) -> u32 {
    let s = &h.hp;
    m.alloc(
        1,
        &[
            f(s.a1),
            f(s.a2),
            f(s.a3),
            f(s.m[0]),
            f(s.m[1]),
            f(s.m[2]),
            f(s.ic1),
            f(s.ic2),
            f(h.amp),
            f(h.k),
            h.noise.0,
        ],
    )
}

// TRLC-LINKS: REQ-SND-200
pub fn clap(m: &mut dyn Mem, c: &fx::Clap) -> u32 {
    let s = &c.bp;
    m.alloc(
        1,
        &[
            f(s.a1),
            f(s.a2),
            f(s.a3),
            f(s.ic1),
            f(s.ic2),
            f(c.amp),
            f(c.kf),
            f(c.ks),
            c.cnt as u32,
            c.bursts as u32,
            c.period as u32,
            c.noise.0,
        ],
    )
}

/// Sampler bank state; the 16-bit data are packed two per word (sample 2k in the low half,
/// the short-word order of the 2146x memory, HWR ch. 3 "short word addressing").
// TRLC-LINKS: REQ-SND-201
pub fn sampler(m: &mut dyn Mem, s: &fx::Sampler) -> u32 {
    sampler_in(m, s, false)
}

/// The sample data one sign-extended sample per 32-bit word.
// TRLC-LINKS: REQ-SND-201, REQ-SND-208
fn sign_extended(data: &[i16]) -> Vec<u32> {
    data.iter().map(|v| *v as i32 as u32).collect()
}

/// The sample data packed two per word (sample 2k in the low half).
// TRLC-LINKS: REQ-SND-201
fn packed_shorts(data: &[i16]) -> Vec<u32> {
    data.chunks(2)
        .map(|c| {
            let lo = c[0] as u16 as u32;
            let hi = c.get(1).map_or(0, |v| *v as u16 as u32);
            lo | hi << 16
        })
        .collect()
}

/// The 8 state words of a sampler voice reading from `addr`.
// TRLC-LINKS: REQ-SND-201
fn voice_words(v: &fx::SampleVoice, addr: u32) -> [u32; 8] {
    [
        f(v.pos),
        f(v.rate),
        addr,
        f(v.end),
        f(v.loop_len),
        f(v.gl),
        f(v.gr),
        f(if v.active { 1.0 } else { 0.0 }),
    ]
}

/// Sampler kernel state with the sample data at `base` (word or short-word address).
// TRLC-LINKS: REQ-SND-201
fn sampler_state(m: &mut dyn Mem, s: &fx::Sampler, base: u32) -> u32 {
    let mut w = vec![s.v.len() as u32, 0, 0, 0];
    for v in &s.v {
        w.extend(voice_words(v, base + v.base as u32));
    }
    m.alloc(1, &w)
}

/// [`sampler`] with the data in DDR2 when `ext`: one sign-extended sample per 32-bit word
/// (external memory is word addressed; the kernel reads it like the short-word space).
// TRLC-LINKS: REQ-SND-201, REQ-SND-208
pub fn sampler_in(m: &mut dyn Mem, s: &fx::Sampler, ext: bool) -> u32 {
    if ext {
        let da = m.alloc(4, &sign_extended(&s.data));
        return sampler_state(m, s, da);
    }
    let da = m.alloc(2, &packed_shorts(&s.data));
    let sw = 0x10_0000 + 2 * (da - 0x8_0000);
    sampler_state(m, s, sw)
}

// TRLC-LINKS: REQ-SND-200
pub fn octaver(m: &mut dyn Mem, o: &fx::Octaver) -> u32 {
    m.alloc(
        1,
        &[o.det, o.k1, o.prev, o.ff, o.lp, o.k2, o.dry, o.sub].map(f),
    )
}

// TRLC-LINKS: REQ-SND-200
pub fn envfilter(m: &mut dyn Mem, e: &fx::EnvFilter) -> u32 {
    m.alloc(
        1,
        &[
            e.env.e, e.env.att, e.env.rel, e.g0, e.depth, e.gmax, e.k, e.gain, e.ic1, e.ic2,
        ]
        .map(f),
    )
}

// TRLC-LINKS: REQ-SND-200
pub fn ladder(m: &mut dyn Mem, l: &sound_ref::port::Ladder) -> u32 {
    let mut v = vec![f(l.tune), f(l.resquad), f(l.gcomp)];
    v.extend(l.delay.map(f));
    v.extend(l.stage_tanh.map(f));
    m.alloc(1, &v)
}

// TRLC-LINKS: REQ-SND-200
pub fn tonestack(m: &mut dyn Mem, t: &sound_ref::port::Tonestack) -> u32 {
    let mut v: Vec<u32> = t.b.map(f).to_vec();
    v.extend(t.a.map(f));
    v.extend(t.z.map(f));
    m.alloc(1, &v)
}

// TRLC-LINKS: REQ-SND-200
pub fn tube(m: &mut dyn Mem, t: &sound_ref::port::TubeStage) -> u32 {
    let (st, tab) = tube_words(t);
    let ta = m.alloc(2, &tab);
    let mut v = st;
    v.push(ta);
    m.alloc(1, &v)
}

/// The tube kernel's state words 0..19 (without the table address, word 20) and its table
/// (with the guard point).
// TRLC-LINKS: REQ-SND-200
pub fn tube_words(t: &sound_ref::port::TubeStage) -> (Vec<u32>, Vec<u32>) {
    let mut tab: Vec<u32> = t.table.iter().map(|&x| f(x)).collect();
    tab.push(f(*t.table.last().unwrap())); // guard for the interpolation at the top end
    let mut v: Vec<u32> = t.aa.map(f).to_vec();
    v.extend([
        f(t.aaz[0]),
        f(t.aaz[1]),
        f(t.aa1),
        f(t.aa1k),
        f(t.vk0),
        f(t.vkc_minus_vplus),
        f(t.fbk),
        f(t.fb_k),
        f(t.fb_state),
        f(t.s_prev),
        f(t.inv_div),
        f(t.hp_k),
        f(t.hp_x),
        f(t.hp_y),
        f(t.gain),
    ]);
    (v, tab)
}

/// The firmware engine's `oct_st` (open-helixlt-firmware dsp/blocks/octaver.c), word for word.
// TRLC-LINKS: REQ-SND-203
pub fn fw_octaver(m: &mut dyn Mem, o: &sound_ref::fw::Octaver) -> u32 {
    let bq = |b: &sound_ref::fw::Biquad| [b.b0, b.b1, b.b2, b.a1, b.a2, b.z1, b.z2].map(f);
    let mut v: Vec<u32> = bq(&o.track).to_vec();
    v.extend(bq(&o.tone));
    v.extend(
        [
            o.env.att, o.env.rel, o.env.y, o.tenv.att, o.tenv.rel, o.tenv.y,
        ]
        .map(f),
    );
    v.extend([o.dc_r, o.dc_x1, o.dc_y1].map(f));
    v.extend([o.hi, o.ff1, o.ff2]);
    v.extend([o.dry, o.sub1, o.sub2, o.up].map(f));
    m.alloc(1, &v)
}

/// The firmware engine's `ef_st` (dsp/blocks/envfilter.c), word for word.
// TRLC-LINKS: REQ-SND-203
pub fn fw_envfilter(m: &mut dyn Mem, e: &sound_ref::fw::EnvFilter) -> u32 {
    let mut v: Vec<u32> = [
        e.g, e.k, e.a1, e.a2, e.a3, e.ic1, e.ic2, e.env.att, e.env.rel, e.env.y,
    ]
    .map(f)
    .to_vec();
    v.extend([e.gain, e.base, e.range, e.q, e.mix, e.att, e.rel].map(f));
    v.extend([e.mode, e.down, f(e.last_hz)]);
    m.alloc(1, &v)
}

/// The FDN state words before the lines: damping and gain tables (allocated), c, dry, wet.
// TRLC-LINKS: REQ-SND-200
fn fdn_head(m: &mut dyn Mem, r: &fx::Fdn) -> Vec<u32> {
    let damp: Vec<u32> = r.damp.iter().map(|&v| f(v)).collect();
    let s = 1.0 / 8f32.sqrt();
    let g: Vec<u32> = r.g.iter().map(|&v| f(v * s)).collect();
    let da = m.alloc(1, &damp);
    let ga = m.alloc(1, &g);
    vec![da, ga, f(r.c), f(r.dry), f(r.wet * 0.125)]
}

/// `n` TCBs (6 words each), allocated.
// TRLC-LINKS: REQ-SND-208
fn alloc_tcbs(m: &mut dyn Mem, n: usize) -> Vec<u32> {
    (0..n).map(|_| m.alloc(1, &[0; 6])).collect()
}

/// Chain pointer of TCB `t` to the next one (0 after the last); the line drivers alternate
/// write and read TCBs, the reads (even) with the direction bit.
// TRLC-LINKS: REQ-SND-208
fn line_chain_next(tcbs: &[u32], t: usize) -> u32 {
    if t + 1 >= tcbs.len() {
        return 0;
    }
    let dir_next = if (t + 1).is_multiple_of(2) {
        1u32 << 20
    } else {
        0
    };
    ((tcbs[t + 1] + 5) & 0x7FFFF) | dir_next
}

/// A hall FDN whose lines live in DDR2 and are streamed block by block through EP DMA:
/// returns (FDN state for the unchanged `fdn` kernel, with B-word internal line buffers;
/// `epdma_lines` context). Line lengths must be multiples of `b` and at least `2 b`.
// TRLC-LINKS: REQ-SND-200, REQ-SND-208
// ENGMODEL-LINKS: IF-SND-DSP-STREAM-DRIVER, FLOW-SND-DSP-BLOCK-PROCESS, DO-SND-DSP-DDR2-BLOCK
pub fn fdn_streamed(m: &mut dyn Mem, r: &fx::Fdn, b: usize) -> (u32, u32) {
    let mut st = fdn_head(m, r);
    let mut lines = Vec::new();
    for l in &r.lines {
        assert!(l.len() % b == 0 && l.len() >= 2 * b);
        let ext = m.alloc(4, &vec![0; l.len()]);
        let buf = m.alloc(3, &vec![0; b]);
        st.extend([buf, b as u32, buf]);
        lines.push((ext, buf, l.len()));
    }
    let fdn = m.alloc(1, &st);
    // 16 TCBs: per line a write (internal -> DDR2) then a read (DDR2 -> internal)
    let tcbs = alloc_tcbs(m, 2 * lines.len());
    for t in 0..tcbs.len() {
        let (ext, buf, _) = lines[t / 2];
        // ext address placeholder: the driver writes EI every block
        m.write(
            tcbs[t],
            &[line_chain_next(&tcbs, t), 1, ext, b as u32, 1, buf],
        );
    }
    let mut ctx = vec![
        lines.len() as u32,
        ((tcbs[0] + 5) & 0x7FFFF) | (1 << 20),
        b as u32,
    ];
    for (k, &(ext, _, len)) in lines.iter().enumerate() {
        // the first block reads at position B (the oldest of block 2); position 0 is written
        ctx.extend([tcbs[2 * k] + 2, tcbs[2 * k + 1] + 2, ext, len as u32, 0]);
    }
    (fdn, m.alloc(1, &ctx))
}

/// Streamed sampler state: 9-word voices (data address and loop step set by the fetch
/// driver), the sample data in DDR2; returns (data address, state).
// TRLC-LINKS: REQ-SND-201, REQ-SND-208
fn streamed_state(m: &mut dyn Mem, s: &fx::Sampler) -> (u32, u32) {
    let da = m.alloc(4, &sign_extended(&s.data));
    let mut w = vec![s.v.len() as u32, 0, 0, 0];
    for v in &s.v {
        w.extend(voice_words(v, 0));
        w.push(0);
    }
    (da, m.alloc(1, &w))
}

/// A chain of `n` TCBs for the sampler fetch drivers (written by them every block).
// TRLC-LINKS: REQ-SND-208
fn fetch_chain(m: &mut dyn Mem, n: usize) -> Vec<u32> {
    let tcbs = alloc_tcbs(m, n);
    for t in 0..n {
        let next = if t + 1 < n {
            (tcbs[t + 1] + 5) & 0x7FFFF
        } else {
            0
        };
        m.write(tcbs[t], &[next, 1, 0, 0, 1, 0]);
    }
    tcbs
}

/// The sampler kernel for streamed voices: `sampler_bank` with 9-word voices, where word 8 is
/// the sample-address step applied on a loop (set by `sampler_fetch` every block). Entry
/// `_sampler_stream`, same arguments.
// TRLC-LINKS: REQ-SND-201, REQ-SND-208
pub fn sampler_stream_source() -> String {
    let s = source("sampler")
        .replace("_sampler_bank", "_sampler_stream")
        .replace(".Lsp", ".Lss")
        .replace("MODIFY(I3, 8);", "MODIFY(I3, 9);")
        .replace(
            ".Lss_loop:\n    RTS (DB);",
            ".Lss_loop:\n    R4 = DM(8, I3);\n    R10 = R10 + R4;\n    RTS (DB);",
        );
    assert!(s.contains("R10 = R10 + R4"));
    s
}

/// Streamed sampler: sample data in DDR2 (one sign-extended sample per word), windows of
/// `ceil(max rate * b) + 4` words per voice fetched by EP DMA every block (`sampler_fetch`),
/// processed by `sampler_stream`. Returns (kernel state, fetch context). Loops must be longer
/// than a window.
// TRLC-LINKS: REQ-SND-201, REQ-SND-208
// ENGMODEL-LINKS: IF-SND-DSP-STREAM-DRIVER, FLOW-SND-DSP-BLOCK-PROCESS, DO-SND-DSP-DDR2-BLOCK
pub fn sampler_streamed(m: &mut dyn Mem, s: &fx::Sampler, b: usize) -> (u32, u32) {
    let (da, st) = streamed_state(m, s);
    let n = s.v.len();
    let tcbs = fetch_chain(m, 2 * n);
    let mut ctx = vec![n as u32, (tcbs[0] + 5) & 0x7FFFF];
    for (k, v) in s.v.iter().enumerate() {
        let wn = (v.rate * b as f32).ceil() as usize + 4;
        assert!(v.loop_len == 0.0 || v.loop_len as usize > wn + 3);
        let win = m.alloc(3, &vec![0; wn + 3]);
        let vs = st + 4 + 9 * k as u32;
        ctx.extend([
            vs,
            win,
            wn as u32,
            da + v.base as u32,
            tcbs[2 * k],
            tcbs[2 * k + 1],
            (wn + 3) as u32,
        ]);
    }
    (st, m.alloc(1, &ctx))
}

/// [`fdn_streamed`] for the overlapped driver `epdma_lines2` (two buffers per line, the
/// transfer of block k+1 runs during block k). Line lengths: multiples of `b`, at least 3 b.
// TRLC-LINKS: REQ-SND-200, REQ-SND-208, REQ-SND-209
// ENGMODEL-LINKS: IF-SND-DSP-STREAM-DRIVER, FLOW-SND-DSP-BLOCK-PROCESS, DO-SND-DSP-DDR2-BLOCK, SM-SND-DSP-STREAM, STATE-SND-DSP-STREAM-IDLE
pub fn fdn_streamed2(m: &mut dyn Mem, r: &fx::Fdn, b: usize) -> (u32, u32) {
    let mut st = fdn_head(m, r);
    let mut lines = Vec::new();
    for l in &r.lines {
        assert!(l.len() % b == 0 && l.len() >= 3 * b);
        let ext = m.alloc(4, &vec![0; l.len()]);
        let ba = m.alloc(3, &vec![0; b]);
        let bb = m.alloc(3, &vec![0; b]);
        st.extend([ba, b as u32, ba]);
        lines.push((ext, ba, bb, l.len()));
    }
    let fdn = m.alloc(1, &st);
    let tcbs = alloc_tcbs(m, 2 * lines.len());
    for t in 0..tcbs.len() {
        m.write(tcbs[t], &[line_chain_next(&tcbs, t), 1, 0, b as u32, 1, 0]);
    }
    let mut ctx = vec![
        lines.len() as u32,
        ((tcbs[0] + 5) & 0x7FFFF) | (1 << 20),
        b as u32,
        0,
        fdn + 5,
    ];
    for (k, &(ext, ba, bb, len)) in lines.iter().enumerate() {
        ctx.extend([tcbs[2 * k], tcbs[2 * k + 1], ext, len as u32, 0, ba, bb, 0]);
    }
    (fdn, m.alloc(1, &ctx))
}

/// The region words of a streamed voice for `sampler_fetch2` (context words 14 and 15, to be
/// rewritten when the voice's sample region changes): `ceil(end) + 1` and the first index
/// after a loop wrap, `trunc(end - loop_len)` in binary32 (0 for one-shot), as the DSP
/// evaluates them.
// TRLC-LINKS: REQ-SND-201, REQ-SND-208
pub fn sampler_region(end: f32, loop_len: f32) -> (u32, u32) {
    let t = end as i32;
    let ce = if (t as f32) < end { t + 1 } else { t } + 1;
    let ls = if loop_len == 0.0 {
        0
    } else {
        (end - loop_len) as i32
    };
    (ce as u32, ls as u32)
}

/// [`sampler_streamed`] for the overlapped driver `sampler_fetch2`: two windows per voice of
/// `ceil(max rate * b) + 7` words plus 3 (the prediction slack), the prefetch chain over all
/// voices. Returns (kernel state for `sampler_stream`, fetch context).
// TRLC-LINKS: REQ-SND-201, REQ-SND-208, REQ-SND-209
// ENGMODEL-LINKS: IF-SND-DSP-STREAM-DRIVER, FLOW-SND-DSP-BLOCK-PROCESS, DO-SND-DSP-DDR2-BLOCK, SM-SND-DSP-STREAM, STATE-SND-DSP-STREAM-IDLE
pub fn sampler_streamed2(m: &mut dyn Mem, s: &fx::Sampler, b: usize) -> (u32, u32) {
    let (da, st) = streamed_state(m, s);
    let n = s.v.len();
    let tcbs = fetch_chain(m, 2 * n);
    let mut ctx = vec![n as u32, (tcbs[0] + 5) & 0x7FFFF, f(b as f32), 0];
    for (k, v) in s.v.iter().enumerate() {
        let wn = (v.rate * b as f32).ceil() as usize + 7;
        assert!(v.loop_len == 0.0 || v.loop_len as usize > wn + 3);
        let w0 = m.alloc(3, &vec![0; wn + 3]);
        let w1 = m.alloc(3, &vec![0; wn + 3]);
        let vs = st + 4 + 9 * k as u32;
        let (ce, ls) = sampler_region(v.end, v.loop_len);
        ctx.extend([
            vs,
            w0,
            w1,
            wn as u32,
            da + v.base as u32,
            tcbs[2 * k],
            tcbs[2 * k + 1],
            (wn + 3) as u32,
            0,
            0,
            0,
            0,
            0,
            0,
            ce,
            ls,
            0,
            0,
        ]);
    }
    (st, m.alloc(1, &ctx))
}

/// `const <decl>[n] = { items };`, 6 items per line.
// TRLC-LINKS: REQ-SND-200
fn c_table(s: &mut String, decl: &str, items: &[String]) {
    use std::fmt::Write;
    let _ = write!(s, "const {decl}[{}] = {{", items.len());
    for (i, it) in items.iter().enumerate() {
        if i % 6 == 0 {
            let _ = write!(s, "\n   ");
        }
        let _ = write!(s, " {it},");
    }
    let _ = writeln!(s, "\n}};");
}

/// Words as C `uint32_t` literals.
// TRLC-LINKS: REQ-SND-200
fn c_hex(v: &[u32]) -> Vec<String> {
    v.iter().map(|w| format!("0x{w:08x}u")).collect()
}

/// `la_data.c` for the light amp block (c/lightamp.c): the 12AX7 table, the gate and tube
/// kernel state images at `fs`, and the presets of `sound_ref::patch::presets`.
// TRLC-LINKS: REQ-SND-200
pub fn lightamp_data_c(fs: f32) -> String {
    use std::fmt::Write;
    let g = gate_words(&fx::Gate::new(fs));
    let (tw, tab) = tube_words(&sound_ref::port::TubeStage::new_12ax7(1.0, fs));
    let mut s = String::new();
    let _ = writeln!(s, "/* SPDX-License-Identifier: GPL-3.0-or-later */");
    let _ = writeln!(s, "/* Generated by open-helixlt-sounds (`sound-bench lightamp c`, sound_dsp::blocks::lightamp_data_c) at {fs} Hz; do not edit.");
    let _ = writeln!(s, " * The 12AX7 table is Guitarix's tube_transfer.py Koren model (GPL-2.0-or-later, docs/third-party.md). */");
    let _ = writeln!(s, "#include \"lightamp.h\"");
    assert_eq!(tab.len(), 2002);
    let tab: Vec<String> = tab
        .iter()
        .map(|w| format!("{:e}f", f32::from_bits(*w)))
        .collect();
    c_table(&mut s, "float la_12ax7", &tab);
    c_table(&mut s, "uint32_t la_gate_init", &c_hex(&g));
    c_table(&mut s, "uint32_t la_tube_init", &c_hex(&tw[..19]));
    let p = sound_ref::patch::presets();
    let _ = writeln!(s, "const float la_presets[][LA_NPARAMS] = {{");
    for (name, v, note) in &p {
        let vals: Vec<String> = v.to_vec().iter().map(|x| format!("{x:?}f")).collect();
        let _ = writeln!(s, "    {{{}}}, /* {name}: {note} */", vals.join(", "));
    }
    let _ = writeln!(s, "}};");
    let names: Vec<String> = p.iter().map(|(n, _, _)| format!("\"{n}\"")).collect();
    let _ = writeln!(
        s,
        "const char *const la_preset_names[] = {{{}}};",
        names.join(", ")
    );
    let _ = writeln!(s, "const int la_npresets = {};", p.len());
    s
}
