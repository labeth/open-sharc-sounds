//! The fast drum kernels (sound_dsp::drm) against the firmware's original drm_kern.s, bit for
//! bit, on random argument blocks. The reference is pinned (tests/data/drm_kern_reference.s,
//! from open-helixlt-firmware), independent of the firmware checkout.
use sound_bench::sim::{build, Bank, Dsp, Src};

fn fw_src() -> String {
    include_str!("data/drm_kern_reference.s").to_string()
}

struct Rng(u64);
impl Rng {
    fn f(&mut self, lo: f32, hi: f32) -> f32 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        lo + (hi - lo) * ((self.0 >> 40) as f32 / (1u64 << 24) as f32)
    }
}

const N: usize = 64;

/// The firmware's kernels and the fast ones in one image.
fn program(fw: &str) -> sound_bench::sim::Program {
    let fast = sound_dsp::drm::drm_fast_asm("dkf");
    build(&[Src::Asm("drm_kern.s", fw), Src::Asm("drm_fast.s", &fast)])
        .unwrap_or_else(|e| panic!("{}", e))
}

/// The kernels' buffers: six sample buffers, biquad coefficients and state, phases,
/// increments and the argument block.
struct Bufs {
    bufs: Vec<u32>,
    bq: u32,
    phs: u32,
    incs: u32,
    arg: u32,
}

/// One random case of kernel `name`: `n` samples, trial `trial`.
struct Case<'a> {
    name: &'a str,
    n: usize,
    trial: usize,
    data: Vec<Vec<f32>>,
    coef: Vec<f32>,
    ph: Vec<f32>,
    inc: Vec<f32>,
    env: f32,
    dec: f32,
    gain: f32,
    g2: f32,
}

impl<'a> Case<'a> {
    fn new(r: &mut Rng, name: &'a str, (n, trial): (usize, usize)) -> Case<'a> {
        let data: Vec<Vec<f32>> = (0..6)
            .map(|_| (0..N + 4).map(|_| r.f(-1.0, 1.0)).collect())
            .collect();
        let coef: Vec<f32> = vec![
            r.f(0.0, 0.5),
            r.f(-0.5, 0.5),
            r.f(-0.5, 0.5),
            r.f(-1.5, 0.0),
            r.f(0.2, 0.7),
            r.f(-0.1, 0.1),
            r.f(-0.1, 0.1),
        ];
        let ph: Vec<f32> = (0..8).map(|_| r.f(0.0, 0.999)).collect();
        let inc: Vec<f32> = (0..8).map(|_| r.f(0.001, 0.4)).collect();
        let (env, dec, gain, g2) = (r.f(0.1, 1.0), r.f(0.99, 1.0), r.f(0.1, 1.5), r.f(0.1, 1.5));
        Case {
            name,
            n,
            trial,
            data,
            coef,
            ph,
            inc,
            env,
            dec,
            gain,
            g2,
        }
    }
}

fn f(x: f32) -> u32 {
    x.to_bits()
}

impl Bufs {
    fn new(d: &mut Dsp) -> Bufs {
        Bufs {
            bufs: (0..6).map(|_| d.alloc(Bank::B1, N + 4)).collect(),
            bq: d.alloc(Bank::B2, 7),
            phs: d.alloc(Bank::B2, 8),
            incs: d.alloc(Bank::B2, 8),
            arg: d.alloc(Bank::B2, 12),
        }
    }

    /// The biquad's argument block (in place on the first buffer in trial 1).
    fn bq_args(&self, c: &Case) -> Vec<u32> {
        let out = if c.trial == 1 {
            self.bufs[0]
        } else {
            self.bufs[1]
        };
        vec![self.bq, self.bufs[0], out, c.n as u32]
    }

    /// The oscillator's argument block (no frequency glide in trial 1).
    fn osc_args(&self, c: &Case) -> Vec<u32> {
        vec![
            self.bufs[0],
            c.n as u32,
            f(c.ph[0]),
            f(c.inc[0] * 0.2),
            f(if c.trial == 1 { 0.0 } else { c.inc[1] * 0.5 }),
            f(c.env),
            f(c.dec),
            f(c.g2),
            f(c.dec),
            f(c.gain),
        ]
    }

    /// The argument block of the case's kernel.
    fn args(&self, c: &Case) -> Vec<u32> {
        let (b, n) = (&self.bufs, c.n as u32);
        match c.name {
            "bq" => self.bq_args(c),
            "envmix" => vec![b[0], b[1], n, f(c.env), f(c.dec), f(c.gain)],
            "pan" => vec![b[0], b[1], b[2], n, f(c.gain), f(c.g2)],
            "noise" => vec![b[0], n, self.phs, f(c.env), f(c.dec), f(c.gain)],
            "osc" => self.osc_args(c),
            _ => {
                let k = 1 + c.trial * 2 + (c.n % 2);
                vec![b[0], n, self.phs, self.incs, k as u32, f(0.25 * c.gain)]
            }
        }
    }

