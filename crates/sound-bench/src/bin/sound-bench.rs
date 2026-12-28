// ENGMODEL-OWNER-UNIT: FU-SND-BENCH
//! `sound-bench`: measure kernels in the simulated ADSP-21469.
//!
//! ```text
//! sound-bench nam [--block N]...          trainer presets (standard/lite/feather/nano)
//! sound-bench lstm [--block N]...         LSTM sizes
//! sound-bench synth [--block N]...        voice banks (VA, FM, wavetable, sampler)
//! sound-bench ddr2 [--block N]...         the same kernels with their data in DDR2
//! sound-bench patch [--block N]...        the light-amp reference patch end to end
//! sound-bench fx [--block N]...           effect and instrument blocks
//! sound-bench conv [--block N]...         IR convolution (UPOLS, FIR core, FIR accelerator, NUPOLS)
//! sound-bench model FILE.nam [--block N] [--json]
//! sound-bench train-nam OUT.nam [STEPS] [SECONDS] [ARCH] [TARGET]
//!     trains a WaveNet (ARCH nano (default) | feather | lite | standard) on our own amp
//!     (TARGET light (default): the light-amp patch's amp + cab with a guitar pluck sequence;
//!     bass: the tweed-style bass amp with the 4x10-style bass cab and a bass pluck sequence):
//!     test content trained by us (sound_ref::train)
//! sound-bench train-di OUT.nam ARCH TARGET [STEPS]
//!     trains on 60 s of generated DI (sound_ref::di; guitar for light, bass for bass) in
//!     random receptive-field-prefixed segments; reports held-out ESR on a 12 s DI set
//! sound-bench esr MODEL.nam TARGET      held-out ESR on the DI set and the pluck sequence
//! sound-bench nam-render MODEL.nam IN.wav OUT.wav   our runtime's WaveNet on a float WAV
//! sound-bench nam-ref-input OUT.wav guitar|bass   the cross-check clip (sound_bench::namref)
//! sound-bench export-di DIR ARCH TARGET
//!     the training material as float WAV pairs (train: 60 s DI seed 1, val: 12 s DI seed 2,
//!     pluck: the pluck held-out) and init.nam, the CPU trainer's initial model (seed 7), for
//!     the GPU trainer (crates/sound-bench/gpu/train_nam_gpu.py)
//! sound-bench lightamp c                  la_data.c for the light amp block (sound-dsp c/lightamp.c)
//! sound-bench wload ARCH c|asm [--block N] [B1_WORDS [B2_WORDS]] [--sparse]
//!     run-time weight loading for the firmware: `c` the relocatable instance image and
//!     load map as C source, `asm` the shared kernel with _wl_load / _wl_reloc; ARCH:
//!     nano|feather|lite|standard[-gated], lstm-LxH, gru-H. WaveNet histories go to block 1
//!     up to B1_WORDS (default 8192), then block 2 up to B2_WORDS (default 0), then block 3;
//!     --sparse writes the arenas as {offset, value} pairs of their nonzero words
//! ```

use sound_bench::budget::{self, Budget, Run, Voices, WtCache};
use sound_ref::nam::{Arch, Model, Preset, WaveNet};

// TRLC-LINKS: REQ-SND-403, REQ-SND-404
fn print(b: &Budget, json: bool) {
    if json {
        println!("{}", b.to_json());
    } else {
        println!(
            "{:<28} B={:<4} {:>9} cyc/blk {:>8.1} cyc/smp {:>6.1}% DSP  x{:<3} mem {:>6} w  code {:>5}  err {:.1e}  {}",
            b.name,
            b.block,
            b.cycles_per_block,
            b.cycles_per_sample,
            b.pct_dsp_48k,
            b.instances(),
            b.words_internal,
            b.code_words,
            b.rel_err,
            b.note
        );
    }
}

/// A voice-bank measurement.
// TRLC-LINKS: REQ-SND-020
fn voices(voices: usize, block: usize, blocks: usize) -> Voices {
    Voices {
        voices,
        block,
        blocks,
    }
}

/// The command line: positional arguments, block sizes, `--json`.
struct Cx<'a> {
    pos: &'a [String],
    blocks: &'a [usize],
    json: bool,
}

/// A subcommand.
type Cmd = fn(&Cx) -> Result<(), String>;

