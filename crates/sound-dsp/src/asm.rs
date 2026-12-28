// ENGMODEL-OWNER-UNIT: FU-SND-DSP
//! Small helpers for emitting SHARC assembly text (syntax of `sharc-as`, which follows the
//! PGR).

use std::fmt::Write;

/// Assembly text under construction.
#[derive(Debug, Default, Clone)]
pub struct Asm {
    pub text: String,
    label_n: usize,
}

impl Asm {
    // TRLC-LINKS: REQ-SND-212
    pub fn new() -> Asm {
        Asm::default()
    }
    /// One instruction (or directive) terminated by `;`.
    // TRLC-LINKS: REQ-SND-212
    pub fn i(&mut self, s: impl AsRef<str>) {
        let _ = writeln!(self.text, "    {};", s.as_ref());
    }
    /// Raw line (labels, preprocessor lines, comments).
    // TRLC-LINKS: REQ-SND-212
    pub fn raw(&mut self, s: impl AsRef<str>) {
        let _ = writeln!(self.text, "{}", s.as_ref());
    }
    // TRLC-LINKS: REQ-SND-212
    pub fn label(&mut self, l: &str) {
        let _ = writeln!(self.text, "{}:", l);
    }
    // TRLC-LINKS: REQ-SND-212
    pub fn comment(&mut self, s: &str) {
        let _ = writeln!(self.text, "    // {}", s);
    }
    /// A fresh local label.
    // TRLC-LINKS: REQ-SND-212
    pub fn fresh(&mut self, stem: &str) -> String {
        self.label_n += 1;
        format!(".L{}_{}", stem, self.label_n)
    }
    /// A data section with floats, 8 per line.
    // TRLC-LINKS: REQ-SND-212
    pub fn floats(&mut self, section: &str, label: &str, v: &[f32]) {
        let _ = writeln!(self.text, "    .section {};", section);
        let _ = writeln!(self.text, "    .align 2;");
        let _ = writeln!(self.text, "    .global {};", label);
        let _ = writeln!(self.text, "{}:", label);
        for c in v.chunks(8) {
            // raw IEEE bits: exact, independent of the assembler's float parser
            let items: Vec<String> = c.iter().map(|x| format!("{:#010x}", x.to_bits())).collect();
            let _ = writeln!(self.text, "    .word {};", items.join(", "));
        }
        if v.is_empty() {
            let _ = writeln!(self.text, "    .space 2;");
        }
    }
    /// Words (integers or symbol expressions).
    // TRLC-LINKS: REQ-SND-212
    pub fn words(&mut self, section: &str, label: &str, v: &[String]) {
        let _ = writeln!(self.text, "    .section {};", section);
        let _ = writeln!(self.text, "    .align 2;");
        let _ = writeln!(self.text, "    .global {};", label);
        let _ = writeln!(self.text, "{}:", label);
        for w in v {
            let _ = writeln!(self.text, "    .word {};", w);
        }
    }
    /// Uninitialised words.
    // TRLC-LINKS: REQ-SND-212
    pub fn space(&mut self, section: &str, label: &str, n: usize) {
        let _ = writeln!(self.text, "    .section {};", section);
        let _ = writeln!(self.text, "    .align 2;");
        let _ = writeln!(self.text, "    .global {};", label);
        let _ = writeln!(self.text, "{}:", label);
        let _ = writeln!(self.text, "    .space {};", n.max(2));
    }
}

/// Instruction words of the code in `text` (lines ending in `;` that are not directives).
// TRLC-LINKS: REQ-SND-212
pub(crate) fn code_words(text: &str) -> usize {
    text.lines()
        .filter(|l| l.trim_end().ends_with(';') && !l.trim_start().starts_with('.'))
        .count()
}

/// The ABI entry/exit macros (`asm/abi.inc`).
pub const ABI_INC: &str = include_str!("../asm/abi.inc");

/// Gives a generated kernel its own symbol namespace so several instances (for example a
/// guitar and a bass amp model) link into one image: every symbol with the generator's
/// prefix (`wn_`, `ls_`, `gr_`, `cv_`, `pl_`) and the entry `_<prefix>process` are renamed
/// to `<name>_` and `_<name>_process`.
// TRLC-LINKS: REQ-SND-207
pub fn instance(asm: &str, prefix: &str, name: &str) -> String {
    let entry_old = format!("_{prefix}process");
    let entry_new = format!("_{name}_process");
    asm.replace(&entry_old, &entry_new)
        .replace(prefix, &format!("{name}_"))
}
