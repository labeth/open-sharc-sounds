// ENGMODEL-OWNER-UNIT: FU-SND-DSP
//! Multiply-accumulate streams shared by the generators: two output rows per SIMD
//! instruction (PEx row 2j, PEy row 2j+1; PGR chapter 2), inputs broadcast through I1
//! (MODE1 BDCST1, PGR 6-28), weight pairs from the
//! stream I8, results stored through I3. The accumulators of consecutive pairs alternate
//! between F8 and F9 so the store of one pair overlaps the next.

use crate::asm::Asm;

/// Registers of output pair `j`: accumulator `fa`, product `fp`, and the other pair's
/// accumulator `prev`.
#[derive(Clone, Copy)]
pub(crate) struct PairRegs {
    pub fa: &'static str,
    pub fp: &'static str,
    pub prev: &'static str,
}

impl PairRegs {
    // TRLC-LINKS: REQ-SND-002, REQ-SND-210
    pub fn of(j: usize) -> PairRegs {
        if j.is_multiple_of(2) {
            PairRegs {
                fa: "F8",
                fp: "F12",
                prev: "F9",
            }
        } else {
            PairRegs {
                fa: "F9",
                fp: "F13",
                prev: "F8",
            }
        }
    }
}

/// The accumulator of the last of `npairs` pairs.
// TRLC-LINKS: REQ-SND-002, REQ-SND-210
pub(crate) fn last_acc(npairs: usize) -> &'static str {
    if (npairs - 1).is_multiple_of(2) {
        "F8"
    } else {
        "F9"
    }
}

/// The input and weight loads of a multiply-accumulate, with input post-modify `post`.
// TRLC-LINKS: REQ-SND-002, REQ-SND-210
pub(crate) fn loads(post: &str) -> String {
    format!(", F0 = DM(I1, {post}), F4 = PM(I8, M8)")
}

/// Opens output pair `j`: stores the previous pair (after the first) and loads the bias pair
/// into the accumulator.
// TRLC-LINKS: REQ-SND-002, REQ-SND-210
pub(crate) fn pair_open(a: &mut Asm, j: usize) {
    let r = PairRegs::of(j);
    if j > 0 {
        a.i(format!("DM(I3, M4) = {}, {} = PM(I8, M8)", r.prev, r.fa));
    } else {
        a.i(format!("{} = PM(I8, M8)", r.fa));
    }
}

/// MAC pairs: per pair `Fa = bias pair`, optional `+ F2 * (w pair)` (`with_x`), then `nin`
/// broadcast inputs from I1 (rewound by M2 after each pair) against the weight stream I8;
/// stored via I3.
#[derive(Clone, Copy)]
pub(crate) struct MacPairs {
    pub npairs: usize,
    pub nin: usize,
    pub with_x: bool,
}

impl MacPairs {
    // TRLC-LINKS: REQ-SND-002, REQ-SND-210
    fn post(self, m: usize) -> &'static str {
        if m + 1 < self.nin {
            "M1"
        } else {
            "M2"
        }
    }

    /// The loads that follow the multiply of input `m` (none after the last input).
    // TRLC-LINKS: REQ-SND-002, REQ-SND-210
    fn next_loads(self, m: usize) -> String {
        if m + 1 < self.nin {
            loads(self.post(m + 1))
        } else {
            String::new()
        }
    }

    // TRLC-LINKS: REQ-SND-002, REQ-SND-210
    fn pair(self, a: &mut Asm, j: usize) {
        let PairRegs { fa, fp, .. } = PairRegs::of(j);
        pair_open(a, j);
        a.i(format!("F0 = DM(I1, {}), F4 = PM(I8, M8)", self.post(0)));
        if self.with_x {
            a.i(format!("{fp} = F2 * F4, F4 = PM(I8, M8)"));
        }
        for m in 0..self.nin {
            let ld = self.next_loads(m);
            let first_product = m == 0 && !self.with_x;
            if first_product {
                a.i(format!("{fp} = F0 * F4{ld}"));
            } else {
                a.i(format!("{fp} = F0 * F4, {fa} = {fa} + {fp}{ld}"));
            }
        }
        a.i(format!("{fa} = {fa} + {fp}"));
    }

    /// Emits all pairs and the store of the last one.
    // TRLC-LINKS: REQ-SND-002, REQ-SND-210
    pub fn emit(self, a: &mut Asm) {
        for j in 0..self.npairs {
            self.pair(a, j);
        }
        a.i(format!("DM(I3, M4) = {}", last_acc(self.npairs)));
    }
}