/// The subcommands by name.
const COMMANDS: [(&str, Cmd); 16] = [
    ("nam", nam_cmd),
    ("lstm", lstm_cmd),
    ("conv", conv_cmd),
    ("synth", synth_cmd),
    ("ddr2", ddr2_cmd),
    ("wload", |cx| {
        wload_cmd(cx.pos, cx.blocks.first().copied().unwrap_or(32))
    }),
    ("train-nam", |cx| train_cmd(cx.pos)),
    ("train-di", |cx| train_di_cmd(cx.pos)),
    ("esr", |cx| esr_cmd(cx.pos)),
    ("export-di", |cx| export_di_cmd(cx.pos)),
    ("nam-render", |cx| nam_render_cmd(cx.pos)),
    ("nam-ref-input", |cx| nam_ref_input_cmd(cx.pos)),
    ("lightamp", lightamp_cmd),
    ("patch", patch_cmd),
    ("fx", fx_cmd),
    ("model", model_cmd),
];

/// Positional arguments and the `--block N` sizes (default 16, 32, 64, 128).
// ENGMODEL-LINKS: DO-SND-BENCH-COMMAND
// TRLC-LINKS: REQ-SND-020, REQ-SND-404
fn parse_args(args: &[String]) -> (Vec<String>, Vec<usize>) {
    let mut blocks: Vec<usize> = Vec::new();
    let mut it = args.iter();
    let mut pos = Vec::new();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--block" => blocks.push(it.next().expect("--block N").parse().expect("number")),
            "--json" | "--sparse" => {}
            _ => pos.push(a.clone()),
        }
    }
    if blocks.is_empty() {
        blocks = vec![16, 32, 64, 128];
    }
    (pos, blocks)
}

// ENGMODEL-LINKS: IF-SND-BENCH-CLI, FLOW-SND-BENCH-MEASURE, DO-SND-BENCH-COMMAND
// TRLC-LINKS: REQ-SND-020
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let json = args.iter().any(|a| a == "--json");
    let (pos, blocks) = parse_args(&args);
    let cx = Cx {
        pos: &pos,
        blocks: &blocks,
        json,
    };
    let cmd = pos.first().map(|s| s.as_str());
    let r = match COMMANDS.iter().find(|(n, _)| Some(*n) == cmd) {
        Some((_, f)) => f(&cx),
        None => Err("usage: sound-bench nam | model FILE [--block N] [--json]".into()),
    };
    if let Err(e) = r {
        eprintln!("sound-bench: {}", e);
        std::process::exit(1);
    }
}

/// Prints a budget, or the error after `err`.
// TRLC-LINKS: REQ-SND-402, REQ-SND-403, REQ-SND-404
fn show(json: bool, r: Result<Budget, String>, err: &str) {
    match r {
        Ok(x) => print(&x, json),
        Err(e) => eprintln!("{}: {}", err, e),
    }
}

/// A preset's configuration with every layer array gated or not.
// TRLC-LINKS: REQ-SND-020
fn gated_config(p: Preset, gated: bool) -> sound_ref::nam::WaveNetCfg {
    let mut cfg = p.config();
    for a in cfg.arrays.iter_mut() {
        a.gated = gated;
    }
    cfg
}

/// The WaveNet budget of `net` at every block size.
// TRLC-LINKS: REQ-SND-020
fn wavenet_each(cx: &Cx, name: &str, net: &WaveNet) {
    for &b in cx.blocks {
        show(
            cx.json,
            budget::wavenet(
                name,
                net,
                Run {
                    block: b,
                    blocks: 3,
                },
            ),
            &format!("{} B={}", name, b),
        );
    }
}

/// `sound-bench nam`: the trainer presets, plain and gated.
// TRLC-LINKS: REQ-SND-020, REQ-SND-002
fn nam_cmd(cx: &Cx) -> Result<(), String> {
    let all = [false, true]
        .into_iter()
        .flat_map(|g| Preset::ALL.into_iter().map(move |p| (g, p)));
    for (gated, p) in all {
        let net = WaveNet::random(gated_config(p, gated), 1);
        let name = format!("wavenet-{}{}", p.name(), if gated { "-gated" } else { "" });
        wavenet_each(cx, &name, &net);
    }
    Ok(())
}

/// `sound-bench lstm`: GRU and LSTM sizes.
// TRLC-LINKS: REQ-SND-020
fn lstm_cmd(cx: &Cx) -> Result<(), String> {
    gru_sizes(cx);
    lstm_sizes(cx);
    Ok(())
}

/// The GRU sizes of `sound-bench lstm`.
// TRLC-LINKS: REQ-SND-020
fn gru_sizes(cx: &Cx) {
    for h in [8usize, 12, 16, 24, 32, 40] {
        let m = sound_ref::nam::Gru::random(h, 3, true);
        for &b in cx.blocks {
            let r = budget::gru(
                &format!("gru-1x{}", h),
                &m,
                Run {
                    block: b,
                    blocks: 2,
                },
            );
            show(cx.json, r, &format!("gru {}", h));
        }
    }
}

