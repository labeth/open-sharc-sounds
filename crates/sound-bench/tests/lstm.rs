// ENGMODEL-OWNER-UNIT: FU-SND-BENCH
//! LSTM kernel in the simulator against sound-ref.

use sound_bench::sim::{build, max_err, Bank, Dsp, Src};
use sound_ref::nam::{Lstm, LstmShape};

fn run(m: &Lstm, block: usize, blocks: usize) -> u64 {
    let k = sound_dsp::lstm::generate(m, block).unwrap();
    let p = build(&[Src::Asm("ls.s", &k.asm)]).unwrap_or_else(|e| panic!("{}", e));
    let mut d = Dsp::new(&p).unwrap();
    let x = sound_ref::rng::test_signal(sound_ref::rng::SignalSpec {
        n: block * blocks,
        sr: 48000.0,
        seed: 4,
        amp: 0.8,
    });
    let want = m.process(&mut m.state(), &x, true);
    let xa = d.alloc(Bank::B1, block);
    let ya = d.alloc(Bank::B1, block);
    let mut got = Vec::new();
    let mut cyc = 0;
    for b in 0..blocks {
        d.write_f32(xa, &x[b * block..(b + 1) * block]);
        cyc = d.call("_ls_process", &[xa, ya, block as u32]).unwrap();
        got.extend(d.read_f32(ya, block));
    }
    let (e, mx) = max_err(&got, &want);
    eprintln!(
        "H={} layers={} cycles/block {} err {:e} peak {}",
        m.hidden,
        m.layers.len(),
        cyc,
        e,
        mx
    );
    if e > 2e-5 * mx.max(1e-3) {
        for (t, (g, w)) in got.iter().zip(&want).enumerate().take(20) {
            eprintln!("{:4} {:12.6e} {:12.6e}", t, g, w);
        }
        panic!("mismatch");
    }
    cyc
}

// TRLC-LINKS: REQ-SND-010
#[test]
fn lstm_small() {
    run(&Lstm::random(LstmShape::mono(1, 4, true), 2), 8, 3);
}

// TRLC-LINKS: REQ-SND-010
#[test]
fn lstm_two_layers() {
    run(&Lstm::random(LstmShape::mono(2, 6, false), 3), 8, 2);
}

// TRLC-LINKS: REQ-SND-010
#[test]
fn gru_matches_reference() {
    for h in [2usize, 8] {
        let m = sound_ref::nam::Gru::random(h, 5, true);
        let b = sound_bench::budget::gru(
            "gru",
            &m,
            sound_bench::budget::Run {
                block: 8,
                blocks: 3,
            },
        )
        .unwrap_or_else(|e| panic!("{}", e));
        eprintln!(
            "GRU H={} {:.1} cyc/sample err {:e}",
            h, b.cycles_per_sample, b.rel_err
        );
        assert!(b.rel_err < 2e-5);
    }
}

/// Two generated LSTM instances (different models) in one image, run interleaved.
// TRLC-LINKS: REQ-SND-010
#[test]
fn two_instances() {
    let g = Lstm::random(LstmShape::mono(1, 8, true), 11);
    let bs = Lstm::random(LstmShape::mono(1, 12, true), 12);
    let a1 = sound_dsp::asm::instance(
        &sound_dsp::lstm::generate(&g, 16).unwrap().asm,
        "ls_",
        "gtr",
    );
    let a2 = sound_dsp::asm::instance(
        &sound_dsp::lstm::generate(&bs, 16).unwrap().asm,
        "ls_",
        "bass",
    );
    let p = build(&[Src::Asm("gtr.s", &a1), Src::Asm("bass.s", &a2)])
        .unwrap_or_else(|e| panic!("{}", e));
    let mut d = Dsp::new(&p).unwrap();
    let x = sound_ref::rng::test_signal(sound_ref::rng::SignalSpec {
        n: 64,
        sr: 48000.0,
        seed: 4,
        amp: 0.8,
    });
    let w1 = g.process(&mut g.state(), &x, true);
    let w2 = bs.process(&mut bs.state(), &x, true);
    let xa = d.alloc(Bank::B1, 16);
    let ya = d.alloc(Bank::B1, 16);
    let (mut o1, mut o2) = (Vec::new(), Vec::new());
    for b in 0..4 {
        d.write_f32(xa, &x[b * 16..(b + 1) * 16]);
        d.call("_gtr_process", &[xa, ya, 16]).unwrap();
        o1.extend(d.read_f32(ya, 16));
        d.call("_bass_process", &[xa, ya, 16]).unwrap();
        o2.extend(d.read_f32(ya, 16));
    }
    assert!(max_err(&o1, &w1).0 < 1e-5);
    assert!(max_err(&o2, &w2).0 < 1e-5);
}

