// ENGMODEL-OWNER-UNIT: FU-SND-BENCH
//! Simulator, assembler and harness smoke tests: SISD and SIMD multiply-accumulate loops.

use sound_bench::sim::{build, Bank, Dsp, Src};

const ABI: &str = include_str!("../../sound-dsp/asm/abi.inc");

fn prog(body: &str) -> sound_bench::sim::Program {
    let src = format!("{}\n{}", ABI, body);
    build(&[Src::Asm("t.s", &src)]).unwrap_or_else(|e| panic!("{}", e))
}

// SIMD dot product: R4 = x (DM), R8 = w (PM), R12 = n (even). Result in F0.
const DOT: &str = r#"
    .section .text;
    .global _dot;
_dot:
    ENTER;
    I0 = R4; I8 = R8; M0 = 2; M8 = 2;
    R2 = LSHIFT R12 BY -1;
    BIT SET MODE1 M1_PEYEN;
    NOP;
    R2 = R2 - 1;
    F8 = F8 - F8, F0 = DM(I0, M0), F4 = PM(I8, M8);
    F12 = F0 * F4, F0 = DM(I0, M0), F4 = PM(I8, M8);
    LCNTR = R2, DO .Ld UNTIL LCE;
.Ld:
    F12 = F0 * F4, F8 = F8 + F12, F0 = DM(I0, M0), F4 = PM(I8, M8);
    F8 = F8 + F12;
    BIT CLR MODE1 M1_PEYEN;
    NOP;
    R1 = S8;
    F0 = F8 + F1;
    LEAVE;
"#;

// TRLC-LINKS: REQ-SND-020
#[test]
fn simd_dot() {
    let p = prog(DOT);
    let mut d = Dsp::new(&p).unwrap();
    let n = 64;
    let x: Vec<f32> = (0..n).map(|i| (i as f32) * 0.25 - 3.0).collect();
    let w: Vec<f32> = (0..n).map(|i| 1.0 / (1.0 + i as f32)).collect();
    let xa = d.put_f32(Bank::B1, &x);
    let wa = d.put_f32(Bank::B2, &w);
    let (cyc, r0) = d.call_ret("_dot", &[xa, wa, n as u32]).unwrap();
    let got = f32::from_bits(r0);
    let want: f32 = x.iter().zip(&w).map(|(a, b)| a * b).sum();
    eprintln!("dot n={} cycles={} got={} want={}", n, cyc, got, want);
    assert!((got - want).abs() < 1e-4 * want.abs().max(1.0));
    // 32 loop iterations plus fixed overhead (entry/exit ~90: ENTER/LEAVE move the DAG1
    // registers through R2, asm/abi.inc)
    assert!(cyc < 32 + 140, "cycles {}", cyc);
}

// Stack arguments (more than three words) reach the callee at I6 + 1 + k.
const ARGS: &str = r#"
    .section .text;
    .global _sum6;
_sum6:
    R0 = R4 + R8;
    R0 = R0 + R12;
    R1 = DM(1, I6);
    R0 = R0 + R1;
    R1 = DM(2, I6);
    R0 = R0 + R1;
    R1 = DM(3, I6);
    R0 = R0 + R1;
    I12 = DM(-1, I6);
    JUMP (M14, I12) (DB);
    NOP;
    RFRAME;
"#;

// TRLC-LINKS: REQ-SND-020
#[test]
fn stack_args() {
    let p = prog(ARGS);
    let mut d = Dsp::new(&p).unwrap();
    let (_, r0) = d.call_ret("_sum6", &[1, 2, 3, 4, 5, 6]).unwrap();
    assert_eq!(r0, 21);
}

// In SIMD an immediate load to a data register also loads the PEy register (both lanes
// see the constant); the kernels rely on it.
const IMM: &str = r#"
    .section .text;
    .global _imm;
_imm:
    ENTER;
    I0 = R4;
    BIT SET MODE1 M1_PEYEN;
    NOP;
    F1 = 1.5;
    DM(I0, M6) = F1;
    BIT CLR MODE1 M1_PEYEN;
    NOP;
    LEAVE;
"#;

// TRLC-LINKS: REQ-SND-020
#[test]
fn simd_immediate() {
    let p = prog(IMM);
    let mut d = Dsp::new(&p).unwrap();
    let a = d.alloc(Bank::B1, 2);
    d.write_f32(a, &[0.0, 0.0]);
    d.call("_imm", &[a]).unwrap();
    assert_eq!(d.read_f32(a, 2), vec![1.5, 1.5]);
}
