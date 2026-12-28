//! `sound_ref::fwdrums` against the firmware's own drums block, bit for bit: the pinned engine
//! sources in tests/data/fw-drums (see its README) are compiled as the firmware's host build
//! with the system C compiler, and one full-velocity hit per voice (both perc modes) is
//! compared sample for sample, for the default settings and for each factory kit.
use std::path::PathBuf;
use std::process::Command;

fn harness() -> PathBuf {
    let src = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/fw-drums"));
    let out = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("fw-drums-harness");
    let mut c = Command::new("cc");
    c.args([
        "-std=c11",
        "-O1",
        "-ffp-contract=off",
        "-fno-fast-math",
        "-DDSP_HOST",
        "-I",
    ]);
    c.arg(&src);
    for f in ["harness.c", "dmath.c", "filt.c", "drm_kern.c", "amp_kern.c"] {
        c.arg(src.join(f));
    }
    c.args(["-lm", "-o"]).arg(&out);
    let r = c
        .output()
        .unwrap_or_else(|e| panic!("this test needs a C compiler (cc): {e}"));
    assert!(
        r.status.success(),
        "cc failed:\n{}",
        String::from_utf8_lossy(&r.stderr)
    );
    out
}

/// The firmware's hits for these voice settings: (voice, mode, samples).
fn firmware_hits(exe: &PathBuf, tune: [f32; 8], decay: [f32; 8]) -> Vec<(usize, u32, Vec<u32>)> {
    let args: Vec<String> = tune
        .iter()
        .chain(decay.iter())
        .map(|v| format!("{v:?}"))
        .collect();
    let r = Command::new(exe).args(&args).output().unwrap();
    assert!(r.status.success());
    let b = r.stdout;
    let mut o = 0;
    let mut rd = || {
        let v = u32::from_le_bytes(b[o..o + 4].try_into().unwrap());
        o += 4;
        v
    };
    let mut out = Vec::new();
    for v in 0..8 {
        let modes = if v == 7 { 2 } else { 1 };
        for mode in 0..modes {
            let n = rd() as usize;
            out.push((v, mode, (0..n).map(|_| rd()).collect()));
        }
    }
    out
}

/// A voice setting to compare: name, tune and decay per voice.
type Case = (&'static str, [f32; 8], [f32; 8]);

/// Every hit of the case, firmware against mirror.
fn check_case(exe: &PathBuf, (name, tune, decay): Case) {
    for (v, mode, c) in firmware_hits(exe, tune, decay) {
        let mut d = sound_ref::fwdrums::Drums::new(tune, decay);
        let hit = sound_ref::fwdrums::Hit {
            voice: v,
            vel: 1.0,
            mode,
        };
        let r: Vec<u32> = d
            .one_shot(hit, 48000 * 4)
            .iter()
            .map(|x| x.to_bits())
            .collect();
        assert_eq!(c.len(), r.len(), "{name}: voice {v} mode {mode}: length");
        let Some(i) = c.iter().zip(&r).position(|(a, b)| a != b) else {
            continue;
        };
        panic!(
            "{name}: voice {v} mode {mode}: first difference at sample {i}: firmware {} mirror {}",
            f32::from_bits(c[i]),
            f32::from_bits(r[i])
        );
    }
}

// TRLC-LINKS: REQ-SND-103, REQ-SND-125, REQ-SND-126, REQ-SND-127
// TRLC-LINKS: REQ-SND-001
#[test]
fn fwdrums_matches_the_firmware_drums_block_bit_for_bit() {
    let exe = harness();
    let mut cases: Vec<Case> = vec![("defaults", [0.0f32; 8], [1.0f32; 8])];
    for k in sound_ref::fwdrums::KITS {
        cases.push((k.id, k.tune, k.decay));
    }
    for case in cases {
        check_case(&exe, case);
    }
}