/// One shared LSTM code copy serving two different models of the same size.
// TRLC-LINKS: REQ-SND-010
#[test]
fn shared_code_instances() {
    let (a, b) = (
        Lstm::random(LstmShape::mono(1, 12, true), 31),
        Lstm::random(LstmShape::mono(1, 12, true), 32),
    );
    let k =
        sound_dsp::lstm::generate_shared(sound_dsp::lstm::LstmArch::new(1, 12, true), 16).unwrap();
    let p = build(&[Src::Asm("ls.s", &k.asm)]).unwrap_or_else(|e| panic!("{}", e));
    let mut d = Dsp::new(&p).unwrap();
    let ca = sound_dsp::lstm::instance(&mut d, &a, 16);
    let cb = sound_dsp::lstm::instance(&mut d, &b, 16);
    let x = sound_ref::rng::test_signal(sound_ref::rng::SignalSpec {
        n: 64,
        sr: 48000.0,
        seed: 4,
        amp: 0.8,
    });
    let wa = a.process(&mut a.state(), &x, true);
    let wb = b.process(&mut b.state(), &x, true);
    let xa = d.alloc(Bank::B1, 16);
    let ya = d.alloc(Bank::B1, 16);
    let (mut oa, mut ob) = (Vec::new(), Vec::new());
    for blk in 0..4 {
        d.write_f32(xa, &x[blk * 16..(blk + 1) * 16]);
        d.call("_ls_run", &[ca, xa, ya]).unwrap();
        oa.extend(d.read_f32(ya, 16));
        d.call("_ls_run", &[cb, xa, ya]).unwrap();
        ob.extend(d.read_f32(ya, 16));
    }
    assert!(max_err(&oa, &wa).0 < 1e-5);
    assert!(max_err(&ob, &wb).0 < 1e-5);
}

/// One shared GRU code copy serving two models.
// TRLC-LINKS: REQ-SND-010
#[test]
fn gru_shared_instances() {
    let (a, b) = (
        sound_ref::nam::Gru::random(8, 41, true),
        sound_ref::nam::Gru::random(8, 42, true),
    );
    let k = sound_dsp::gru::generate_shared(8, true, 16).unwrap();
    let p = build(&[Src::Asm("gr.s", &k.asm)]).unwrap_or_else(|e| panic!("{}", e));
    let mut d = Dsp::new(&p).unwrap();
    let ca = sound_dsp::gru::instance(&mut d, &a, 16);
    let cb = sound_dsp::gru::instance(&mut d, &b, 16);
    let x = sound_ref::rng::test_signal(sound_ref::rng::SignalSpec {
        n: 64,
        sr: 48000.0,
        seed: 4,
        amp: 0.8,
    });
    let wa = a.process(&mut [0.0; 8], &x, true);
    let wb = b.process(&mut [0.0; 8], &x, true);
    let xa = d.alloc(Bank::B1, 16);
    let ya = d.alloc(Bank::B1, 16);
    let (mut oa, mut ob) = (Vec::new(), Vec::new());
    for blk in 0..4 {
        d.write_f32(xa, &x[blk * 16..(blk + 1) * 16]);
        d.call("_gru_run", &[ca, xa, ya]).unwrap();
        oa.extend(d.read_f32(ya, 16));
        d.call("_gru_run", &[cb, xa, ya]).unwrap();
        ob.extend(d.read_f32(ya, 16));
    }
    assert!(max_err(&oa, &wa).0 < 1e-5);
    assert!(max_err(&ob, &wb).0 < 1e-5);
}
