// ENGMODEL-OWNER-UNIT: FU-SND-DSP
//! Run-time weight loading for the neural amp kernels (WaveNet, LSTM, GRU): the firmware
//! receives a model's weights as a resource in the trainer's flat order (the .nam
//! "weights" list, docs/architecture.md "Amp models"; for GRU the Keras/AIDA-X tensors
//! flattened, `sound_ref::nam::Gru::from_weights`) and the DSP lays them out itself.
//!
//! Per architecture (not per model) a **load map** is derived from the instance builders of
//! this crate: every word of the weight streams they write is `c * (w[a] [+ w[b]])
//! [* w[hs]]` (a gather with constant scales 1 or 1/2, the GRU bias sum, the WaveNet head
//! scale folded into the head). The map is found by running the builder on probe weight
//! vectors (zeros, ones, head scale 2, index-valued residue classes) and decoding the words,
//! then checked against the builder on random weights, so it cannot drift from the layout
//! the kernels read. [`instance_runtime`] builds a context whose weight allocations sit in
//! one region per memory bank (the same banks as the host-built instance), and
//! `_wl_load(map, regions, w)` ([`load_asm`]) fills them on the DSP: zero the regions, then
//! one hardware loop per run of the map. The result is bit for bit the host-built instance.

use crate::asm::Asm;
use crate::blocks::Mem;
use std::fmt::Write;

/// A builder: makes the model from flat weights and allocates its instance in `m`,
/// returning the context address.
pub type Build<'a> = dyn Fn(&[f32], &mut dyn Mem) -> u32 + 'a;

/// Memory that only records allocations (addresses are deterministic per bank).
#[derive(Default)]
struct Rec {
    allocs: Vec<(u8, u32, Vec<u32>)>,
    next: [u32; 5],
}

impl Mem for Rec {
    // TRLC-LINKS: REQ-SND-205
    fn alloc(&mut self, bank: u8, init: &[u32]) -> u32 {
        let b = bank as usize;
        let a = ((b as u32) << 24) + self.next[b];
        self.next[b] += (init.len() as u32 + 1) & !1;
        self.allocs.push((bank, a, init.to_vec()));
        a
    }
    // TRLC-LINKS: REQ-SND-205
    fn write(&mut self, addr: u32, w: &[u32]) {
        for (_, a, v) in self.allocs.iter_mut() {
            if addr >= *a && addr < *a + v.len() as u32 {
                let o = (addr - *a) as usize;
                v[o..o + w.len()].copy_from_slice(w);
                return;
            }
        }
        panic!("write outside the recorded allocations");
    }
}

/// The allocations of one builder run: (bank, address, initial words).
type Allocs = Vec<(u8, u32, Vec<u32>)>;

// TRLC-LINKS: REQ-SND-205
fn probe(build: &Build, w: &[f32]) -> Allocs {
    let mut r = Rec::default();
    build(w, &mut r);
    r.allocs
}

/// One word of a weight region.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Word {
    /// A constant (zero padding, or a value that does not depend on the weights).
    Const(u32),
    /// `c * (w[a] [+ w[b]]) [* w[hs]]`.
    Gather {
        a: usize,
        b: Option<usize>,
        c: f32,
        mul: bool,
    },
}

/// The load map of one architecture.
#[derive(Clone, Debug)]
pub struct WeightMap {
    /// Number of flat weights.
    pub n: usize,
    /// Index of the head scale (WaveNet), multiplied into some words.
    pub hs: Option<usize>,
    /// Ordinals (in the builder's allocation sequence) of the weight allocations, with
    /// their region (bank) and offset.
    allocs: Vec<(usize, u8, usize)>,
    /// Region sizes per bank (index = bank).
    pub region_words: [usize; 5],
    /// Map words for `_wl_load`: `[runs, then per run 10 words]`.
    pub words: Vec<u32>,
}

/// One run of the map words (see [`compress`]).
struct MapRun {
    bank: usize,
    d0: usize,
    cnt: usize,
    ds: usize,
    kind: u32,
    a0: usize,
    as_: usize,
    b0: usize,
    bs: usize,
    c: f32,
}

impl MapRun {
    // TRLC-LINKS: REQ-SND-205
    fn decode(x: &[u32]) -> MapRun {
        MapRun {
            bank: x[0] as usize,
            d0: x[1] as usize,
            cnt: x[2] as usize,
            ds: x[3] as usize,
            kind: x[4],
            a0: x[5] as usize,
            as_: x[6] as usize,
            b0: x[7] as usize,
            bs: x[8] as usize,
            c: f32::from_bits(x[9]),
        }
    }

    /// Word `k` of the run from the flat weights `w` (head scale at `hs`).
    // TRLC-LINKS: REQ-SND-205
    #[inline]
    fn value(&self, w: &[f32], hs: Option<usize>, k: usize) -> f32 {
        let c = self.c;
        match self.kind {
            0 => w[self.a0 + k * self.as_] * c,
            1 => w[self.a0 + k * self.as_] * c * w[hs.unwrap()],
            2 => (w[self.a0 + k * self.as_] + w[self.b0 + k * self.bs]) * c,
            _ => c,
        }
    }
}

