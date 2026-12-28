// ENGMODEL-OWNER-UNIT: FU-SND-BENCH
//! UPOLS convolution kernel in the simulator against the reference and direct FIR.

use sound_bench::sim::{build, max_err, Bank, Dsp, Src};
use sound_ref::conv::{fir_direct, Upols};
use sound_ref::rng::Rng;

fn run(n: usize, b: usize, blocks: usize) -> u64 {
    let mut r = Rng::new(7);
    let h: Vec<f32> = (0..n)
        .map(|k| r.uniform(1.0) * (-(k as f32) / n as f32 * 5.0).exp())
        .collect();
    let k = sound_dsp::conv::generate(&h, b).unwrap();
    let p = build(&[Src::Asm("cv.s", &k.asm)]).unwrap_or_else(|e| panic!("{}", e));
    let mut d = Dsp::new(&p).unwrap();
    let x: Vec<f32> = (0..b * blocks).map(|_| r.uniform(0.5)).collect();
    let want = Upols::new(&h, b).process(&x);
    let direct = fir_direct(&h, &x);
    let xa = d.alloc(Bank::B1, b);
    let ya = d.alloc(Bank::B1, b);
    let mut got = Vec::new();
    let mut cyc = 0;
    for i in 0..blocks {
        d.write_f32(xa, &x[i * b..(i + 1) * b]);
        cyc = d.call("_cv_process", &[xa, ya]).unwrap();
        got.extend(d.read_f32(ya, b));
    }
    let (e, m) = max_err(&got, &want);
    let (e2, _) = max_err(&got, &direct);
    eprintln!(
        "N={} B={} cycles/block {} err vs ref {:e} vs direct {:e} peak {}",
        n, b, cyc, e, e2, m
    );
    if e > 1e-5 * m.max(1e-3) {
        for (t, (g, w)) in got.iter().zip(&want).enumerate().take(2 * b) {
            eprintln!("{:4} {:12.6e} {:12.6e}", t, g, w);
        }
        panic!("mismatch");
    }
    cyc
}

// TRLC-LINKS: REQ-SND-010
#[test]
fn upols_small() {
    run(40, 8, 8);
}

// TRLC-LINKS: REQ-SND-010
#[test]
fn upols_1024_b32() {
    run(1024, 32, 40);
}

// TRLC-LINKS: REQ-SND-010
#[test]
fn fir_direct_kernel() {
    let mut r = Rng::new(9);
    for (n, b) in [(5usize, 4usize), (64, 16), (257, 32)] {
        let h: Vec<f32> = (0..n).map(|_| r.uniform(0.5)).collect();
        let k = sound_dsp::fir::generate(&h, b).unwrap();
        let p = build(&[Src::Asm("fir.s", &k.asm)]).unwrap_or_else(|e| panic!("{}", e));
        let mut d = Dsp::new(&p).unwrap();
        let x: Vec<f32> = (0..b * 12).map(|_| r.uniform(0.5)).collect();
        let want = fir_direct(&h, &x);
        let xa = d.alloc(Bank::B1, b);
        let ya = d.alloc(Bank::B1, b);
        let mut got = Vec::new();
        let mut cyc = 0;
        for i in 0..12 {
            d.write_f32(xa, &x[i * b..(i + 1) * b]);
            cyc = d.call("_fir_process", &[xa, ya]).unwrap();
            got.extend(d.read_f32(ya, b));
        }
        let (e, m) = max_err(&got, &want);
        eprintln!("FIR N={} B={} cycles/block {} err {:e}", n, b, cyc, e);
        assert!(e < 1e-5 * m.max(1e-3), "N={} err {}", n, e);
    }
}

