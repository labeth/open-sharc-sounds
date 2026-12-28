// ENGMODEL-OWNER-UNIT: FU-SND-BENCH
//! Effect and instrument blocks in the simulator against sound-ref.

// TRLC-LINKS: REQ-SND-010
#[test]
fn fx_blocks_match_reference() {
    for r in sound_bench::budget::fx_all(16) {
        let b = match r {
            Err(e) if e.contains("skipped") => continue,
            r => r.unwrap_or_else(|e| panic!("{}", e)),
        };
        eprintln!(
            "{} {:.1} cyc/sample err {:e}",
            b.name, b.cycles_per_sample, b.rel_err
        );
        assert!(b.rel_err < 1e-4, "{}: rel err {}", b.name, b.rel_err);
    }
}

/// Two plates with different settings on one code copy.
// TRLC-LINKS: REQ-SND-010
#[test]
fn plate_shared_instances() {
    use sound_bench::sim::{build, max_err, Bank, Dsp, Src};
    use sound_ref::fx::{Block, Plate};
    // two full-rate plates (36K words each) do not fit internal memory: half-size lines
    let (mut p1, mut p2) = (Plate::new(24000.0), Plate::new(24000.0));
    p2.decay = 0.7;
    p2.damp = 0.1;
    let k = sound_dsp::plate::generate_shared(&p1);
    let prog = build(&[Src::Asm("pl.s", &k.asm)]).unwrap_or_else(|e| panic!("{}", e));
    let mut d = Dsp::new(&prog).unwrap();
    let c1 = sound_dsp::plate::instance(&mut d, &p1);
    let c2 = sound_dsp::plate::instance(&mut d, &p2);
    let x = sound_ref::rng::test_signal(sound_ref::rng::SignalSpec {
        n: 32 * 200,
        sr: 48000.0,
        seed: 3,
        amp: 0.8,
    });
    let (w1, w2) = (p1.process(&x), p2.process(&x));
    let xa = d.alloc(Bank::B1, 32);
    let ya = d.alloc(Bank::B1, 32);
    let (mut o1, mut o2) = (Vec::new(), Vec::new());
    for blk in 0..200 {
        d.write_f32(xa, &x[blk * 32..(blk + 1) * 32]);
        d.call("_plate_run", &[c1, xa, ya, 32]).unwrap();
        o1.extend(d.read_f32(ya, 32));
        d.call("_plate_run", &[c2, xa, ya, 32]).unwrap();
        o2.extend(d.read_f32(ya, 32));
    }
    assert_eq!(max_err(&o1, &w1).0, 0.0);
    assert_eq!(max_err(&o2, &w2).0, 0.0);
}

/// The light-amp patch end to end against the reference chain.
// TRLC-LINKS: REQ-SND-010
#[test]
fn light_amp_patch() {
    let (b, stages) = sound_bench::budget::light_amp(32, 30).unwrap_or_else(|e| panic!("{}", e));
    eprintln!(
        "{} {:.1} cyc/sample {:.2}% err {:e} {:?}",
        b.name, b.cycles_per_sample, b.pct_dsp_48k, b.rel_err, stages
    );
    assert!(b.rel_err < 1e-4, "err {}", b.rel_err);
}

/// Hall FDN with DDR2 lines streamed through EP DMA.
// TRLC-LINKS: REQ-SND-010
#[test]
fn fdn_hall_epdma() {
    let b = sound_bench::budget::fdn_hall_streamed(32, 1).unwrap_or_else(|e| panic!("{}", e));
    eprintln!(
        "{} {:.1} cyc/sample {:.2}% err {:e} {}",
        b.name, b.cycles_per_sample, b.pct_dsp_48k, b.rel_err, b.note
    );
    assert!(b.rel_err < 1e-5, "err {}", b.rel_err);
}

/// Hall FDN with DDR2 lines, overlapped EP DMA streaming.
// TRLC-LINKS: REQ-SND-010
#[test]
fn fdn_hall_epdma_overlapped() {
    for scale in [1, 3] {
        let b =
            sound_bench::budget::fdn_hall_streamed2(32, scale).unwrap_or_else(|e| panic!("{}", e));
        eprintln!(
            "{} {:.1} cyc/sample {:.2}% err {:e} {}",
            b.name, b.cycles_per_sample, b.pct_dsp_48k, b.rel_err, b.note
        );
        assert!(b.rel_err < 1e-5, "err {}", b.rel_err);
    }
}