impl WeightMap {
    /// Applies the map on the host (the same arithmetic as `_wl_load`), returning the
    /// region contents per bank.
    // TRLC-LINKS: REQ-SND-205
    pub fn apply(&self, w: &[f32]) -> [Vec<u32>; 5] {
        let mut out: [Vec<u32>; 5] = Default::default();
        for (b, n) in self.region_words.iter().enumerate() {
            out[b] = vec![0; *n];
        }
        let runs = self.words[0] as usize;
        for r in 0..runs {
            let run = MapRun::decode(&self.words[1 + 10 * r..11 + 10 * r]);
            for k in 0..run.cnt {
                out[run.bank][run.d0 + k * run.ds] = run.value(w, self.hs, k).to_bits();
            }
        }
        out
    }

    /// True when the map gives the builder's weight allocations `pr` (made from `wr`) bit
    /// for bit.
    // TRLC-LINKS: REQ-SND-205
    fn reproduces(&self, wr: &[f32], pr: &Allocs) -> bool {
        let got = self.apply(wr);
        self.allocs.iter().all(|&(ai, bank, off)| {
            let want = &pr[ai].2;
            got[bank as usize][off..off + want.len()] == want[..]
        })
    }
}

/// True when two probes made the same allocation sequence (banks and sizes).
// TRLC-LINKS: REQ-SND-205
fn same_sequence(p0: &Allocs, p1: &Allocs) -> bool {
    let same =
        |a: &(u8, u32, Vec<u32>), b: &(u8, u32, Vec<u32>)| a.0 == b.0 && a.2.len() == b.2.len();
    p0.len() == p1.len() && p0.iter().zip(p1).all(|(a, b)| same(a, b))
}

/// `n` pseudo-random weights in [-1, 1) (a fixed LCG sequence).
// TRLC-LINKS: REQ-SND-205
fn random_weights(n: usize) -> Vec<f32> {
    let mut seed = 0x9E37_79B9_7F4A_7C15u64;
    (0..n)
        .map(|_| {
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            ((seed >> 40) as f32 / (1u64 << 24) as f32) * 2.0 - 1.0
        })
        .collect()
}

/// An architecture to map: `n` flat weights, head scale at `hs`, made by `build`.
struct Arch<'b> {
    n: usize,
    hs: Option<usize>,
    build: &'b Build<'b>,
}

impl Arch<'_> {
    /// Weight `i` of the residue-class probe `cl` modulo `k`: its index + 1 in the class, the
    /// head scale 1, else 0.
    // TRLC-LINKS: REQ-SND-205
    fn class_weight(&self, i: usize, k: usize, cl: usize) -> f32 {
        if Some(i) == self.hs {
            1.0
        } else if i % k == cl {
            (i + 1) as f32
        } else {
            0.0
        }
    }

    /// The probes of all `k` residue classes.
    // TRLC-LINKS: REQ-SND-205
    fn class_probes(&self, k: usize) -> Vec<Allocs> {
        (0..k)
            .map(|cl| {
                let v: Vec<f32> = (0..self.n).map(|i| self.class_weight(i, k, cl)).collect();
                probe(self.build, &v)
            })
            .collect()
    }
}

/// Probe results: zero weights, ones, ones with head scale 2, and the residue classes.
struct Probes<'p> {
    arch: &'p Arch<'p>,
    p0: &'p Allocs,
    p1: &'p Allocs,
    pc: Option<&'p Allocs>,
    classes: Vec<Allocs>,
}

impl Probes<'_> {
    /// Word `j` of allocation `ai`, or None when it is not of a supported form.
    // TRLC-LINKS: REQ-SND-205
    fn word(&self, ai: usize, j: usize) -> Option<Word> {
        let c0 = self.p0[ai].2[j];
        let v1 = f32::from_bits(self.p1[ai].2[j]);
        let is_const = self.p1[ai].2[j] == c0 && self.classes.iter().all(|p| p[ai].2[j] == c0);
        if is_const {
            return Some(Word::Const(c0));
        }
        let mul = self
            .pc
            .is_some_and(|p| f32::from_bits(p[ai].2[j]) == 2.0 * v1);
        let vals: Vec<f32> = self
            .classes
            .iter()
            .map(|p| f32::from_bits(p[ai].2[j]))
            .filter(|v| *v != 0.0)
            .collect();
        if vals.is_empty() || vals.len() > 2 {
            return None;
        }
        let c = v1 / vals.len() as f32;
        let idx: Vec<usize> = vals.iter().map(|v| (v / c).round() as usize - 1).collect();
        Some(Word::Gather {
            a: idx[0],
            b: idx.get(1).copied(),
            c,
            mul,
        })
    }

    /// The map of the weight allocations `wa`, or None when a word is not supported.
    // TRLC-LINKS: REQ-SND-205
    fn map(&self, wa: &[usize]) -> Option<WeightMap> {
        let mut map_allocs = Vec::new();
        let mut regions = [0usize; 5];
        let mut words: Vec<(u8, usize, Word)> = Vec::new();
        for &ai in wa {
            let (bank, _, ref init0) = self.p0[ai];
            let off = regions[bank as usize];
            regions[bank as usize] += (init0.len() + 1) & !1;
            map_allocs.push((ai, bank, off));
            for j in 0..init0.len() {
                words.push((bank, off + j, self.word(ai, j)?));
            }
        }
        Some(WeightMap {
            n: self.arch.n,
            hs: self.arch.hs,
            allocs: map_allocs,
            region_words: regions,
            words: compress(&words),
        })
    }
}