    /// Runs the case on kernel prefix `fun` from the case's data; returns (cycles, every buffer
    /// word after the call).
    fn run(&self, d: &mut Dsp, c: &Case, fun: &str) -> (u64, Vec<u32>) {
        for (b, v) in self.bufs.iter().zip(&c.data) {
            d.write_f32(*b, v);
        }
        d.write_f32(self.bq, &c.coef);
        d.write_f32(self.phs, &c.ph);
        d.write_f32(self.incs, &c.inc);
        d.write_u32(self.arg, &self.args(c));
        let cyc = d.call(&format!("_{fun}_{}", c.name), &[self.arg]).unwrap();
        let mut st = Vec::new();
        for b in &self.bufs {
            st.extend(d.read_u32(*b, N + 4));
        }
        st.extend(d.read_u32(self.bq, 7));
        st.extend(d.read_u32(self.phs, 8));
        st.extend(d.read_u32(self.arg, 6));
        (cyc, st)
    }
}

/// The simulator with both kernel sets, their buffers and the case generator.
struct Bench {
    d: Dsp,
    m: Bufs,
    r: Rng,
}

impl Bench {
    /// One case on both kernels: the state must match bit for bit; returns their cycles.
    fn check_case(&mut self, name: &str, n: usize, trial: usize) -> (u64, u64) {
        let c = Case::new(&mut self.r, name, (n, trial));
        let (cr, sr) = self.m.run(&mut self.d, &c, "dk");
        let (cf, sf) = self.m.run(&mut self.d, &c, "dkf");
        assert!(
            sr == sf,
            "{name} n={n} trial {trial}: state differs at {:?}",
            sr.iter().zip(&sf).position(|(a, b)| a != b)
        );
        (cr, cf)
    }

    /// Every block length and trial of kernel `name`; the cycles at n = 32, trial 0.
    fn check_kernel(&mut self, name: &str) -> (u64, u64) {
        let (mut c_ref, mut c_fast) = (0u64, 0u64);
        for (n, trial) in [0usize, 1, 2, 3, 32, N]
            .into_iter()
            .flat_map(|n| (0..3).map(move |t| (n, t)))
        {
            let (cr, cf) = self.check_case(name, n, trial);
            if n == 32 && trial == 0 {
                (c_ref, c_fast) = (cr, cf);
            }
        }
        (c_ref, c_fast)
    }
}

// TRLC-LINKS: REQ-SND-010
#[test]
fn fast_drum_kernels_bit_exact() {
    let fw = fw_src();
    let p = program(&fw);
    let mut d = Dsp::new(&p).unwrap();
    let m = Bufs::new(&mut d);
    let mut bench = Bench { d, m, r: Rng(5) };
    let mut rows = Vec::new();
    for name in ["bq", "envmix", "pan", "squares", "noise", "osc"] {
        let (c_ref, c_fast) = bench.check_kernel(name);
        rows.push(format!("{name}: {c_ref} -> {c_fast} cycles at n=32"));
    }
    for l in rows {
        eprintln!("{l}");
    }
}

/// The kit's buffers at n = 32: two mono buffers, a stereo pair, the biquad, phases,
/// increments, the noise generator state and the argument block.
struct Kit {
    n: u32,
    a: u32,
    b: u32,
    l: u32,
    r: u32,
    bq: u32,
    ph: u32,
    inc: u32,
    rng: u32,
    arg: u32,
}

impl Kit {
    fn new(d: &mut Dsp) -> Kit {
        let n = 32u32;
        let a = d.alloc(Bank::B1, n as usize);
        let b = d.alloc(Bank::B1, n as usize);
        let l = d.alloc(Bank::B2, n as usize);
        let r = d.alloc(Bank::B2, n as usize);
        let bq = d.alloc(Bank::B2, 7);
        d.write_f32(bq, &[0.2, 0.0, -0.2, -1.5, 0.6, 0.0, 0.0]);
        let ph = d.alloc(Bank::B2, 8);
        let inc = d.alloc(Bank::B2, 8);
        d.write_f32(
            inc,
            &[0.01, 0.013, 0.017, 0.019, 0.023, 0.029, 0.031, 0.037],
        );
        let rng = d.alloc(Bank::B2, 1);
        d.write_u32(rng, &[12345]);
        let arg = d.alloc(Bank::B2, 12);
        Kit {
            n,
            a,
            b,
            l,
            r,
            bq,
            ph,
            inc,
            rng,
            arg,
        }
    }

