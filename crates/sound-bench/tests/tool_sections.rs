// ENGMODEL-OWNER-UNIT: FU-SND-BENCH
//! An image with a non-allocated tool section (`.wcet.loops`, as sharc-cc emits for
//! `#pragma loop_count`) loads and runs: such sections have no place in memory.

use sound_bench::sim::{build, Dsp, Src};

const ABI: &str = include_str!("../../sound-dsp/asm/abi.inc");

// TRLC-LINKS: REQ-SND-020
#[test]
fn non_alloc_section_is_not_loaded() {
    let src = format!(
        "{ABI}\n    .section .text;\n    .global _f;\n_f:\n    ENTER;\n    R0 = 5;\n    LEAVE;\n\
         .section .wcet.loops, \"\", nw32;\n    .word _f, 16, 0;\n"
    );
    let p = build(&[Src::Asm("t.s", &src)]).unwrap_or_else(|e| panic!("{e}"));
    assert!(p
        .exe
        .sections
        .iter()
        .any(|s| s.name == ".wcet.loops" && !s.flags.alloc));
    let mut d = Dsp::new(&p).unwrap();
    let (_, r) = d.call_ret("_f", &[]).unwrap();
    assert_eq!(r, 5);
}