/// Derives the load map of the architecture `build` makes from `n` flat weights (head
/// scale at `hs`). Fails when a word is not of the supported form.
// TRLC-LINKS: REQ-SND-205
// ENGMODEL-LINKS: IF-SND-DSP-RUNTIME-LOAD, DO-SND-DSP-LOAD-MAP, DO-SND-DSP-WEIGHTS
pub fn weight_map(n: usize, hs: Option<usize>, build: &Build) -> Result<WeightMap, String> {
    let arch = Arch { n, hs, build };
    let zeros = vec![0f32; n];
    let ones = vec![1f32; n];
    let p0 = probe(build, &zeros);
    let p1 = probe(build, &ones);
    let pc = hs.map(|h| {
        let mut v = ones.clone();
        v[h] = 2.0;
        probe(build, &v)
    });
    if !same_sequence(&p0, &p1) {
        return Err("the allocation sequence depends on the weights".into());
    }
    // weight allocations: some word differs between the zero and the ones probe
    let wa: Vec<usize> = (0..p0.len()).filter(|&i| p0[i].2 != p1[i].2).collect();
    let wr = random_weights(n);
    let pr = probe(build, &wr);
    for k in [5usize, 7, 11, 13, 17, 19, 23] {
        let probes = Probes {
            arch: &arch,
            p0: &p0,
            p1: &p1,
            pc: pc.as_ref(),
            classes: arch.class_probes(k),
        };
        // check: the map reproduces the builder on random weights, bit for bit
        if let Some(m) = probes.map(&wa).filter(|m| m.reproduces(&wr, &pr)) {
            return Ok(m);
        }
    }
    Err("no consistent load map (unsupported weight folding)".into())
}

/// The kind (0 gather, 1 gather * head scale, 2 sum, 3 constant) and constant of a word.
// TRLC-LINKS: REQ-SND-205
fn kind_c(w: &Word) -> (u32, f32) {
    match *w {
        Word::Const(v) => (3, f32::from_bits(v)),
        Word::Gather { b: Some(_), c, .. } => (2, c),
        Word::Gather { mul: true, c, .. } => (1, c),
        Word::Gather { c, .. } => (0, c),
    }
}

/// The source indices (a, b) of a word (0 for constants and a missing b).
// TRLC-LINKS: REQ-SND-205
fn srcs(w: &Word) -> (i64, i64) {
    match *w {
        Word::Gather { a, b, .. } => (a as i64, b.map_or(0, |x| x as i64)),
        Word::Const(_) => (0, 0),
    }
}

/// The first word of a run: its (bank, dest), kind and constant, and sources.
struct RunStart {
    key: (u8, usize),
    kc: (u32, f32),
    a0: i64,
    b0: i64,
}

/// Strides of a run: dest, source a, source b.
#[derive(Clone, Copy)]
struct Strides {
    ds: usize,
    sa: i64,
    sb: i64,
}

/// Run-length encoding state: the words by (bank, dest), and those already in a run.
struct Runs {
    by: std::collections::BTreeMap<(u8, usize), Word>,
    done: std::collections::HashSet<(u8, usize)>,
}

impl Runs {
    // TRLC-LINKS: REQ-SND-205
    fn start(&self, key: (u8, usize)) -> RunStart {
        let w0 = &self.by[&key];
        let (a0, b0) = srcs(w0);
        RunStart {
            key,
            kc: kind_c(w0),
            a0,
            b0,
        }
    }

    /// True when word `n` continues the run `r` with strides `st`.
    // TRLC-LINKS: REQ-SND-205
    fn continues(&self, r: &RunStart, st: Strides, n: usize) -> bool {
        let key = (r.key.0, r.key.1 + n * st.ds);
        let Some(wn) = self.by.get(&key) else {
            return false;
        };
        let (an, bn) = srcs(wn);
        let free = !self.done.contains(&key) && kind_c(wn) == r.kc;
        free && an == r.a0 + n as i64 * st.sa && bn == r.b0 + n as i64 * st.sb
    }

    /// The run from `r` with dest stride `ds` (its words and strides), or None when the next
    /// word does not continue it.
    // TRLC-LINKS: REQ-SND-205
    fn with_stride(&self, r: &RunStart, ds: usize) -> Option<(usize, Strides)> {
        let next = (r.key.0, r.key.1 + ds);
        let w1 = self.by.get(&next)?;
        if self.done.contains(&next) || kind_c(w1) != r.kc {
            return None;
        }
        let (a1, b1) = srcs(w1);
        let (sa, sb) = (a1 - r.a0, b1 - r.b0);
        if r.kc.0 != 3 && (sa < 0 || sb < 0) {
            return None;
        }
        let st = Strides { ds, sa, sb };
        let mut n = 2;
        while self.continues(r, st, n) {
            n += 1;
        }
        Some((n, st))
    }

    /// Encodes the longest run from `key` (dest stride 1 preferred on ties) and marks its
    /// words done.
    // TRLC-LINKS: REQ-SND-205
    fn take(&mut self, key: (u8, usize)) -> [u32; 10] {
        let r = self.start(key);
        let mut best = (
            1,
            Strides {
                ds: 1,
                sa: 0,
                sb: 0,
            },
        );
        for ds in [1usize, 2] {
            let cand = self.with_stride(&r, ds);
            if let Some(c) = cand.filter(|c| c.0 > best.0) {
                best = c;
            }
        }
        let (n, Strides { ds, sa, sb }) = best;
        for i in 0..n {
            self.done.insert((key.0, key.1 + i * ds));
        }
        [
            key.0 as u32,
            key.1 as u32,
            n as u32,
            ds as u32,
            r.kc.0,
            r.a0 as u32,
            sa as u32,
            r.b0 as u32,
            sb as u32,
            r.kc.1.to_bits(),
        ]
    }
}

