// ENGMODEL-OWNER-UNIT: FU-SND-BENCH
//! C kernels through sharc-cc (feature `cc`).
#![cfg(feature = "cc")]
use sound_bench::sim::{build, Bank, Dsp, Src};

// TRLC-LINKS: REQ-SND-020
#[test]
fn biquad_c() {
    let src = include_str!("../../sound-dsp/c/biquad.c");
    let p = build(&[Src::C("biquad.c", src)]).unwrap_or_else(|e| panic!("{}", e));
    let mut d = Dsp::new(&p).unwrap();
    let coef = [0.2f32, 0.4, 0.2, -0.5, 0.25, 0.3, 0.1, 0.3, -0.2, 0.1];
    let ca = d.put_f32(Bank::B2, &coef);
    let sa = d.put_f32(Bank::B1, &[0.0; 4]);
    let st = d.alloc(Bank::B1, 3);
    d.write_u32(st, &[2, ca, sa]);
    let x: Vec<f32> = (0..64).map(|i| ((i * 7 % 13) as f32 - 6.0) / 6.0).collect();
    let xa = d.put_f32(Bank::B1, &x);
    let ya = d.alloc(Bank::B1, 64);
    let c = d.call("_biquad_process", &[st, xa, ya, 64]).unwrap();
    eprintln!(
        "biquad C: {} cycles for 64 samples x 2 sections = {:.1}/sample/section",
        c,
        c as f64 / 128.0
    );
}
