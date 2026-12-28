//! A sampler voice playing a sample much longer than one loop pass, against the reference,
//! for every placement of the data (internal, DDR2 core reads, EP DMA windows waited for and
//! prefetched). Guards the loop-wrap subroutine call in sampler.s: a CALL among the last three
//! instructions of a DO loop needs RTS (LR) (PGR 4-74); the kernel now calls it earlier.
use sound_bench::sim::{build, max_err, Bank, Dsp, Src};
use sound_ref::fx::{SampleVoice, Sampler};

fn bank() -> Sampler {
    let mut s = Sampler::demo(2, 48000.0);
    // a 9000-sample region looping over its last 160 samples, at a non-integer rate:
    // dozens of wraps per test, wraps landing anywhere in the block
    s.v = vec![
        SampleVoice {
            pos: 3.0,
            rate: 1.37,
            base: 0,
            end: 5000.0,
            loop_len: 160.0,
            gl: 0.7,
            gr: 0.4,
            active: true,
        },
        SampleVoice {
            pos: 10.5,
            rate: 0.83,
            base: 100,
            end: 4000.0,
            loop_len: 200.0,
            gl: 0.3,
            gr: 0.9,
            active: true,
        },
    ];
    s
}

/// A test configuration: data placement `mode`, `blocks` blocks of `b` samples.
struct Run<'a> {
    mode: &'a str,
    blocks: usize,
    b: usize,
}

/// The kernel sources of `mode` and, for the EP DMA modes, the fetch entry point.
fn sources(mode: &str) -> (Vec<(&'static str, String)>, Option<&'static str>) {
    match mode {
        "internal" | "ddr2" => (
            vec![("sampler.s", sound_dsp::blocks::source("sampler"))],
            None,
        ),
        "stream" => (
            vec![
                ("ss.s", sound_dsp::blocks::sampler_stream_source()),
                ("sf.s", sound_dsp::blocks::source("samplerfetch")),
            ],
            Some("_sampler_fetch"),
        ),
        _ => (
            vec![
                ("ss.s", sound_dsp::blocks::sampler_stream_source()),
                ("sf.s", sound_dsp::blocks::source("samplerfetch2")),
            ],
            Some("_sampler_fetch2"),
        ),
    }
}

/// The sampler state (and fetch context) for the configuration's data placement.
fn state(d: &mut Dsp, sm: &Sampler, cfg: &Run) -> (u32, u32) {
    match cfg.mode {
        "internal" => (sound_dsp::blocks::sampler_in(d, sm, false), 0),
        "ddr2" => (sound_dsp::blocks::sampler_in(d, sm, true), 0),
        "stream" => sound_dsp::blocks::sampler_streamed(d, sm, cfg.b),
        _ => sound_dsp::blocks::sampler_streamed2(d, sm, cfg.b),
    }
}

fn run(cfg: &Run) -> (Vec<f32>, Vec<f32>) {
    let (blocks, b) = (cfg.blocks, cfg.b);
    let sm = bank();
    let (srcs, fetch) = sources(cfg.mode);
    let src: Vec<Src> = srcs.iter().map(|(n, t)| Src::Asm(n, t)).collect();
    let p = build(&src).unwrap_or_else(|e| panic!("{}", e));
    let mut d = Dsp::new(&p).unwrap();
    let (s, ctx) = state(&mut d, &sm, cfg);
    let kernel = if fetch.is_some() {
        "_sampler_stream"
    } else {
        "_sampler_bank"
    };
    let ol = d.alloc(Bank::B1, b);
    let or = d.alloc(Bank::B1, b);
    let mut r = sm.clone();
    let (mut got, mut want) = (Vec::new(), Vec::new());
    for _ in 0..blocks {
        if let Some(f) = fetch {
            d.call(f, &[ctx]).unwrap();
        }
        d.call(kernel, &[s, 0, ol, or, b as u32]).unwrap();
        got.extend(d.read_f32(ol, b));
        got.extend(d.read_f32(or, b));
        let (l, rr) = r.block(b);
        want.extend(l);
        want.extend(rr);
    }
    (got, want)
}

// TRLC-LINKS: REQ-SND-010
#[test]
fn sampler_many_loop_passes_match_reference() {
    // 150 blocks of 32 at rate 1.37 over a 160-sample loop: about 40 wraps of voice 0
    for mode in ["internal", "ddr2", "stream", "stream2"] {
        let (got, want) = run(&Run {
            mode,
            blocks: 150,
            b: 32,
        });
        let (e, m) = max_err(&got, &want);
        assert!(e / m.max(1e-9) == 0.0, "{mode}: err {}", e / m);
    }
}