/// The LSTM sizes of `sound-bench lstm`.
// TRLC-LINKS: REQ-SND-020
fn lstm_sizes(cx: &Cx) {
    for (layers, h) in [
        (1, 8),
        (1, 12),
        (1, 16),
        (1, 20),
        (1, 24),
        (1, 32),
        (1, 40),
        (2, 16),
    ] {
        let m = sound_ref::nam::Lstm::random(sound_ref::nam::LstmShape::mono(layers, h, true), 2);
        for &b in cx.blocks {
            let r = budget::lstm(
                &format!("lstm-{}x{}", layers, h),
                &m,
                Run {
                    block: b,
                    blocks: 2,
                },
            );
            show(cx.json, r, &format!("lstm {}x{}", layers, h));
        }
    }
}

/// One IR length `n` at block `b`: UPOLS, core FIR, FIR accelerator, NUPOLS (computed from
/// `parts`, and simulated when the best scheme has more than one size).
// TRLC-LINKS: REQ-SND-020, REQ-SND-003
fn conv_case(json: bool, (n, b): (usize, usize), parts: &dyn Fn(usize) -> (f64, f64)) {
    for r in [budget::upols(n, b), budget::fir(n, b)] {
        show(json, r, &format!("conv {} B={}", n, b));
    }
    print(&budget::fir_accel(n, b), json);
    let x = budget::nupols(n, b, parts);
    print(&x, json);
    let (_, scheme) = budget::nupols_scheme(n, b, parts);
    if scheme.len() > 1 {
        let r = budget::nupols_sim(n, b, &scheme);
        show(json, r, &format!("nupols-sim {} B={}", n, b));
    }
}

/// `sound-bench conv`: IR convolution.
// TRLC-LINKS: REQ-SND-020, REQ-SND-003
fn conv_cmd(cx: &Cx) -> Result<(), String> {
    let lens = [512usize, 1024, 2048, 4096, 8192];
    let cache = std::cell::RefCell::new(std::collections::HashMap::new());
    let parts = |p: usize| {
        *cache
            .borrow_mut()
            .entry(p)
            .or_insert_with(|| budget::upols_parts(p).unwrap_or((f64::NAN, f64::NAN)))
    };
    for &b in cx.blocks {
        for &n in &lens {
            conv_case(cx.json, (n, b), &parts);
        }
    }
    Ok(())
}

/// `sound-bench synth`: voice banks.
// TRLC-LINKS: REQ-SND-020
fn synth_cmd(cx: &Cx) -> Result<(), String> {
    for &b in cx.blocks {
        for r in [
            budget::va_bank(16, b, 6),
            budget::fm_bank(16, b, 6),
            budget::fm6_bank(12, b, 6),
            budget::fm6_bank(16, b, 6),
            budget::fm6_bank_alg(voices(16, b, 6), Some(0)),
            budget::fm6_bank_alg(voices(16, b, 6), Some(4)),
            budget::wt_bank(12, b, 6),
            budget::sampler(16, b, 6),
        ] {
            show(cx.json, r, &format!("synth B={}", b));
        }
    }
    Ok(())
}

/// Prints a cached wavetable budget and (as text) its mean cycles per block.
// TRLC-LINKS: REQ-SND-403, REQ-SND-404
fn show_cached(json: bool, r: Result<(Budget, f64), String>, b: usize) {
    let (x, mean) = match r {
        Ok(v) => v,
        Err(e) => {
            eprintln!("ddr2 B={}: {}", b, e);
            return;
        }
    };
    print(&x, json);
    if !json {
        println!("    mean {:.1} cyc/blk", mean);
    }
}

/// `sound-bench ddr2`: the kernels with their data in DDR2.
// TRLC-LINKS: REQ-SND-020
fn ddr2_cmd(cx: &Cx) -> Result<(), String> {
    for &b in cx.blocks {
        for r in [
            budget::sampler_in(voices(16, b, 6), false),
            budget::sampler_in(voices(16, b, 6), true),
            budget::sampler_streamed(16, b, 6),
            budget::sampler_streamed2(16, b, 3000 / b),
            budget::wt_bank_in(voices(12, b, 6), false, 4),
            budget::wt_bank_in(voices(12, b, 6), true, 64),
            budget::fdn_hall(b, 1, false),
            budget::fdn_hall(b, 3, true),
            budget::fdn_hall_streamed(b, 1),
            budget::fdn_hall_streamed(b, 3),
            budget::fdn_hall_streamed2(b, 3),
        ] {
            show(cx.json, r, &format!("ddr2 B={}", b));
        }
        for spread in [false, true] {
            let cache = WtCache {
                slots: 8,
                spread,
                step: 8,
            };
            show_cached(cx.json, budget::wt_bank_cached(voices(12, b, 40), cache), b);
        }
    }
    Ok(())
}

