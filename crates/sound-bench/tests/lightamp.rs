//! The light amp block in C (sound-dsp c/lightamp.c, la_data.c generated) on the SHARC
//! kernels, against sound_ref::patch::LightAmpSection. Needs the `cc` feature.
#![cfg(feature = "cc")]
use sound_bench::sim::{build, max_err, Bank, Dsp, Src};
use sound_ref::patch::{presets, LightAmpParams, LightAmpSection};

fn program() -> sound_bench::sim::Program {
    let data = sound_dsp::blocks::lightamp_data_c(48000.0);
    let la = include_str!("../../sound-dsp/c/lightamp.c");
    build(&[
        Src::C("lightamp.c", la),
        Src::C("la_data.c", &data),
        Src::C("rt.c", libsharc_rt::RT_C),
        Src::C("softdouble.c", libsharc_rt::SOFTDOUBLE_C),
        Src::Asm("gate.s", &sound_dsp::blocks::source("gate")),
        Src::Asm("tube.s", &sound_dsp::blocks::source("tube")),
        Src::Asm("iir3.s", &sound_dsp::blocks::source("iir3")),
    ])
    .unwrap_or_else(|e| panic!("{}", e))
}

/// Every (model, bass, mid, treble) of the tone-stack test grid.
fn designs(grid: &[f32]) -> Vec<(u32, f32, f32, f32)> {
    (0..3u32)
        .flat_map(|model| {
            grid.iter().flat_map(move |&b| {
                grid.iter().flat_map(move |&m| {
                    [0.0f32, 0.65, 1.0]
                        .into_iter()
                        .map(move |t| (model, b, m, t))
                })
            })
        })
        .collect()
}

/// `_la_set` designs the tone stack for `prm` (state at `st`, parameters at `pa`) bit for bit
/// as sound_ref does; returns its cycles.
fn check_design(d: &mut Dsp, (st, pa): (u32, u32), prm: &LightAmpParams) -> u64 {
    d.write_f32(pa, &prm.to_vec());
    let cyc = d.call("_la_set", &[st, pa]).unwrap();
    let got = d.read_u32(st + 71, 7);
    let (model, b, m, t) = (prm.model, prm.bass, prm.mid, prm.treble);
    let parts = [
        sound_ref::port::STACK_TWEED,
        sound_ref::port::STACK_HIGH_GAIN,
        sound_ref::port::STACK_CLEAN,
    ][model as usize];
    let w = sound_ref::port::tonestack_dsp(&parts, (b, m, t).into(), 48000.0);
    let want: Vec<u32> = w.b.iter().chain(w.a.iter()).map(|v| v.to_bits()).collect();
    assert_eq!(got, want, "model {model} knobs {b} {m} {t}");
    cyc
}

// TRLC-LINKS: REQ-SND-010
#[test]
fn tone_stack_design_bit_exact() {
    let p = program();
    let mut d = Dsp::new(&p).unwrap();
    let st = d.alloc(Bank::B1, 82);
    let pa = d.alloc(Bank::B1, 8);
    d.call("_la_init", &[st, p.sym("_la_12ax7").unwrap()])
        .unwrap();
    let grid = [0.0f32, 0.3, 0.5, 0.8, 1.0];
    let mut n = 0;
    let mut cyc = 0;
    for (model, b, m, t) in designs(&grid) {
        let prm = LightAmpParams {
            gate_db: -40.0,
            pre1: 2.0,
            pre2: 1.0,
            model,
            bass: b,
            mid: m,
            treble: t,
            power: 0.6,
        };
        cyc = check_design(&mut d, (st, pa), &prm).max(cyc);
        n += 1;
    }
    eprintln!("la_set: {n} designs bit-exact, at most {cyc} cycles each");
}

// TRLC-LINKS: REQ-SND-010
#[test]
fn presets_match_reference() {
    let p = program();
    let fs = 48000.0;
    let x = sound_ref::patch::pluck_sequence(sound_ref::rng::SignalSpec {
        n: 4800,
        sr: fs,
        seed: 3,
        amp: 0.8,
    });
    for (name, prm, _) in presets() {
        let mut d = Dsp::new(&p).unwrap();
        let st = d.alloc(Bank::B1, 82);
        let pa = d.alloc(Bank::B1, 8);
        d.call("_la_init", &[st, p.sym("_la_12ax7").unwrap()])
            .unwrap();
        d.write_f32(pa, &prm.to_vec());
        d.call("_la_set", &[st, pa]).unwrap();
        let buf = d.alloc(Bank::B1, 32);
        let mut got = Vec::new();
        let mut cyc = 0;
        for c in x.chunks(32) {
            d.write_f32(buf, c);
            cyc = cyc.max(d.call("_la_process", &[st, buf, buf, 32]).unwrap());
            got.extend(d.read_f32(buf, 32));
        }
        let want = LightAmpSection::new(&prm, fs).process(&x);
        let (e, m) = max_err(&got, &want);
        eprintln!(
            "{name}: {:.1} cyc/sample, err {:e}",
            cyc as f64 / 32.0,
            e / m
        );
        assert!(e / m < 1e-4, "{name}: err {}", e / m);
    }
}
