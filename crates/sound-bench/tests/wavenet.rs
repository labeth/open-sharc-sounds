// ENGMODEL-OWNER-UNIT: FU-SND-BENCH
//! WaveNet kernel in the simulator against sound-ref.

use sound_bench::sim::{build, Bank, Dsp, Src};
use sound_dsp::wavenet;
use sound_ref::nam::*;

fn run(net: &WaveNet, block: usize, blocks: usize) -> (Vec<f32>, Vec<f32>, Vec<u64>) {
    let k = wavenet::generate(net, block).unwrap();
    let p = build(&[Src::Asm("wn.s", &k.asm)]).unwrap_or_else(|e| panic!("{}", e));
    let mut d = Dsp::new(&p).unwrap();
    let x = sound_ref::rng::test_signal(sound_ref::rng::SignalSpec {
        n: block * blocks,
        sr: 48000.0,
        seed: 3,
        amp: 0.8,
    });
    let want = net.process(&mut net.state(), &x, true);
    let xa = d.alloc(Bank::B1, block);
    let ya = d.alloc(Bank::B1, block);
    let mut got = Vec::new();
    let mut cyc = Vec::new();
    for b in 0..blocks {
        d.write_f32(xa, &x[b * block..(b + 1) * block]);
        cyc.push(d.call("_wn_process", &[xa, ya, block as u32]).unwrap());
        got.extend(d.read_f32(ya, block));
    }
    (got, want, cyc)
}

fn check(got: &[f32], want: &[f32]) {
    let (e, m) = sound_bench::sim::max_err(got, want);
    eprintln!("max err {:e} (peak {})", e, m);
    if e > 2e-5 * m.max(1e-3) {
        for (t, (g, w)) in got.iter().zip(want).enumerate().take(40) {
            eprintln!("{:4} {:12.6e} {:12.6e}", t, g, w);
        }
        panic!("mismatch");
    }
}

// TRLC-LINKS: REQ-SND-010
#[test]
fn tiny() {
    let cfg = WaveNetCfg {
        arrays: vec![LayerArrayCfg {
            input_size: 1,
            condition_size: 1,
            head_size: 1,
            channels: 2,
            kernel_size: 3,
            dilations: vec![1, 2],
            activation: sound_ref::act::Act::Tanh,
            gated: false,
            head_bias: true,
        }],
    };
    let net = WaveNet::random(cfg, 5);
    let (g, w, c) = run(&net, 8, 3);
    eprintln!("cycles {:?}", c);
    check(&g, &w);
}

// TRLC-LINKS: REQ-SND-010
#[test]
fn nano() {
    let net = WaveNet::random(Preset::Nano.config(), 9);
    let (g, w, c) = run(&net, 16, 3);
    eprintln!("cycles {:?}", c);
    check(&g, &w);
}

// TRLC-LINKS: REQ-SND-010
#[test]
fn gated() {
    for ch in [2usize, 6] {
        let mut cfg = Preset::Feather.config();
        for a in cfg.arrays.iter_mut() {
            a.gated = true;
        }
        cfg.arrays[0].channels = ch;
        cfg.arrays[0].head_size = cfg.arrays[1].channels;
        cfg.arrays[1].input_size = ch;
        cfg.arrays[0].dilations.truncate(3);
        cfg.arrays[1].dilations.truncate(4);
        let net = WaveNet::random(cfg, 13);
        let (g, w, c) = run(&net, 16, 3);
        eprintln!("gated ch={} cycles {:?}", ch, c);
        check(&g, &w);
    }
}

/// Two nano models on one WaveNet code copy (state-pointer form).
// TRLC-LINKS: REQ-SND-010
#[test]
fn shared_instances() {
    let a = WaveNet::random(Preset::Nano.config(), 51);
    let b = WaveNet::random(Preset::Nano.config(), 52);
    let k = wavenet::generate(&a, 16).unwrap();
    let p = build(&[Src::Asm("wn.s", &k.asm)]).unwrap_or_else(|e| panic!("{}", e));
    let mut d = Dsp::new(&p).unwrap();
    let syms = p.clone();
    let shared = move |n: &str| syms.sym(n);
    let free = d.free(Bank::B1) as usize;
    let cb = wavenet::instance(
        &mut d,
        &b,
        &wavenet::Placement::block1(16, &shared, free.saturating_sub(4096)),
    );
    let x = sound_ref::rng::test_signal(sound_ref::rng::SignalSpec {
        n: 64,
        sr: 48000.0,
        seed: 3,
        amp: 0.8,
    });
    let wa = a.process(&mut a.state(), &x, true);
    let wb = b.process(&mut b.state(), &x, true);
    let xa = d.alloc(Bank::B1, 16);
    let ya = d.alloc(Bank::B1, 16);
    let (mut oa, mut ob) = (Vec::new(), Vec::new());
    for blk in 0..4 {
        d.write_f32(xa, &x[blk * 16..(blk + 1) * 16]);
        d.call("_wn_process", &[xa, ya, 16]).unwrap();
        oa.extend(d.read_f32(ya, 16));
        d.write_u32(cb + wavenet::ctx_len(&b) as u32 - 1, &[16]);
        d.call("_wn_run", &[cb, xa, ya]).unwrap();
        ob.extend(d.read_f32(ya, 16));
    }
    check(&oa, &wa);
    check(&ob, &wb);
}