/// Run-length encodes the words: runs with constant destination stride (1 or 2) and
/// constant source strides; 10 words each: bank, dest, count, dest stride, kind (0 gather,
/// 1 gather * head scale, 2 sum, 3 constant), a, a stride, b, b stride, c (float bits).
// TRLC-LINKS: REQ-SND-205
fn compress(words: &[(u8, usize, Word)]) -> Vec<u32> {
    let mut r = Runs {
        by: Default::default(),
        done: Default::default(),
    };
    // zero constants are written by the region clear
    for &(b, d, w) in words.iter().filter(|x| x.2 != Word::Const(0)) {
        r.by.insert((b, d), w);
    }
    let keys: Vec<(u8, usize)> = r.by.keys().copied().collect();
    let mut runs: Vec<[u32; 10]> = Vec::new();
    for key in keys {
        if !r.done.contains(&key) {
            runs.push(r.take(key));
        }
    }
    let mut v = vec![runs.len() as u32];
    for x in runs {
        v.extend(x);
    }
    v
}

/// Memory that places the weight allocations of a builder run in per-bank regions.
struct Redirect<'a> {
    m: &'a mut dyn Mem,
    map: &'a WeightMap,
    regions: [u32; 5],
    k: usize,
}

impl Mem for Redirect<'_> {
    // TRLC-LINKS: REQ-SND-205
    fn alloc(&mut self, bank: u8, init: &[u32]) -> u32 {
        let k = self.k;
        self.k += 1;
        match self.map.allocs.iter().find(|a| a.0 == k) {
            Some(&(_, b, off)) => {
                assert_eq!(b, bank);
                self.regions[b as usize] + off as u32
            }
            None => self.m.alloc(bank, init),
        }
    }
    // TRLC-LINKS: REQ-SND-205
    fn write(&mut self, addr: u32, w: &[u32]) {
        self.m.write(addr, w);
    }
}

/// A context for weights loaded at run time: the weight regions are allocated (zero) and
/// the builder's other allocations made as usual (`build` is called with zero weights).
/// Returns (context, region table for `_wl_load`: `[bank count = 5, then base, words per
/// bank]`).
// TRLC-LINKS: REQ-SND-205
// ENGMODEL-LINKS: IF-SND-DSP-RUNTIME-LOAD, FLOW-SND-DSP-RUNTIME-LOAD, DO-SND-DSP-STATE, SM-SND-DSP-INSTANCE, STATE-SND-DSP-INST-UNPLACED, STATE-SND-DSP-INST-PLACED, TR-SND-DSP-INST-RESERVE, EVT-SND-DSP-RESERVE
pub fn instance_runtime(m: &mut dyn Mem, map: &WeightMap, build: &Build) -> (u32, u32) {
    let mut regions = [0u32; 5];
    for (b, &n) in map.region_words.iter().enumerate() {
        if n > 0 {
            regions[b] = m.alloc(b as u8, &vec![0; n]);
        }
    }
    let mut r = Redirect {
        m,
        map,
        regions,
        k: 0,
    };
    let ctx = build(&vec![0.0; map.n], &mut r);
    let mut t = vec![5u32];
    for (base, n) in regions.iter().zip(map.region_words) {
        t.extend([*base, n as u32]);
    }
    let ta = r.m.alloc(1, &t);
    (ctx, ta)
}

/// `void wl_load(const uint32_t *map, const uint32_t *regions, const float *w, int hs)`:
/// fills the weight regions of a [`instance_runtime`] context from the flat weights `w`
/// (`hs`: index of the head scale, or -1). Plain hardware loops (PGR ch. 4), one per run.
// TRLC-LINKS: REQ-SND-205, REQ-SND-214
// ENGMODEL-LINKS: IF-SND-DSP-RUNTIME-LOAD, FLOW-SND-DSP-RUNTIME-LOAD, DO-SND-DSP-WEIGHTS, DO-SND-DSP-LOAD-MAP, DO-SND-DSP-STATE, SM-SND-DSP-INSTANCE, STATE-SND-DSP-INST-LOADED, TR-SND-DSP-INST-LOAD, TR-SND-DSP-INST-RELOAD, EVT-SND-DSP-LOAD
pub fn load_asm() -> String {
    let mut a = Asm::new();
    a.raw(include_str!("../asm/abi.inc"));
    a.i(".section .text");
    a.i(".global _wl_load");
    a.label("_wl_load");
    a.i("ENTER");
    a.i("I3 = R4"); // map
    a.i("I2 = R8"); // regions
    a.i("R9 = PASS R12"); // w
    a.i("R10 = DM(1, I6)"); // hs
    load_clear(&mut a);
    load_head_scale(&mut a);
    load_run_fields(&mut a);
    load_kinds(&mut a);
    a.label(".Lwl_next");
    a.i("R11 = R11 - 1");
    a.i("IF NE JUMP .Lwl_run");
    a.label(".Lwl_x");
    a.i("LEAVE");
    a.text
}