    /// Cycles of kernel `fun` on the argument block `w`.
    fn cost(&self, d: &mut Dsp, fun: &str, w: Vec<u32>) -> u64 {
        d.write_u32(self.arg, &w);
        d.call(fun, &[self.arg]).unwrap()
    }

    /// The per-call costs of the kernels with prefix `pre`.
    fn costs(&self, d: &mut Dsp, pre: &str) -> Costs {
        let (a, b, n) = (self.a, self.b, self.n);
        let osc = self.cost(
            d,
            &format!("_{pre}_osc"),
            vec![
                a,
                n,
                f(0.25),
                f(0.002),
                f(0.004),
                f(1.0),
                f(0.999),
                f(1.0),
                f(0.9995),
                f(1.0),
            ],
        );
        let noise = self.cost(
            d,
            &format!("_{pre}_noise"),
            vec![a, n, self.rng, f(1.0), f(0.999), f(0.3)],
        );
        let env = self.cost(
            d,
            &format!("_{pre}_envmix"),
            vec![b, a, n, f(1.0), f(0.999), f(0.9)],
        );
        let bqc = self.cost(d, &format!("_{pre}_bq"), vec![self.bq, b, b, n]);
        self.square_and_pan_costs(
            d,
            pre,
            Costs {
                osc,
                noise,
                env,
                bqc,
                ..Costs::default()
            },
        )
    }

    /// Adds the squares, pan and zero costs to `c`.
    fn square_and_pan_costs(&self, d: &mut Dsp, pre: &str, c: Costs) -> Costs {
        let (a, b, n) = (self.a, self.b, self.n);
        let sq6 = self.cost(
            d,
            &format!("_{pre}_squares"),
            vec![b, n, self.ph, self.inc, 6, f(0.25)],
        );
        let sq2 = self.cost(
            d,
            &format!("_{pre}_squares"),
            vec![b, n, self.ph, self.inc, 2, f(0.5)],
        );
        let pan = self.cost(
            d,
            &format!("_{pre}_pan"),
            vec![a, self.l, self.r, n, f(0.7), f(0.7)],
        );
        let zero = d.call("_dk_zero", &[a, n]).unwrap();
        Costs {
            sq6,
            sq2,
            pan,
            zero,
            ..c
        }
    }
}

/// Per-call cycles of each drum kernel at n = 32.
#[derive(Clone, Copy, Default)]
struct Costs {
    osc: u64,
    noise: u64,
    env: u64,
    bqc: u64,
    sq6: u64,
    sq2: u64,
    pan: u64,
    zero: u64,
}

/// The kit's worst case from the kernel costs (printed per voice); returns it.
fn kit_cycles(pre: &str, c: &Costs, n: u32) -> u64 {
    let Costs {
        osc,
        noise,
        env,
        bqc,
        sq6,
        sq2,
        pan,
        zero,
    } = *c;
    let kick = zero + osc + noise + pan;
    let snare = zero + 2 * osc + zero + noise + bqc + env + pan;
    let hat = 2 * zero + sq6 + bqc + env + pan;
    let tom = kick;
    let clap = zero + zero + noise + bqc + env + pan;
    let perc = 2 * zero + sq2 + bqc + 2 * env + pan;
    let kit = kick + snare + hat + 2 * tom + clap + perc;
    eprintln!(
        "{pre}: osc {osc} noise {noise} envmix {env} bq {bqc} squares6 {sq6} squares2 {sq2} pan {pan} zero {zero}; voices kick {kick} snare {snare} hat {hat} clap {clap} perc {perc}; kit {kit} cyc/blk = {:.1} cyc/sample = {:.2}% DSP",
        kit as f64 / n as f64,
        100.0 * kit as f64 / n as f64 * 48000.0 / 450e6
    );
    kit
}

/// Per-call costs at n = 32 of every drum kernel (firmware and fast), and the kit's worst case
/// (all voices sounding) from drums.c's render(): kick, snare, closed hat, two toms, clap,
/// perc (tone mode).
// TRLC-LINKS: REQ-SND-010
#[test]
fn drum_kit_costs() {
    let fw = fw_src();
    let fast = sound_dsp::drm::drm_fast_asm("dkf");
    let p = build(&[Src::Asm("drm_kern.s", &fw), Src::Asm("drm_fast.s", &fast)]).unwrap();
    let mut d = Dsp::new(&p).unwrap();
    let kit = Kit::new(&mut d);
    let mut k = std::collections::HashMap::new();
    for pre in ["dk", "dkf"] {
        let c = kit.costs(&mut d, pre);
        k.insert(pre, kit_cycles(pre, &c, kit.n));
    }
    assert!(k["dkf"] < k["dk"]);
}
