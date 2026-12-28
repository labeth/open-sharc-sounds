// ENGMODEL-OWNER-UNIT: FU-SND-BENCH
//! Cab IR on the simulated FIR accelerator (feature `cc`: the driver is C).
#![cfg(feature = "cc")]

// TRLC-LINKS: REQ-SND-010
#[test]
fn fir_accelerator_cab() {
    for n in [64usize, 1024] {
        let b = sound_bench::budget::fir_accel_sim(n, 32).unwrap_or_else(|e| panic!("{}", e));
        let f = sound_bench::budget::fir_accel(n, 32);
        eprintln!(
            "accel N={} sim {} cyc/block ({:.1}%) vs formula {} ({:.1}%), err {:e}",
            n, b.cycles_per_block, b.pct_dsp_48k, f.cycles_per_block, f.pct_dsp_48k, b.rel_err
        );
        assert!(b.rel_err < 1e-5);
    }
}