/// `_wl_load`: zeroes every region of the table (I2).
// TRLC-LINKS: REQ-SND-205, REQ-SND-204
fn load_clear(a: &mut Asm) {
    a.comment("clear the regions");
    a.i("R0 = DM(0, I2)");
    a.i("I5 = I2");
    a.i("MODIFY(I5, 1)");
    a.i("R2 = 0");
    a.label(".Lwl_r");
    // DAG1 registers through R1 (not through I5/I3, their own DAG, PGR 6-15)
    a.i("R1 = DM(0, I5)");
    a.i("I0 = R1");
    a.i("R1 = DM(1, I5)");
    a.i("R1 = PASS R1");
    a.i("IF EQ JUMP .Lwl_rn");
    a.i("LCNTR = R1, DO .Lwl_z UNTIL LCE");
    a.label(".Lwl_z");
    a.i("DM(I0, M6) = R2");
    a.label(".Lwl_rn");
    a.i("MODIFY(I5, 2)");
    a.i("R0 = R0 - 1");
    a.i("IF NE JUMP .Lwl_r");
}

/// `_wl_load`: F5 = the head scale (1.0 without one), R11 = runs.
// TRLC-LINKS: REQ-SND-205
fn load_head_scale(a: &mut Asm) {
    a.comment("head scale");
    a.i("F5 = 1.0");
    a.i("R10 = PASS R10");
    a.i("IF LT JUMP .Lwl_h");
    a.i("R1 = R9 + R10");
    a.i("I4 = R1");
    a.i("NOP");
    a.i("F5 = DM(0, I4)");
    a.label(".Lwl_h");
    a.i("R11 = DM(I3, M6)"); // runs
    a.i("R11 = PASS R11");
    a.i("IF EQ JUMP .Lwl_x");
}

/// `_wl_load`: one run's header: destination I0/M0, count R13, kind R14, sources
/// I1/M1 and I5/M2, constant F4.
// TRLC-LINKS: REQ-SND-205
fn load_run_fields(a: &mut Asm) {
    a.label(".Lwl_run");
    a.i("R0 = DM(I3, M6)"); // bank
    a.i("R0 = R0 + R0");
    a.i("R0 = R0 + 1");
    a.i("R1 = I2");
    a.i("R0 = R0 + R1");
    a.i("I4 = R0");
    a.i("NOP");
    a.i("R0 = DM(0, I4)"); // region base
    a.i("R1 = DM(I3, M6)"); // dest
    a.i("R0 = R0 + R1");
    a.i("I0 = R0");
    a.i("R13 = DM(I3, M6)"); // count
    a.i("R1 = DM(I3, M6)"); // dest stride
    a.i("M0 = R1");
    a.i("R14 = DM(I3, M6)"); // kind
    a.i("R1 = DM(I3, M6)"); // a
    a.i("R1 = R1 + R9");
    a.i("I1 = R1");
    a.i("R1 = DM(I3, M6)");
    a.i("M1 = R1");
    a.i("R1 = DM(I3, M6)"); // b
    a.i("R1 = R1 + R9");
    a.i("I5 = R1");
    a.i("R1 = DM(I3, M6)");
    a.i("M2 = R1");
    a.i("F4 = DM(I3, M6)"); // c
}

/// `_wl_load`: the run's loop by kind.
// TRLC-LINKS: REQ-SND-205
fn load_kinds(a: &mut Asm) {
    a.i("R13 = PASS R13");
    a.i("IF EQ JUMP .Lwl_next");
    a.i("R1 = 1");
    a.i("COMP(R14, R1)");
    a.i("IF EQ JUMP .Lwl_k1");
    a.i("R1 = 2");
    a.i("COMP(R14, R1)");
    a.i("IF EQ JUMP .Lwl_k2");
    a.i("R1 = 3");
    a.i("COMP(R14, R1)");
    a.i("IF EQ JUMP .Lwl_k3");
    // kind 0: w[a] * c
    a.i("LCNTR = R13, DO .Lwl_e0 UNTIL LCE");
    a.i("F0 = DM(I1, M1)");
    a.i("F0 = F0 * F4");
    a.label(".Lwl_e0");
    a.i("DM(I0, M0) = F0");
    a.i("JUMP .Lwl_next");
    a.label(".Lwl_k1"); // w[a] * c * w[hs]
    a.i("LCNTR = R13, DO .Lwl_e1 UNTIL LCE");
    a.i("F0 = DM(I1, M1)");
    a.i("F0 = F0 * F4");
    a.i("F0 = F0 * F5");
    a.label(".Lwl_e1");
    a.i("DM(I0, M0) = F0");
    a.i("JUMP .Lwl_next");
    a.label(".Lwl_k2"); // (w[a] + w[b]) * c
    a.i("LCNTR = R13, DO .Lwl_e2 UNTIL LCE");
    a.i("F0 = DM(I1, M1)");
    a.i("F1 = DM(I5, M2)");
    a.i("F0 = F0 + F1");
    a.i("F0 = F0 * F4");
    a.label(".Lwl_e2");
    a.i("DM(I0, M0) = F0");
    a.i("JUMP .Lwl_next");
    a.label(".Lwl_k3"); // constant
    a.i("LCNTR = R13, DO .Lwl_e3 UNTIL LCE");
    a.label(".Lwl_e3");
    a.i("DM(I0, M0) = F4");
}