/// One shared UPOLS code copy serving three IRs of different lengths (state-pointer form).
// TRLC-LINKS: REQ-SND-010
#[test]
fn upols_shared_instances() {
    let b = 32;
    let mut r = Rng::new(21);
    let irs: Vec<Vec<f32>> = [100usize, 1024, 2048]
        .iter()
        .map(|&n| {
            (0..n)
                .map(|k| r.uniform(1.0) * (-(k as f32) / n as f32 * 4.0).exp())
                .collect()
        })
        .collect();
    let k = sound_dsp::conv::generate_shared(b).unwrap();
    let p = build(&[Src::Asm("cv.s", &k.asm)]).unwrap_or_else(|e| panic!("{}", e));
    let mut d = Dsp::new(&p).unwrap();
    let ctx: Vec<u32> = irs
        .iter()
        .map(|h| sound_dsp::conv::instance(&mut d, h, b))
        .collect();
    let x: Vec<f32> = (0..b * 10).map(|_| r.uniform(0.5)).collect();
    let xa = d.alloc(Bank::B1, b);
    let ya = d.alloc(Bank::B1, b);
    let mut got = vec![Vec::new(); 3];
    for blk in 0..10 {
        d.write_f32(xa, &x[blk * b..(blk + 1) * b]);
        for (i, c) in ctx.iter().enumerate() {
            d.call("_cv_run", &[*c, xa, ya]).unwrap();
            got[i].extend(d.read_f32(ya, b));
        }
    }
    for (i, h) in irs.iter().enumerate() {
        let want = fir_direct(h, &x);
        let (e, m) = max_err(&got[i], &want);
        assert!(e < 1e-5 * m.max(1e-3), "IR {} err {}", i, e);
    }
}

/// Real non-uniform partitioned convolution against direct convolution.
// TRLC-LINKS: REQ-SND-010
#[test]
fn nupols_simulated() {
    let b = sound_bench::budget::nupols_sim(1200, 16, &[(16, 16), (64, 8), (128, 4)])
        .unwrap_or_else(|e| panic!("{}", e));
    eprintln!(
        "{} {:.1} cyc/sample err {:e} {}",
        b.name, b.cycles_per_sample, b.rel_err, b.note
    );
    assert!(b.rel_err < 2e-5);
}

/// IR loaded at run time on the DSP (`_cv_load`): the spectra match the host-built ones to
/// rounding, and the output matches direct convolution; reports the load cost.
// TRLC-LINKS: REQ-SND-010
#[test]
fn ir_loaded_at_run_time() {
    let b = 32;
    let mut r = Rng::new(33);
    let k = sound_dsp::conv::generate_shared(b).unwrap();
    let p = build(&[Src::Asm("cv.s", &k.asm)]).unwrap_or_else(|e| panic!("{}", e));
    let mut d = Dsp::new(&p).unwrap();
    for &n in &[1usize, 100, 1024, 1000] {
        let h: Vec<f32> = (0..n)
            .map(|k| r.uniform(1.0) * (-(k as f32) / n as f32 * 4.0).exp())
            .collect();
        let host = sound_dsp::conv::instance(&mut d, &h, b);
        let rt = sound_dsp::conv::instance_runtime(&mut d, 1024, b);
        let ha = d.alloc(Bank::B3, n);
        d.write_f32(ha, &h);
        let cyc = d.call("_cv_load", &[rt, ha, n as u32]).unwrap();
        let np = d.read_u32(rt + 5, 1)[0] as usize;
        let slot = b + 2;
        let words = n.div_ceil(b) * slot;
        let hc = d.read_u32(host, 5);
        let rc = d.read_u32(rt, 5);
        // the DSP FFT rounds like the input path, within ulps of the host FFT
        for k in [3, 4] {
            let (e, m) = max_err(&d.read_f32(rc[k], words), &d.read_f32(hc[k], words));
            assert!(e <= 1e-6 * m.max(1e-3), "spectra n={n} err {e}");
        }
        eprintln!("cv_load {n} taps ({np} partitions of room): {cyc} cycles");
        let x: Vec<f32> = (0..b * 40).map(|_| r.uniform(0.5)).collect();
        let xa = d.alloc(Bank::B1, b);
        let ya = d.alloc(Bank::B1, b);
        let mut got = Vec::new();
        for blk in 0..40 {
            d.write_f32(xa, &x[blk * b..(blk + 1) * b]);
            d.call("_cv_run", &[rt, xa, ya]).unwrap();
            got.extend(d.read_f32(ya, b));
        }
        let (e, m) = max_err(&got, &fir_direct(&h, &x));
        assert!(e < 1e-5 * m.max(1e-3), "n={n} err {e}");
    }
}