/// `sound-bench lightamp c`: la_data.c.
fn lightamp_cmd(_: &Cx) -> Result<(), String> {
    print!("{}", sound_dsp::blocks::lightamp_data_c(48000.0));
    Ok(())
}

/// Prints the patch budget and (as text) its per-stage cycles.
// TRLC-LINKS: REQ-SND-403, REQ-SND-404
fn show_patch(json: bool, r: Result<(Budget, Vec<(String, f64)>), String>, b: usize) {
    let (x, stages) = match r {
        Ok(v) => v,
        Err(e) => {
            eprintln!("patch B={}: {}", b, e);
            return;
        }
    };
    print(&x, json);
    if json {
        return;
    }
    for (n, c) in stages {
        println!("    {:<20} {:>7.1} cyc/smp", n, c);
    }
}

/// `sound-bench patch`: the light-amp reference patch end to end.
// TRLC-LINKS: REQ-SND-020
fn patch_cmd(cx: &Cx) -> Result<(), String> {
    for &b in cx.blocks {
        show_patch(cx.json, budget::light_amp(b, 40), b);
    }
    Ok(())
}

/// `sound-bench fx`: effect and instrument blocks.
// TRLC-LINKS: REQ-SND-020
fn fx_cmd(cx: &Cx) -> Result<(), String> {
    for &b in cx.blocks {
        for r in budget::fx_all(b) {
            show(cx.json, r, &format!("fx B={}", b));
        }
    }
    Ok(())
}

/// `sound-bench model FILE.nam`.
// TRLC-LINKS: REQ-SND-020, REQ-SND-002
fn model_cmd(cx: &Cx) -> Result<(), String> {
    let f = cx.pos.get(1).expect("model FILE");
    let text = std::fs::read_to_string(f).expect("read model");
    match Model::from_json(&text)?.arch {
        Arch::WaveNet(w) => {
            wavenet_each(cx, f, &w);
            Ok(())
        }
        Arch::Lstm(l) => {
            for &b in cx.blocks {
                let r = budget::lstm(
                    f,
                    &l,
                    Run {
                        block: b,
                        blocks: 2,
                    },
                );
                show(cx.json, r, &format!("{} B={}", f, b));
            }
            Ok(())
        }
        Arch::Linear(_) => Err("Linear models: use the FIR/convolution kernels".to_string()),
    }
}

/// Settings of `sound-bench wload`: what to write (`c` or `asm`), block size, history budgets
/// of blocks 1 and 2, sparse arenas; the C symbol prefix and the loader/relocator assembly.
struct Wload<'a> {
    what: &'a str,
    b: usize,
    b1: usize,
    b2: usize,
    sparse: bool,
    name: String,
    tail: String,
}

