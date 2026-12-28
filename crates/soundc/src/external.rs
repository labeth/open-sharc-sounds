// ENGMODEL-OWNER-UNIT: FU-SND-SOUNDC
//! The C that requests the external arrays of a module's state and clears them. Each array has a
//! call of its own with its size as a constant, so that an access can be proven to stay in it.

use std::fmt::Write;

/// An array of the state in external memory, behind a pointer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct External {
    /// The pointer, in the voice `k` when there are copies.
    pub member: String,
    /// One per voice.
    pub copies: u32,
    pub words: u32,
    /// Whether a reset clears it (else it is a table with contents).
    pub clear: bool,
}

impl External {
    /// The words of all copies.
    // TRLC-LINKS: REQ-SND-614
    pub fn total(&self) -> u32 {
        self.copies * self.words
    }
}

/// `hx_memory`, which requests the arrays, and `hx_clear_next`, which clears the next words of
/// array `s->clearing` (from 1) and returns their number.
// TRLC-LINKS: REQ-SND-614, REQ-SND-625
pub fn functions(arrays: &[External]) -> String {
    let clears: Vec<&External> = arrays.iter().filter(|a| a.clear).collect();
    let mut c = memory(arrays);
    if !clears.is_empty() {
        c.push_str(CLEAR);
        c.push_str(&clear_next(&clears));
    }
    c
}

// TRLC-LINKS: REQ-SND-614, REQ-SND-130
fn memory(arrays: &[External]) -> String {
    let mut c = String::from("HX_COLD static int hx_memory(hx_state *s)\n{\n    uint32_t k;\n");
    for a in arrays {
        let (member, copies, words) = (&a.member, a.copies, a.words);
        let _ = write!(
            c,
            "    for (k = 0; k < {copies}u; k++)\n        if (!mem_alloc_hot({words}u * sizeof(uint32_t), (float **)&{member}))\n            return 0;\n"
        );
    }
    c + "    (void)s, (void)k;\n    return 1;\n}\n"
}

/// Clears a piece of one array: HX_PIECE words, or the whole of a smaller one. The last piece ends
/// at the array's end and may clear words again.
const CLEAR: &str = "\
HX_COLD static uint32_t hx_clear(hx_state *s, void *p, uint32_t words)
{
    uint32_t n = words < HX_PIECE ? words : HX_PIECE, at = s->clear_at;
    if (at < words - n) {
        s->clear_at = at + n;
    } else {
        at = words - n;
        s->clear_at = 0u;
        s->clearing = s->clearing == HX_CLEARS ? 0u : s->clearing + 1u;
    }
    if (p)
        mem_zero((uint32_t *)p + at, n);
    return n;
}
";

// TRLC-LINKS: REQ-SND-625
fn clear_next(arrays: &[&External]) -> String {
    let mut c = String::from(
        "HX_COLD static uint32_t hx_clear_next(hx_state *s)\n{\n    uint32_t k = s->clearing - 1u;\n",
    );
    for a in arrays {
        let (member, copies, words) = (&a.member, a.copies, a.words);
        let _ = write!(
            c,
            "    if (k < {copies}u)\n        return hx_clear(s, {member}, {words}u);\n    k -= {copies}u;\n"
        );
    }
    c + "    s->clearing = 0u; /* never reached */\n    return HX_PIECE;\n}\n"
}

#[cfg(test)]
mod tests {
    use super::*;

    // TRLC-LINKS: REQ-SND-614
    fn array(member: &str, copies: u32, clear: bool) -> External {
        External {
            member: member.into(),
            copies,
            words: 5000,
            clear,
        }
    }

    #[test]
    // TRLC-LINKS: REQ-SND-614, REQ-SND-625
    fn tables_with_contents_are_requested_and_never_cleared() {
        let c = functions(&[array("s->v[k].a", 3, true), array("s->e.t", 1, false)]);
        let (memory, clear) = c.split_once("hx_clear(hx_state").unwrap();
        assert!(memory.contains("&s->v[k].a") && memory.contains("&s->e.t"));
        assert!(clear.contains("s->v[k].a") && !clear.contains("s->e.t"));
        assert!(!functions(&[array("s->e.t", 1, false)]).contains("hx_clear"));
    }
}
