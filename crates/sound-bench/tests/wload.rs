//! Run-time weight loading (sound_dsp::wload): a context filled on the DSP by `_wl_load`
//! from the trainer-order flat weights runs bit for bit like the host-built instance.
use sound_bench::sim::{build, Bank, Dsp, Src};
use sound_dsp::wload;
use sound_ref::nam::{Gru, Lstm, Preset, WaveNet};

fn same(a: &[u32], b: &[u32], what: &str) {
    assert!(
        a == b,
        "{what}: outputs differ at {:?}",
        a.iter().zip(b).position(|(x, y)| x != y)
    );
}

/// A run-time context's load map and region table.
struct Runtime<'a> {
    map: &'a wload::WeightMap,
    regions: u32,
}

/// Loads `w` (weights and map in DDR2, as a resource would arrive) into a run-time context
/// and returns (load cycles, map words).
fn load(d: &mut Dsp, rt: &Runtime, w: &[f32]) -> (u64, usize) {
    let map = rt.map;
    let wa = d.alloc(Bank::Ext, w.len());
    d.write_f32(wa, w);
    let ma = d.alloc(Bank::Ext, map.words.len());
    d.write_u32(ma, &map.words);
    let hs = map.hs.map_or(u32::MAX, |h| h as u32);
    let c = d.call("_wl_load", &[ma, rt.regions, wa, hs]).unwrap();
    (c, map.words.len())
}

/// A host-built and a run-time context of the run kernel `func` on blocks of `b` samples
/// (`what` names them in a failure);
/// `cl`: the context word that takes the block length (WaveNet), when there is one.
struct Pair<'a> {
    what: &'a str,
    func: &'a str,
    b: usize,
    cl: Option<u32>,
    host: u32,
    rt: u32,
}

/// Runs both contexts of `p` on the same 4 blocks of `x`; their outputs must match bit for bit.
fn check_pair(d: &mut Dsp, p: &Pair, x: &[f32]) {
    let b = p.b;
    let xa = d.alloc(Bank::B1, b);
    let ya = d.alloc(Bank::B1, b);
    let (mut oh, mut or) = (Vec::new(), Vec::new());
    let run = |d: &mut Dsp, ctx: u32| -> Vec<u32> {
        if let Some(cl) = p.cl {
            d.write_u32(ctx + cl, &[b as u32]);
        }
        d.call(p.func, &[ctx, xa, ya]).unwrap();
        d.read_u32(ya, b)
    };
    for blk in 0..4 {
        d.write_f32(xa, &x[blk * b..(blk + 1) * b]);
        oh.extend(run(d, p.host));
        or.extend(run(d, p.rt));
    }
    same(&oh, &or, p.what);
}

/// The kernel `asm` (file `name`) with the weight loader.
fn with_loader(name: &str, asm: &str) -> sound_bench::sim::Program {
    build(&[Src::Asm(name, asm), Src::Asm("wl.s", &wload::load_asm())])
        .unwrap_or_else(|e| panic!("{}", e))
}

/// A WaveNet preset (gated or not) loaded at run time from weights of seed `seed + 10`.
fn check_wavenet(preset: Preset, seed: u64, gated: bool) {
    let mut cfg = preset.config();
    for a in cfg.arrays.iter_mut() {
        a.gated = gated;
    }
    let a = WaveNet::random(cfg.clone(), seed);
    let b = WaveNet::random(cfg.clone(), seed + 10);
    let k = sound_dsp::wavenet::generate(&a, 16).unwrap();
    let p = with_loader("wn.s", &k.asm);
    let mut d = Dsp::new(&p).unwrap();
    let syms = p.clone();
    let shared = move |n: &str| syms.sym(n);
    let b1 = (d.free(Bank::B1) as usize).saturating_sub(8192) / 2;
    let (n, hs, bld) = wload::wavenet_banks(
        cfg.clone(),
        sound_dsp::wavenet::Placement::block1(16, &shared, b1),
    );
    let map = wload::weight_map(n, hs, &*bld).unwrap();
    let host = sound_dsp::wavenet::instance(
        &mut d,
        &b,
        &sound_dsp::wavenet::Placement::block1(16, &shared, b1),
    );
    let (rt, regions) = wload::instance_runtime(&mut d, &map, &*bld);
    let (cyc, mw) = load(&mut d, &Runtime { map: &map, regions }, &b.weights());
    let cl = sound_dsp::wavenet::ctx_len(&b) as u32 - 1;
    let x = signal(64, 3);
    let pair = Pair {
        what: preset.name(),
        func: "_wn_run",
        b: 16,
        cl: Some(cl),
        host,
        rt,
    };
    check_pair(&mut d, &pair, &x);
    eprintln!(
        "{} gated {gated}: {n} weights, map {mw} words, load {cyc} cycles",
        preset.name()
    );
}