/// Builder and head-scale index for a WaveNet of `cfg`, its histories placed by `place`
/// (block size, the linked code's symbols, block-1 and block-2 history budgets, as
/// [`crate::wavenet::instance`]; [`crate::wavenet::Placement::block1`] for block 1 only).
// TRLC-LINKS: REQ-SND-205
pub fn wavenet_banks<'a>(
    cfg: sound_ref::nam::WaveNetCfg,
    place: crate::wavenet::Placement<'a>,
) -> (usize, Option<usize>, Box<Build<'a>>) {
    let n = cfg.num_weights();
    let b: Box<Build<'a>> = Box::new(move |w: &[f32], m: &mut dyn Mem| {
        let net = sound_ref::nam::WaveNet::from_weights(cfg.clone(), w).expect("weights");
        crate::wavenet::instance(m, &net, &place)
    });
    (n, Some(n - 1), b)
}

/// Builder for an LSTM of architecture `arch` (block `n`).
// TRLC-LINKS: REQ-SND-205
pub fn lstm(arch: crate::lstm::LstmArch, n: usize) -> (usize, Option<usize>, Box<Build<'static>>) {
    let crate::lstm::LstmArch {
        layers,
        hidden,
        skip,
    } = arch;
    let nw = sound_ref::nam::Lstm::num_weights(layers, 1, hidden);
    let b: Box<Build<'static>> = Box::new(move |w: &[f32], m: &mut dyn Mem| {
        let l = sound_ref::nam::Lstm::from_weights(
            sound_ref::nam::LstmShape::mono(layers, hidden, skip),
            w,
        )
        .expect("weights");
        crate::lstm::instance(m, &l, n)
    });
    (nw, None, b)
}

/// Builder for a GRU (`hidden`, Keras order, block `n`).
// TRLC-LINKS: REQ-SND-205
pub fn gru(hidden: usize, skip: bool, n: usize) -> (usize, Option<usize>, Box<Build<'static>>) {
    let nw = sound_ref::nam::Gru::num_weights(hidden);
    let b: Box<Build<'static>> = Box::new(move |w: &[f32], m: &mut dyn Mem| {
        let g = sound_ref::nam::Gru::from_weights(hidden, w, skip).expect("weights");
        crate::gru::instance(m, &g, n)
    });
    (nw, None, b)
}

/// Memory with one arena per bank, at symbolic bases `bank << 24` (relocated later).
#[derive(Default)]
struct Arena {
    init: [Vec<u32>; 5],
    lens: Vec<(u32, usize)>,
}

impl Mem for Arena {
    // TRLC-LINKS: REQ-SND-205
    fn alloc(&mut self, bank: u8, init: &[u32]) -> u32 {
        let v = &mut self.init[bank as usize];
        let a = ((bank as u32) << 24) + v.len() as u32;
        self.lens.push((a, init.len()));
        v.extend(init);
        if v.len() % 2 == 1 {
            v.push(0);
        }
        a
    }
    // TRLC-LINKS: REQ-SND-205
    fn write(&mut self, addr: u32, w: &[u32]) {
        let (b, o) = ((addr >> 24) as usize, (addr & 0xFF_FFFF) as usize);
        self.init[b][o..o + w.len()].copy_from_slice(w);
    }
}

/// A relocatable run-time instance of one architecture: per-bank arenas (initial words),
/// the words that hold arena addresses, and where the context and the region table are.
/// The firmware places each arena anywhere in its bank, copies `init`, applies the
/// relocations (`_wl_reloc`), then loads weights with `_wl_load`.
#[derive(Clone, Debug)]
pub struct Image {
    pub init: [Vec<u32>; 5],
    /// `(bank << 24) | offset` of a word holding an arena offset into bank `target`, and
    /// `target`.
    pub relocs: Vec<(u32, u8)>,
    /// Context and region table as `(bank, offset)`.
    pub ctx: (u8, u32),
    /// Words of the context (its last word: frames per call for WaveNet, the block size
    /// for LSTM / GRU).
    pub ctx_words: usize,
    pub regions: (u8, u32),
    /// Symbols of the shared code the image refers to: relocation target `5 + k` is
    /// `syms[k]`.
    pub syms: Vec<String>,
}

/// A symbol resolver for building images: symbol `k` of `names` at the marker address
/// `(5 + k) << 24`.
// TRLC-LINKS: REQ-SND-205
pub fn symbolic(names: &[String]) -> impl Fn(&str) -> Option<u32> + '_ {
    move |n: &str| {
        names
            .iter()
            .position(|x| x == n)
            .map(|k| (5 + k as u32) << 24)
    }
}

/// The shared WaveNet code's symbols an instance refers to.
// TRLC-LINKS: REQ-SND-205
pub fn wavenet_symbols(cfg: &sound_ref::nam::WaveNetCfg) -> Vec<String> {
    (0..cfg.arrays.len())
        .flat_map(|ai| [format!("wn_out{ai}"), format!("wn_outp{ai}")])
        .collect()
}

/// Which words of an arena image hold addresses to relocate: arena addresses (bank 1-4,
/// within the arena) and shared-code symbol markers (`(5 + k) << 24`, small offsets).
struct Relocator {
    lens: Vec<usize>,
    nsyms: usize,
}

impl Relocator {
    // TRLC-LINKS: REQ-SND-205
    fn relocatable(&self, w: u32) -> bool {
        let t = w >> 24;
        let off = w & 0xFF_FFFF;
        let bank = (1..=4).contains(&t) && (off as usize) < self.lens[t as usize].max(1);
        let sym = t >= 5 && ((t - 5) as usize) < self.nsyms && off < 0x1000;
        bank || sym
    }