impl Wload<'_> {
    /// The instance image and load map of a recurrent model as C source.
    // TRLC-LINKS: REQ-SND-002
    fn print_c(
        &self,
        n: usize,
        hs: Option<usize>,
        bld: &sound_dsp::wload::Build,
    ) -> Result<(), String> {
        use sound_dsp::wload;
        let map = wload::weight_map(n, hs, bld)?;
        print!(
            "{}",
            wload::c_source(&self.name, &map, &wload::instance_image(&map, bld, &[]))
        );
        Ok(())
    }

    /// `lstm-LxH`.
    // TRLC-LINKS: REQ-SND-002
    fn lstm(&self, spec: &str) -> Result<(), String> {
        let (l, h) = spec.split_once('x').ok_or("lstm-LxH")?;
        let (l, h): (usize, usize) = (l.parse().map_err(|_| "L")?, h.parse().map_err(|_| "H")?);
        if self.what == "asm" {
            print!(
                "{}{}",
                sound_dsp::lstm::generate_shared(
                    sound_dsp::lstm::LstmArch::new(l, h, true),
                    self.b
                )?
                .asm,
                self.tail
            );
            return Ok(());
        }
        let (n, hs, bld) =
            sound_dsp::wload::lstm(sound_dsp::lstm::LstmArch::new(l, h, true), self.b);
        self.print_c(n, hs, &*bld)
    }

    /// `gru-H`.
    // TRLC-LINKS: REQ-SND-002
    fn gru(&self, h: &str) -> Result<(), String> {
        let h: usize = h.parse().map_err(|_| "H")?;
        if self.what == "asm" {
            print!(
                "{}{}",
                sound_dsp::gru::generate_shared(h, true, self.b)?.asm,
                self.tail
            );
            return Ok(());
        }
        let (n, hs, bld) = sound_dsp::wload::gru(h, true, self.b);
        self.print_c(n, hs, &*bld)
    }

    /// A WaveNet preset, `-gated` or not.
    // TRLC-LINKS: REQ-SND-002
    fn wavenet(&self, arch: &str) -> Result<(), String> {
        use sound_dsp::wload;
        let (base, gated) = match arch.strip_suffix("-gated") {
            Some(x) => (x, true),
            None => (arch, false),
        };
        let p = Preset::ALL
            .iter()
            .find(|p| p.name() == base)
            .ok_or_else(|| format!("wload: unknown ARCH {arch}"))?;
        let cfg = gated_config(*p, gated);
        if self.what == "asm" {
            print!(
                "{}{}",
                sound_dsp::wavenet::generate_shared(&cfg, self.b)?.asm,
                self.tail
            );
            return Ok(());
        }
        let names = wload::wavenet_symbols(&cfg);
        let marker = wload::symbolic(&names);
        let (n, hs, bld) = wload::wavenet_banks(
            cfg.clone(),
            sound_dsp::wavenet::Placement {
                bmax: self.b,
                shared: &marker,
                block1_words: self.b1,
                block2_words: self.b2,
            },
        );
        let map = wload::weight_map(n, hs, &*bld)?;
        let img = wload::instance_image(&map, &*bld, &names);
        print!("{}", img.c_source(&self.name, &map, self.sparse));
        Ok(())
    }
}

/// `sound-bench wload ARCH c|asm [--block N] [B1_WORDS]`.
// TRLC-LINKS: REQ-SND-002
fn wload_cmd(pos: &[String], b: usize) -> Result<(), String> {
    use sound_dsp::wload;
    let sparse = std::env::args().any(|a| a == "--sparse");
    let b2: usize = pos
        .get(4)
        .map_or(Ok(0), |s| s.parse())
        .map_err(|e| format!("{e}"))?;
    let arch = pos.get(1).ok_or("wload: ARCH")?.as_str();
    let what = pos.get(2).map(|s| s.as_str()).unwrap_or("c");
    let b1: usize = pos
        .get(3)
        .map_or(Ok(8192), |s| s.parse())
        .map_err(|e| format!("{e}"))?;
    let w = Wload {
        what,
        b,
        b1,
        b2,
        sparse,
        name: format!("nam_{}", arch.replace('-', "_")),
        tail: wload::load_asm() + &wload::reloc_asm(),
    };
    if let Some(spec) = arch.strip_prefix("lstm-") {
        return w.lstm(spec);
    }
    if let Some(h) = arch.strip_prefix("gru-") {
        return w.gru(h);
    }
    w.wavenet(arch)
}

/// The preset named `arch`; `cmd` heads the error.
// TRLC-LINKS: REQ-SND-410
fn find_preset(arch: &str, cmd: &str) -> Result<Preset, String> {
    Preset::ALL
        .iter()
        .find(|p| p.name() == arch)
        .copied()
        .ok_or_else(|| format!("{cmd}: unknown ARCH {arch}"))
}

/// Writes `m` as a NAM 0.5.4 model file.
// TRLC-LINKS: REQ-SND-410
fn write_model(out: &str, m: &WaveNet) -> Result<(), String> {
    let model = Model {
        version: "0.5.4".into(),
        sample_rate: Some(48000.0),
        arch: Arch::WaveNet(m.clone()),
    };
    std::fs::write(out, model.to_json()).map_err(|e| format!("{out}: {e}"))
}

/// Training material: (input, target output, held-out input, held-out output).
type Material = (Vec<f32>, Vec<f32>, Vec<f32>, Vec<f32>);