// TRLC-LINKS: REQ-SND-010
#[test]
fn wavenet_weights_loaded_at_run_time() {
    for (preset, seed, gated) in [
        (Preset::Nano, 61u64, false),
        (Preset::Nano, 61, true),
        (Preset::Feather, 62, false),
        (Preset::Feather, 62, true),
    ] {
        check_wavenet(preset, seed, gated);
    }
}

/// An LSTM of `layers` x `h` loaded at run time.
fn check_lstm(layers: usize, h: usize) {
    let m = Lstm::random(sound_ref::nam::LstmShape::mono(layers, h, true), 71);
    let k = sound_dsp::lstm::generate_shared(sound_dsp::lstm::LstmArch::new(layers, h, true), 16)
        .unwrap();
    let p = with_loader("ls.s", &k.asm);
    let mut d = Dsp::new(&p).unwrap();
    let (n, hs, bld) = wload::lstm(sound_dsp::lstm::LstmArch::new(layers, h, true), 16);
    let map = wload::weight_map(n, hs, &*bld).unwrap();
    let host = sound_dsp::lstm::instance(&mut d, &m, 16);
    let (rt, regions) = wload::instance_runtime(&mut d, &map, &*bld);
    let (cyc, mw) = load(&mut d, &Runtime { map: &map, regions }, &m.weights());
    let x = signal(64, 4);
    let pair = Pair {
        what: "lstm",
        func: "_ls_run",
        b: 16,
        cl: None,
        host,
        rt,
    };
    check_pair(&mut d, &pair, &x);
    eprintln!("LSTM {layers}x{h}: {n} weights, map {mw} words, load {cyc} cycles");
}

/// A GRU of `h` loaded at run time.
fn check_gru(h: usize) {
    let m = Gru::random(h, 81, true);
    let k = sound_dsp::gru::generate_shared(h, true, 16).unwrap();
    let p = with_loader("gr.s", &k.asm);
    let mut d = Dsp::new(&p).unwrap();
    let (n, hs, bld) = wload::gru(h, true, 16);
    let map = wload::weight_map(n, hs, &*bld).unwrap();
    let host = sound_dsp::gru::instance(&mut d, &m, 16);
    let (rt, regions) = wload::instance_runtime(&mut d, &map, &*bld);
    let (cyc, mw) = load(&mut d, &Runtime { map: &map, regions }, &m.weights());
    let x = signal(64, 5);
    let pair = Pair {
        what: "gru",
        func: "_gru_run",
        b: 16,
        cl: None,
        host,
        rt,
    };
    check_pair(&mut d, &pair, &x);
    eprintln!("GRU {h}: {n} weights, map {mw} words, load {cyc} cycles");
}

// TRLC-LINKS: REQ-SND-010
#[test]
fn lstm_and_gru_weights_loaded_at_run_time() {
    for (layers, h) in [(1usize, 16usize), (2, 12)] {
        check_lstm(layers, h);
    }
    for h in [8usize, 16] {
        check_gru(h);
    }
}

/// Places a relocatable image as the firmware would: arenas, copy, `_wl_reloc`; returns
/// (context, region table, reloc cycles).
fn place(d: &mut Dsp, img: &wload::Image, sym: &dyn Fn(&str) -> Option<u32>) -> (u32, u32, u64) {
    let banks = [Bank::B1, Bank::B1, Bank::B2, Bank::B3, Bank::Ext];
    let mut bases = vec![0u32; 5];
    for b in 1..5 {
        if !img.init[b].is_empty() {
            bases[b] = d.alloc(banks[b], img.init[b].len());
            d.write_u32(bases[b], &img.init[b]);
        }
    }
    let r: Vec<u32> = img
        .relocs
        .iter()
        .flat_map(|&(p, t)| [p, t as u32])
        .collect();
    let ra = d.alloc(Bank::Ext, r.len().max(1));
    d.write_u32(ra, &r);
    bases.extend(img.syms.iter().map(|n| sym(n).expect("symbol")));
    let ba = d.alloc(Bank::B1, bases.len());
    d.write_u32(ba, &bases);
    let c = d
        .call("_wl_reloc", &[ra, img.relocs.len() as u32, ba])
        .unwrap();
    (
        bases[img.ctx.0 as usize] + img.ctx.1,
        bases[img.regions.0 as usize] + img.regions.1,
        c,
    )
}