    /// Replaces the addresses in arena `b` by their offsets, recording the relocations.
    // TRLC-LINKS: REQ-SND-205
    fn bank(&self, b: u32, init: &mut [u32], relocs: &mut Vec<(u32, u8)>) {
        for (o, w) in init.iter_mut().enumerate() {
            if self.relocatable(*w) {
                let t = *w >> 24;
                *w &= 0xFF_FFFF;
                relocs.push(((b << 24) | o as u32, t as u8));
            }
        }
    }
}

/// The [`Image`] of the architecture `build` makes (with its [`WeightMap`]); `syms`: the
/// shared-code symbols `build` resolves through [`symbolic`] (empty for LSTM / GRU).
// TRLC-LINKS: REQ-SND-205
// ENGMODEL-LINKS: IF-SND-DSP-RUNTIME-LOAD, FLOW-SND-DSP-RUNTIME-LOAD, DO-SND-DSP-INSTANCE-IMAGE, SM-SND-DSP-INSTANCE, STATE-SND-DSP-INST-IMAGE, TR-SND-DSP-INST-PLACE-IMAGE, EVT-SND-DSP-PLACE-IMAGE
pub fn instance_image(map: &WeightMap, build: &Build, syms: &[String]) -> Image {
    let mut a = Arena::default();
    let (ctx, regions) = instance_runtime(&mut a, map, build);
    let mut relocs = Vec::new();
    let r = Relocator {
        lens: a.init.iter().map(|v| v.len()).collect(),
        nsyms: syms.len(),
    };
    for b in 0..5u32 {
        r.bank(b, &mut a.init[b as usize], &mut relocs);
    }
    let split = |p: u32| ((p >> 24) as u8, p & 0xFF_FFFF);
    let ctx_words = a.lens.iter().find(|l| l.0 == ctx).map_or(0, |l| l.1);
    Image {
        init: a.init,
        relocs,
        ctx: split(ctx),
        ctx_words,
        regions: split(regions),
        syms: syms.to_vec(),
    }
}

/// `void wl_reloc(const uint32_t *relocs, int n, const uint32_t *bases)`: adds `bases[target]`
/// to every relocated word (`relocs`: n pairs `[(bank << 24) | offset, target]`; `bases`:
/// index 1-4 the arena addresses by bank, index 5 + k the address of `Image::syms[k]`).
// TRLC-LINKS: REQ-SND-205
// ENGMODEL-LINKS: IF-SND-DSP-RUNTIME-LOAD, FLOW-SND-DSP-RUNTIME-LOAD, DO-SND-DSP-INSTANCE-IMAGE, DO-SND-DSP-STATE, SM-SND-DSP-INSTANCE, STATE-SND-DSP-INST-IMAGE, STATE-SND-DSP-INST-PLACED, TR-SND-DSP-INST-RELOCATE, EVT-SND-DSP-RELOCATE
pub fn reloc_asm() -> String {
    let mut a = Asm::new();
    a.raw(include_str!("../asm/abi.inc"));
    a.i(".section .text");
    a.i(".global _wl_reloc");
    a.label("_wl_reloc");
    a.i("ENTER");
    a.i("I3 = R4");
    a.i("R9 = PASS R12"); // bases
    a.i("R8 = PASS R8");
    a.i("IF EQ JUMP .Lwr_x");
    a.i("R10 = 0xFFFFFF");
    a.i("LCNTR = R8, DO .Lwr_l UNTIL LCE");
    a.i("R0 = DM(I3, M6)"); // (bank << 24) | offset
    a.i("R1 = LSHIFT R0 BY -24");
    a.i("R1 = R1 + R9");
    a.i("I4 = R1");
    a.i("R0 = R0 AND R10");
    a.i("R1 = DM(0, I4)"); // arena base of the word's bank
    a.i("R0 = R0 + R1");
    a.i("I0 = R0");
    a.i("R1 = DM(I3, M6)"); // target bank
    a.i("R1 = R1 + R9");
    a.i("I4 = R1");
    a.i("NOP");
    a.i("R1 = DM(0, I4)");
    a.i("R0 = DM(0, I0)");
    a.i("R0 = R0 + R1");
    a.label(".Lwr_l");
    a.i("DM(0, I0) = R0");
    a.label(".Lwr_x");
    a.i("LEAVE");
    a.text
}

/// The image, map and constants as C source for the firmware: `name_init_b<k>[]`,
/// `name_relocs[]`, `name_map[]` and `#define`s for sizes, context / region table offsets and
/// the head-scale index.
// TRLC-LINKS: REQ-SND-205
// ENGMODEL-LINKS: IF-SND-DSP-RUNTIME-LOAD, FLOW-SND-DSP-RUNTIME-LOAD, DO-SND-DSP-INSTANCE-IMAGE, DO-SND-DSP-LOAD-MAP
pub fn c_source(name: &str, map: &WeightMap, img: &Image) -> String {
    img.c_source(name, map, false)
}

/// `const uint32_t n[] = { v... };`, 8 words per line.
// TRLC-LINKS: REQ-SND-205
fn c_array(s: &mut String, n: &str, v: &[u32]) {
    let _ = write!(s, "const uint32_t {n}[{}] = {{", v.len().max(1));
    for (i, w) in v.iter().enumerate() {
        if i % 8 == 0 {
            let _ = write!(s, "\n   ");
        }
        let _ = write!(s, " 0x{w:08x},");
    }
    if v.is_empty() {
        let _ = write!(s, " 0");
    }
    let _ = writeln!(s, "\n}};");
}