/// Pluck-sequence training material for `target` (`n` samples) and its held-out half.
// TRLC-LINKS: REQ-SND-410
fn pluck_material(target: &str, n: usize, fs: f32) -> Result<Material, String> {
    Ok(match target {
        "light" => {
            let x = sound_ref::patch::pluck_sequence(sound_ref::rng::SignalSpec {
                n,
                sr: fs,
                seed: 1,
                amp: 0.8,
            });
            let t = sound_ref::patch::LightAmp::new(fs, 32).amp_cab(&x);
            let xv = sound_ref::patch::pluck_sequence(sound_ref::rng::SignalSpec {
                n: n / 2,
                sr: fs,
                seed: 2,
                amp: 0.8,
            });
            let tv = sound_ref::patch::LightAmp::new(fs, 32).amp_cab(&xv);
            (x, t, xv, tv)
        }
        "bass" => {
            let x = sound_ref::patch::bass_pluck_sequence(sound_ref::rng::SignalSpec {
                n,
                sr: fs,
                seed: 1,
                amp: 0.8,
            });
            let t = sound_ref::patch::BassAmp::new(fs, 32).process(&x);
            let xv = sound_ref::patch::bass_pluck_sequence(sound_ref::rng::SignalSpec {
                n: n / 2,
                sr: fs,
                seed: 2,
                amp: 0.8,
            });
            let tv = sound_ref::patch::BassAmp::new(fs, 32).process(&xv);
            (x, t, xv, tv)
        }
        _ => return Err(format!("train-nam: unknown TARGET {target}")),
    })
}

/// `sound-bench train-nam OUT.nam [STEPS] [SECONDS] [ARCH] [TARGET]`.
// ENGMODEL-LINKS: FLOW-SND-BENCH-TRAIN, DO-SND-NAM-MODEL
// TRLC-LINKS: REQ-SND-410
fn train_cmd(pos: &[String]) -> Result<(), String> {
    let out = pos.get(1).ok_or("train-nam: OUT.nam")?;
    let steps: usize = pos
        .get(2)
        .map_or(Ok(800), |s| s.parse())
        .map_err(|e| format!("{e}"))?;
    let secs: f32 = pos
        .get(3)
        .map_or(Ok(1.5), |s| s.parse())
        .map_err(|e| format!("{e}"))?;
    let arch = pos.get(4).map_or("nano", |s| s.as_str());
    let preset = find_preset(arch, "train-nam")?;
    let fs = 48000.0f32;
    let n = (secs * fs) as usize;
    let target = pos.get(5).map_or("light", |s| s.as_str());
    let (x, t, xv, tv) = pluck_material(target, n, fs)?;
    let esr = |m: &WaveNet| -> f64 {
        let y = m.process(&mut m.state(), &xv, false);
        y.iter()
            .zip(&tv)
            .map(|(a, b)| ((a - b) as f64).powi(2))
            .sum::<f64>()
            / tv.iter().map(|b| (*b as f64).powi(2)).sum::<f64>()
    };
    let t0 = std::time::Instant::now();
    let opts = sound_ref::train::TrainOpts {
        cfg: preset.config(),
        steps,
        lr: 3e-3,
        seed: 7,
    };
    let data = sound_ref::train::Pair { x: &x, target: &t };
    let (m, loss) = sound_ref::train::train_wavenet_report(&opts, data, &mut |k, l, m| {
        if k % 50 == 0 {
            eprintln!(
                "step {k}: train ESR {l:.4}, held-out ESR {:.4} ({:.0?})",
                esr(m),
                t0.elapsed()
            );
        }
    });
    write_model(out, &m)?;
    println!(
        "{out}: {arch} WaveNet ({target}), {} weights, train ESR {loss:.4}, held-out ESR {:.4}",
        m.weights().len(),
        esr(&m)
    );
    Ok(())
}

/// An amp as a function from DI to output.
type AmpFn = Box<dyn Fn(&[f32]) -> Vec<f32>>;

/// The amp a TARGET name stands for, and the instrument it is played with.
// TRLC-LINKS: REQ-SND-410, REQ-SND-411
fn target_amp(target: &str) -> Result<(sound_ref::di::Instrument, AmpFn), String> {
    use sound_ref::di::Instrument;
    let fs = 48000.0f32;
    Ok(match target {
        "light" => (
            Instrument::Guitar,
            Box::new(move |x: &[f32]| sound_ref::patch::LightAmp::new(fs, 32).amp_cab(x)),
        ),
        "bass" => (
            Instrument::Bass,
            Box::new(move |x: &[f32]| sound_ref::patch::BassAmp::new(fs, 32).process(x)),
        ),
        "clean" => (
            Instrument::Guitar,
            Box::new(move |x: &[f32]| sound_ref::patch::CleanAmp::new(fs, 32).process(x)),
        ),
        "highgain" => (
            Instrument::Guitar,
            Box::new(move |x: &[f32]| sound_ref::patch::HighGainAmp::new(fs, 32).process(x)),
        ),
        _ => return Err(format!("unknown TARGET {target}")),
    })
}