/// The gated feather WaveNet from a relocatable image against a host-built instance.
fn feather_image(wl: &str, x: &[f32]) {
    let mut cfg = Preset::Feather.config();
    for a in cfg.arrays.iter_mut() {
        a.gated = true;
    }
    let b = WaveNet::random(cfg.clone(), 92);
    // the shared code only, as the firmware links it, plus one host-built instance to compare
    let k = sound_dsp::wavenet::generate_shared(&cfg, 32).unwrap();
    let p = build(&[Src::Asm("wn.s", &k.asm), Src::Asm("wl.s", wl)])
        .unwrap_or_else(|e| panic!("{}", e));
    let mut d = Dsp::new(&p).unwrap();
    let syms = p.clone();
    let shared = move |n: &str| syms.sym(n);
    let b1 = (d.free(Bank::B1) as usize).saturating_sub(8192) / 2;
    let names = wload::wavenet_symbols(&cfg);
    let marker = wload::symbolic(&names);
    let (n, hs, bld) = wload::wavenet_banks(
        cfg.clone(),
        sound_dsp::wavenet::Placement::block1(32, &marker, b1),
    );
    let map = wload::weight_map(n, hs, &*bld).unwrap();
    let img = wload::instance_image(&map, &*bld, &names);
    let host = sound_dsp::wavenet::instance(
        &mut d,
        &b,
        &sound_dsp::wavenet::Placement::block1(32, &shared, b1),
    );
    let (rt, regions, rc) = place(&mut d, &img, &shared);
    let (lc, _) = load(&mut d, &Runtime { map: &map, regions }, &b.weights());
    let cl = sound_dsp::wavenet::ctx_len(&b) as u32 - 1;
    let pair = Pair {
        what: "feather image",
        func: "_wn_run",
        b: 32,
        cl: Some(cl),
        host,
        rt,
    };
    check_pair(&mut d, &pair, x);
    eprintln!(
        "feather gated image: banks {:?} words, {} relocs ({rc} cycles), load {lc} cycles",
        img.init.iter().map(|v| v.len()).collect::<Vec<_>>(),
        img.relocs.len()
    );
}

/// A GRU of 16 from a relocatable image against a host-built instance; returns the C source.
fn gru_image(wl: &str, x: &[f32]) -> String {
    let m = Gru::random(16, 93, true);
    let k = sound_dsp::gru::generate_shared(16, true, 32).unwrap();
    let p = build(&[Src::Asm("gr.s", &k.asm), Src::Asm("wl.s", wl)])
        .unwrap_or_else(|e| panic!("{}", e));
    let mut d = Dsp::new(&p).unwrap();
    let (n, hs, bld) = wload::gru(16, true, 32);
    let map = wload::weight_map(n, hs, &*bld).unwrap();
    let img = wload::instance_image(&map, &*bld, &[]);
    let host = sound_dsp::gru::instance(&mut d, &m, 32);
    let (rt, regions, _) = place(&mut d, &img, &|_| None);
    load(&mut d, &Runtime { map: &map, regions }, &m.weights());
    let pair = Pair {
        what: "gru image",
        func: "_gru_run",
        b: 32,
        cl: None,
        host,
        rt,
    };
    check_pair(&mut d, &pair, x);
    wload::c_source("nam_gru16", &map, &img)
}

// TRLC-LINKS: REQ-SND-010
#[test]
fn relocatable_images() {
    let wl = wload::load_asm() + &wload::reloc_asm();
    let x = signal(128, 6);
    feather_image(&wl, &x);
    let c = gru_image(&wl, &x);
    // the C source is well formed enough to name every array
    for s in [
        "nam_gru16_map[",
        "nam_gru16_relocs[",
        "NAM_GRU16_CTX_OFFSET",
        "nam_gru16_init_b2[",
    ] {
        assert!(c.contains(s), "{s}");
    }
}

/// The test signal of `n` samples at 48 kHz, level 0.8.
fn signal(n: usize, seed: u64) -> Vec<f32> {
    sound_ref::rng::test_signal(sound_ref::rng::SignalSpec {
        n,
        sr: 48000.0,
        seed,
        amp: 0.8,
    })
}