/// The nonzero words of `v` as pairs `{offset, value}`.
// TRLC-LINKS: REQ-SND-205
fn nonzero_pairs(v: &[u32]) -> Vec<u32> {
    v.iter()
        .enumerate()
        .filter(|(_, w)| **w != 0)
        .flat_map(|(o, w)| [o as u32, *w])
        .collect()
}

impl Image {
    /// [`c_source`]; `sparse`: the bank arenas as `name_init_b<k>[]` pairs `{offset, value}` of
    /// the nonzero words (`NAME_BANKk_NONZERO` pairs; the rest of the arena is zero).
    // TRLC-LINKS: REQ-SND-205
    // ENGMODEL-LINKS: IF-SND-DSP-RUNTIME-LOAD, FLOW-SND-DSP-RUNTIME-LOAD, DO-SND-DSP-INSTANCE-IMAGE, DO-SND-DSP-LOAD-MAP
    pub fn c_source(&self, name: &str, map: &WeightMap, sparse: bool) -> String {
        let mut c = CSource {
            img: self,
            name,
            up: name.to_uppercase(),
            sparse,
            s: String::new(),
        };
        c.header();
        for b in 1..5 {
            c.bank(b);
        }
        c.relocs_syms();
        c.weights(map);
        c.layout();
        c_array(&mut c.s, &format!("{name}_map"), &map.words);
        c.s
    }
}

/// C source of an [`Image`] under construction (see [`Image::c_source`]).
struct CSource<'a> {
    img: &'a Image,
    name: &'a str,
    up: String,
    sparse: bool,
    s: String,
}

impl CSource<'_> {
    // TRLC-LINKS: REQ-SND-205
    fn header(&mut self) {
        let s = &mut self.s;
        let _ = writeln!(s, "/* SPDX-License-Identifier: GPL-3.0-or-later */");
        let _ = writeln!(
            s,
            "/* Generated by open-helixlt-sounds sound-dsp::wload (sound-bench wload); do not edit. */"
        );
        let _ = writeln!(s, "#include <stdint.h>");
    }

    /// Arena `b`: its size and initial words (all, or the nonzero pairs when sparse).
    // TRLC-LINKS: REQ-SND-205
    fn bank(&mut self, b: usize) {
        let (s, up, name) = (&mut self.s, &self.up, self.name);
        let init = &self.img.init[b];
        let _ = writeln!(s, "#define {up}_BANK{b}_WORDS {}", init.len());
        if self.sparse {
            let nz = nonzero_pairs(init);
            let _ = writeln!(s, "#define {up}_BANK{b}_NONZERO {}", nz.len() / 2);
            c_array(s, &format!("{name}_init_b{b}"), &nz);
        } else {
            c_array(s, &format!("{name}_init_b{b}"), init);
        }
    }

    /// The relocation pairs and the shared-code symbol table for `wl_reloc`.
    // TRLC-LINKS: REQ-SND-205
    fn relocs_syms(&mut self) {
        let (s, up, name, img) = (&mut self.s, &self.up, self.name, self.img);
        let r: Vec<u32> = img
            .relocs
            .iter()
            .flat_map(|&(p, t)| [p, t as u32])
            .collect();
        let _ = writeln!(s, "#define {up}_RELOCS {}", img.relocs.len());
        c_array(s, &format!("{name}_relocs"), &r);
        let _ = writeln!(s, "#define {up}_SYMS {}", img.syms.len());
        for n in &img.syms {
            let _ = writeln!(s, "extern uint32_t {n}[];");
        }
        let _ = write!(
            s,
            "/* bases[5 + k] for wl_reloc */\nuint32_t *const {name}_syms[{}] = {{",
            img.syms.len().max(1)
        );
        for n in &img.syms {
            let _ = write!(s, " {n},");
        }
        if img.syms.is_empty() {
            let _ = write!(s, " 0");
        }
        let _ = writeln!(s, " }};");
    }

    // TRLC-LINKS: REQ-SND-205
    fn weights(&mut self, map: &WeightMap) {
        let (s, up) = (&mut self.s, &self.up);
        let _ = writeln!(s, "#define {up}_WEIGHTS {}", map.n);
        let _ = writeln!(
            s,
            "#define {up}_HEAD_SCALE {}",
            map.hs.map_or(-1, |h| h as i64)
        );
    }

    /// Where the context and the region table are.
    // TRLC-LINKS: REQ-SND-205
    fn layout(&mut self) {
        let (s, up, img) = (&mut self.s, &self.up, self.img);
        let _ = writeln!(
            s,
            "#define {up}_CTX_BANK {}\n#define {up}_CTX_OFFSET {}",
            img.ctx.0, img.ctx.1
        );
        let _ = writeln!(s, "#define {up}_CTX_WORDS {}", img.ctx_words);
        let _ = writeln!(
            s,
            "/* ctx[{up}_FRAMES_OFFSET]: frames per call (WaveNet); LSTM / GRU: the block size, fixed */"
        );
        let _ = writeln!(
            s,
            "#define {up}_FRAMES_OFFSET {}",
            img.ctx_words.saturating_sub(1)
        );
        let _ = writeln!(
            s,
            "#define {up}_REGIONS_BANK {}\n#define {up}_REGIONS_OFFSET {}",
            img.regions.0, img.regions.1
        );
    }
}