// TRLC-LINKS: REQ-SND-411
fn esr_of(m: &WaveNet, x: &[f32], t: &[f32]) -> f64 {
    let y = m.process(&mut m.warm_state(false), x, false);
    y.iter()
        .zip(t)
        .map(|(a, b)| ((a - b) as f64).powi(2))
        .sum::<f64>()
        / t.iter().map(|b| (*b as f64).powi(2)).sum::<f64>()
}

/// Held-out ESRs of `m` for `target`: (12 s generated DI, seed 2; the old pluck held-out).
// TRLC-LINKS: REQ-SND-411
fn held_out(m: &WaveNet, target: &str) -> Result<(f64, f64), String> {
    let (inst, amp) = target_amp(target)?;
    let xd = sound_ref::di::performance(inst, 12.0, 2);
    let td = amp(&xd);
    let xp = match inst {
        sound_ref::di::Instrument::Guitar => {
            sound_ref::patch::pluck_sequence(sound_ref::rng::SignalSpec {
                n: 36000,
                sr: 48000.0,
                seed: 2,
                amp: 0.8,
            })
        }
        sound_ref::di::Instrument::Bass => {
            sound_ref::patch::bass_pluck_sequence(sound_ref::rng::SignalSpec {
                n: 36000,
                sr: 48000.0,
                seed: 2,
                amp: 0.8,
            })
        }
    };
    let tp = amp(&xp);
    Ok((esr_of(m, &xd, &td), esr_of(m, &xp, &tp)))
}

// TRLC-LINKS: REQ-SND-002
fn load_wavenet(path: &str) -> Result<WaveNet, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    match Model::from_json(&text)?.arch {
        Arch::WaveNet(w) => Ok(w),
        _ => Err(format!("{path}: not a WaveNet")),
    }
}

/// `sound-bench esr MODEL.nam TARGET`.
// ENGMODEL-LINKS: FLOW-SND-BENCH-TRAIN, DO-SND-BENCH-ESR
// TRLC-LINKS: REQ-SND-411
fn esr_cmd(pos: &[String]) -> Result<(), String> {
    let m = load_wavenet(pos.get(1).ok_or("esr: MODEL.nam")?)?;
    let (d, p) = held_out(&m, pos.get(2).ok_or("esr: TARGET")?)?;
    println!("held-out ESR: DI set {d:.4}, pluck sequence {p:.4}");
    Ok(())
}

/// `sound-bench train-di OUT.nam ARCH TARGET [STEPS]`.
// TRLC-LINKS: REQ-SND-410
fn train_di_cmd(pos: &[String]) -> Result<(), String> {
    let out = pos.get(1).ok_or("train-di: OUT.nam")?;
    let arch = pos.get(2).ok_or("train-di: ARCH")?;
    let target = pos.get(3).ok_or("train-di: TARGET")?.clone();
    let steps: usize = pos
        .get(4)
        .map_or(Ok(1500), |s| s.parse())
        .map_err(|e| format!("{e}"))?;
    let preset = find_preset(arch, "train-di")?;
    let (inst, amp) = target_amp(&target)?;
    let x = sound_ref::di::performance(inst, 60.0, 1);
    let t = amp(&x);
    let t0 = std::time::Instant::now();
    let tg = target.clone();
    let opts = sound_ref::train::TrainOpts {
        cfg: preset.config(),
        steps,
        lr: 3e-3,
        seed: 7,
    };
    let set = sound_ref::train::Segments {
        data: sound_ref::train::Pair { x: &x, target: &t },
        seg: 8192,
        batch: 16,
        threads: 3,
    };
    let (m, loss) = sound_ref::train::train_wavenet_batched(&opts, set, &mut |k, l, m| {
        if k % 250 == 0 {
            let (d, p) = held_out(m, &tg).unwrap_or((f64::NAN, f64::NAN));
            eprintln!(
                "step {k}: batch ESR {l:.4}, held-out DI {d:.4}, pluck {p:.4} ({:.0?})",
                t0.elapsed()
            );
        }
    });
    write_model(out, &m)?;
    let (d, p) = held_out(&m, &target)?;
    println!(
        "{out}: {arch} WaveNet ({target}, DI set), {} weights, last batch ESR {loss:.4}, held-out DI {d:.4}, pluck {p:.4}",
        m.weights().len()
    );
    Ok(())
}

