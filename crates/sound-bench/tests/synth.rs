// ENGMODEL-OWNER-UNIT: FU-SND-BENCH
//! Voice banks in the simulator against sound-ref.

use sound_bench::budget::{Voices, WtCache};

/// The cached wavetable measurements: 12 voices, 40 blocks of 32.
const CACHED_VOICES: Voices = Voices {
    voices: 12,
    block: 32,
    blocks: 40,
};

/// 8 cache slots, a frame step every 8 blocks.
fn cache(spread: bool) -> WtCache {
    WtCache {
        slots: 8,
        spread,
        step: 8,
    }
}

// TRLC-LINKS: REQ-SND-010
#[test]
fn va_bank_matches_reference() {
    for v in [2usize, 8] {
        let b = sound_bench::budget::va_bank(v, 16, 20).unwrap_or_else(|e| panic!("{}", e));
        eprintln!(
            "VA {} voices: {:.1} cyc/sample ({:.2}%), err {:e}",
            v, b.cycles_per_sample, b.pct_dsp_48k, b.rel_err
        );
        assert!(b.rel_err < 1e-4, "err {}", b.rel_err);
    }
}

// TRLC-LINKS: REQ-SND-010
#[test]
fn fm_bank_matches_reference() {
    for v in [2usize, 8] {
        let b = sound_bench::budget::fm_bank(v, 16, 20).unwrap_or_else(|e| panic!("{}", e));
        eprintln!(
            "FM {} voices: {:.1} cyc/sample ({:.2}%), err {:e}",
            v, b.cycles_per_sample, b.pct_dsp_48k, b.rel_err
        );
        assert!(b.rel_err < 1e-4, "err {}", b.rel_err);
    }
}

// TRLC-LINKS: REQ-SND-010
#[test]
fn wt_bank_matches_reference() {
    for v in [1usize, 6] {
        let b = sound_bench::budget::wt_bank(v, 16, 20).unwrap_or_else(|e| panic!("{}", e));
        eprintln!(
            "WT {} voices: {:.1} cyc/sample ({:.2}%), err {:e}",
            v, b.cycles_per_sample, b.pct_dsp_48k, b.rel_err
        );
        assert!(b.rel_err < 1e-4, "err {}", b.rel_err);
    }
}

// TRLC-LINKS: REQ-SND-010
#[test]
fn sampler_matches_reference() {
    let b = sound_bench::budget::sampler(4, 16, 40).unwrap_or_else(|e| panic!("{}", e));
    eprintln!(
        "sampler: {:.1} cyc/sample ({:.2}%), err {:e}",
        b.cycles_per_sample, b.pct_dsp_48k, b.rel_err
    );
    assert!(b.rel_err < 1e-5, "err {}", b.rel_err);
}

// TRLC-LINKS: REQ-SND-010
#[test]
fn fm6_bank_matches_reference() {
    let b = sound_bench::budget::fm6_bank(8, 16, 20).unwrap_or_else(|e| panic!("{}", e));
    eprintln!(
        "FM6 8 voices: {:.1} cyc/sample ({:.2}%), err {:e}",
        b.cycles_per_sample, b.pct_dsp_48k, b.rel_err
    );
    assert!(b.rel_err < 1e-4, "err {}", b.rel_err);
}

// TRLC-LINKS: REQ-SND-010
#[test]
fn fm6_patch_specialised() {
    for alg in [0usize, 4, 7] {
        let b = sound_bench::budget::fm6_bank_alg(
            Voices {
                voices: 4,
                block: 16,
                blocks: 12,
            },
            Some(alg),
        )
        .unwrap_or_else(|e| panic!("{}", e));
        eprintln!(
            "FM6 alg {} 4 voices: {:.1} cyc/sample, err {:e}",
            alg, b.cycles_per_sample, b.rel_err
        );
        assert!(b.rel_err < 1e-6, "err {}", b.rel_err);
    }
}

// TRLC-LINKS: REQ-SND-010
#[test]
fn sampler_epdma_streamed() {
    let b = sound_bench::budget::sampler_streamed(16, 32, 400).unwrap_or_else(|e| panic!("{}", e));
    eprintln!(
        "{} {:.1} cyc/sample {:.2}% err {:e} {}",
        b.name, b.cycles_per_sample, b.pct_dsp_48k, b.rel_err, b.note
    );
    assert!(b.rel_err < 1e-6, "err {}", b.rel_err);
}

// TRLC-LINKS: REQ-SND-010
#[test]
fn wavetable_frame_cache() {
    for spread in [false, true] {
        let (b, mean) = sound_bench::budget::wt_bank_cached(CACHED_VOICES, cache(spread))
            .unwrap_or_else(|e| panic!("{}", e));
        eprintln!(
            "{} worst {:.2}% mean {:.2}% err {:e}",
            b.name,
            b.pct_dsp_48k,
            b.pct_dsp_48k * mean / b.cycles_per_block as f64,
            b.rel_err
        );
        assert!(b.rel_err < 1e-6, "err {}", b.rel_err);
    }
}

// TRLC-LINKS: REQ-SND-010
#[test]
fn wavetable_frame_cache_overlapped() {
    for spread in [false, true] {
        let (b, mean) = sound_bench::budget::wt_bank_cached2(CACHED_VOICES, cache(spread))
            .unwrap_or_else(|e| panic!("{}", e));
        eprintln!(
            "{} worst {:.2}% mean {:.2}% err {:e}",
            b.name,
            b.pct_dsp_48k,
            b.pct_dsp_48k * mean / b.cycles_per_block as f64,
            b.rel_err
        );
        assert!(b.rel_err < 1e-6, "err {}", b.rel_err);
    }
}

// TRLC-LINKS: REQ-SND-010
#[test]
fn sampler_epdma_overlapped() {
    for b in [16usize, 32, 64] {
        let r = sound_bench::budget::sampler_streamed2(16, b, 6000 / b)
            .unwrap_or_else(|e| panic!("{}", e));
        eprintln!(
            "{} B={b} {:.1} cyc/sample {:.2}% err {:e} {}",
            r.name, r.cycles_per_sample, r.pct_dsp_48k, r.rel_err, r.note
        );
        assert!(r.rel_err < 1e-6, "err {}", r.rel_err);
    }
}
