//! The self-trained nano model (models/light-amp-nano.nam, `sound-bench train-nam`: a nano
//! WaveNet trained by us on the light-amp patch's amp + cab, driven by a generated pluck
//! sequence) rendered on the DSP the way the firmware runs it: shared WaveNet code, a
//! relocatable instance image placed in the firmware's free memory (histories split over
//! blocks 1 and 2), _wl_reloc, _wl_load from the .nam weights, _wn_run per block.
use sound_bench::sim::{build, Bank, Dsp, Program, Src};
use sound_dsp::wload;
use sound_ref::nam::{Arch, Model, WaveNet};

/// The model (provenance: models/README.md).
const NAM: &str = include_str!("../models/light-amp-nano.nam");

fn esr(y: &[f32], t: &[f32]) -> f64 {
    y.iter()
        .zip(t)
        .map(|(a, b)| ((a - b) as f64).powi(2))
        .sum::<f64>()
        / t.iter().map(|b| (*b as f64).powi(2)).sum::<f64>()
}

/// Block size of the rendering.
const B: usize = 32;

/// Places the relocatable image as the firmware does (arenas, copy, `_wl_reloc`); returns the
/// arena and symbol bases.
fn place(d: &mut Dsp, img: &wload::Image, shared: &dyn Fn(&str) -> Option<u32>) -> Vec<u32> {
    let banks = [Bank::B1, Bank::B1, Bank::B2, Bank::B3, Bank::Ext];
    let mut bases = vec![0u32; 5];
    for k in 1..5 {
        if !img.init[k].is_empty() {
            bases[k] = d.alloc(banks[k], img.init[k].len());
            d.write_u32(bases[k], &img.init[k]);
        }
    }
    bases.extend(img.syms.iter().map(|s| shared(s).unwrap()));
    let r: Vec<u32> = img
        .relocs
        .iter()
        .flat_map(|&(p, t)| [p, t as u32])
        .collect();
    let ra = d.alloc(Bank::Ext, r.len());
    d.write_u32(ra, &r);
    let ba = d.alloc(Bank::B1, bases.len());
    d.write_u32(ba, &bases);
    d.call("_wl_reloc", &[ra, img.relocs.len() as u32, ba])
        .unwrap();
    bases
}

/// The trained model's shared code image and the input clip.
struct Renderer<'a> {
    p: &'a Program,
    net: &'a WaveNet,
    x: &'a [f32],
}

/// One rendering: output, worst block cycles, words per arena.
struct Rendered {
    y: Vec<f32>,
    cyc: u64,
    banks: Vec<usize>,
}

impl Renderer<'_> {
    /// Renders the clip with the histories budgeted `b1` words in block 1, `b2` in block 2.
    fn render(&self, b1: usize, b2: usize) -> Rendered {
        let (net, b) = (self.net, B);
        let cfg = net.cfg.clone();
        let syms = self.p.clone();
        let shared = move |n: &str| syms.sym(n);
        let names = wload::wavenet_symbols(&cfg);
        let marker = wload::symbolic(&names);
        let (n, hs, bld) = wload::wavenet_banks(
            cfg.clone(),
            sound_dsp::wavenet::Placement {
                bmax: b,
                shared: &marker,
                block1_words: b1,
                block2_words: b2,
            },
        );
        let map = wload::weight_map(n, hs, &*bld).unwrap();
        let img = wload::instance_image(&map, &*bld, &names);
        let mut d = Dsp::new(self.p).unwrap();
        let bases = place(&mut d, &img, &shared);
        let ctx = bases[img.ctx.0 as usize] + img.ctx.1;
        let regions = bases[img.regions.0 as usize] + img.regions.1;
        let w = net.weights();
        let wa = d.alloc(Bank::Ext, w.len());
        d.write_f32(wa, &w);
        let ma = d.alloc(Bank::Ext, map.words.len());
        d.write_u32(ma, &map.words);
        d.call("_wl_load", &[ma, regions, wa, hs.unwrap() as u32])
            .unwrap();
        let fo = ctx + (img.ctx_words - 1) as u32;
        let xa = d.alloc(Bank::B1, b);
        let ya = d.alloc(Bank::B1, b);
        let (mut y, mut cyc) = (Vec::new(), 0u64);
        for c in self.x.chunks(b) {
            d.write_f32(xa, c);
            d.write_u32(fo, &[b as u32]);
            cyc = cyc.max(d.call("_wn_run", &[ctx, xa, ya]).unwrap());
            y.extend(d.read_f32(ya, b));
        }
        Rendered {
            y,
            cyc,
            banks: img.init.iter().map(|v| v.len()).collect(),
        }
    }
}

// TRLC-LINKS: REQ-SND-010
#[test]
fn trained_nano_rendered_from_a_runtime_image() {
    let Arch::WaveNet(net) = Model::from_json(NAM).unwrap().arch else {
        panic!("not a WaveNet")
    };
    let b = B;
    let k = sound_dsp::wavenet::generate_shared(&net.cfg, b).unwrap();
    let wl = wload::load_asm() + &wload::reloc_asm();
    let p = build(&[Src::Asm("wn.s", &k.asm), Src::Asm("wl.s", &wl)])
        .unwrap_or_else(|e| panic!("{}", e));
    let fs = 48000.0;
    let x = sound_ref::patch::pluck_sequence(sound_ref::rng::SignalSpec {
        n: 48000,
        sr: fs,
        seed: 4,
        amp: 0.8,
    });
    let target = sound_ref::patch::LightAmp::new(fs, 32).amp_cab(&x);
    let want = net.process(&mut net.state(), &x, true);
    let rd = Renderer {
        p: &p,
        net: &net,
        x: &x,
    };
    let mut cycles = Vec::new();
    // (block-1 budget, block-2 budget): all in block 1 / split as the firmware's free memory
    for (b1, b2) in [(16384usize, 0usize), (4096, 12288)] {
        let Rendered { y, cyc, banks } = rd.render(b1, b2);
        let (e, m) = sound_bench::sim::max_err(&y, &want);
        eprintln!(
            "trained nano, histories b1 {b1} / b2 {b2}: banks {:?} words, {:.1} cyc/sample ({:.2}% DSP), vs reference {:e}, ESR vs the light amp {:.4}",
            banks,
            cyc as f64 / b as f64,
            100.0 * cyc as f64 / b as f64 * 48000.0 / 450e6,
            e / m,
            esr(&y, &target)
        );
        assert!(e / m < 1e-4, "err {}", e / m);
        assert!(esr(&y, &target) < 0.1);
        cycles.push(cyc);
    }
}