/// Mono 32-bit float WAV at 48 kHz.
// TRLC-LINKS: REQ-SND-410
fn write_f32_wav(path: &std::path::Path, x: &[f32]) -> Result<(), String> {
    let n = x.len() as u32;
    let mut b = Vec::with_capacity(44 + 4 * x.len());
    b.extend_from_slice(b"RIFF");
    b.extend_from_slice(&(36 + n * 4).to_le_bytes());
    b.extend_from_slice(b"WAVEfmt ");
    b.extend_from_slice(&16u32.to_le_bytes());
    b.extend_from_slice(&3u16.to_le_bytes()); // IEEE float
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&48000u32.to_le_bytes());
    b.extend_from_slice(&(48000u32 * 4).to_le_bytes());
    b.extend_from_slice(&4u16.to_le_bytes());
    b.extend_from_slice(&32u16.to_le_bytes());
    b.extend_from_slice(b"data");
    b.extend_from_slice(&(n * 4).to_le_bytes());
    for v in x {
        b.extend_from_slice(&v.to_le_bytes());
    }
    std::fs::write(path, b).map_err(|e| format!("{}: {e}", path.display()))
}

/// `sound-bench export-di DIR ARCH TARGET`.
// ENGMODEL-LINKS: IF-SND-BENCH-TRAINING-SET, DO-SND-BENCH-TRAINING-SET, FLOW-SND-BENCH-TRAIN
// TRLC-LINKS: REQ-SND-410
fn export_di_cmd(pos: &[String]) -> Result<(), String> {
    let dir = std::path::PathBuf::from(pos.get(1).ok_or("export-di: DIR")?);
    let arch = pos.get(2).ok_or("export-di: ARCH")?;
    let target = pos.get(3).ok_or("export-di: TARGET")?;
    let preset = find_preset(arch, "export-di")?;
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let (inst, amp) = target_amp(target)?;
    let xp = match inst {
        sound_ref::di::Instrument::Guitar => {
            sound_ref::patch::pluck_sequence(sound_ref::rng::SignalSpec {
                n: 36000,
                sr: 48000.0,
                seed: 2,
                amp: 0.8,
            })
        }
        sound_ref::di::Instrument::Bass => {
            sound_ref::patch::bass_pluck_sequence(sound_ref::rng::SignalSpec {
                n: 36000,
                sr: 48000.0,
                seed: 2,
                amp: 0.8,
            })
        }
    };
    for (name, x) in [
        ("train", sound_ref::di::performance(inst, 60.0, 1)),
        ("val", sound_ref::di::performance(inst, 12.0, 2)),
        ("pluck", xp),
    ] {
        let y = amp(&x);
        write_f32_wav(&dir.join(format!("{name}_x.wav")), &x)?;
        write_f32_wav(&dir.join(format!("{name}_y.wav")), &y)?;
    }
    let model = Model {
        version: "0.5.4".into(),
        sample_rate: Some(48000.0),
        arch: Arch::WaveNet(WaveNet::random(preset.config(), 7)),
    };
    std::fs::write(dir.join("init.nam"), model.to_json()).map_err(|e| format!("init.nam: {e}"))?;
    println!(
        "{}: train/val/pluck WAV pairs ({target}), init.nam ({arch})",
        dir.display()
    );
    Ok(())
}

/// `sound-bench nam-render MODEL.nam IN.wav OUT.wav` (mono float WAVs as export-di writes).
// TRLC-LINKS: REQ-SND-001, REQ-SND-002
fn nam_render_cmd(pos: &[String]) -> Result<(), String> {
    let m = load_wavenet(pos.get(1).ok_or("nam-render: MODEL.nam")?)?;
    let inp = pos.get(2).ok_or("nam-render: IN.wav")?;
    let b = std::fs::read(inp).map_err(|e| format!("{inp}: {e}"))?;
    let x: Vec<f32> = b
        .get(44..)
        .ok_or("nam-render: short WAV")?
        .chunks_exact(4)
        .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
        .collect();
    let y = m.process(&mut m.warm_state(false), &x, false);
    write_f32_wav(
        std::path::Path::new(pos.get(3).ok_or("nam-render: OUT.wav")?),
        &y,
    )
}

/// `sound-bench nam-ref-input OUT.wav guitar|bass`.
// TRLC-LINKS: REQ-SND-002
fn nam_ref_input_cmd(pos: &[String]) -> Result<(), String> {
    let out = pos.get(1).ok_or("nam-ref-input: OUT.wav")?;
    let inst = match pos.get(2).map(|s| s.as_str()) {
        Some("bass") => sound_ref::di::Instrument::Bass,
        _ => sound_ref::di::Instrument::Guitar,
    };
    write_f32_wav(std::path::Path::new(out), &sound_bench::namref::input(inst))
}
