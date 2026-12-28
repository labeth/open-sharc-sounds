// ENGMODEL-OWNER-UNIT: FU-SND-SOUNDC
//! Compiles a module's C and turns the object into the relocatable image of the loader
//! (`DSPX`), from the relocations of the ELF object.

use std::collections::HashMap;

use sharc_obj::{Bind, Object, Reloc as ObjReloc, SymSection, Width};
use soundpack::dspx::{self, Base, Image, Reloc};

/// Compiler options of every module: speed (cold functions are compiled for size), fast maths,
/// and no construct without a worst case.
pub const FLAGS: [&str; 3] = ["-O2", "-ffast-math", "-fwcet-safe"];

/// Whether code would halt the DSP for good: an idle instruction, or code from which no return can be
/// reached. A loop that waits for a value has a branch that leads out of it.
// TRLC-LINKS: REQ-SND-091
fn stops(asm: &str) -> bool {
    let code = Code::read(asm);
    // backwards, until nothing is added; behind the last instruction there is nothing to stop
    let mut ends = vec![false; code.insts.len()];
    ends.push(true);
    while code.find_ends(&mut ends) {}
    code.insts.contains(&"IDLE") || ends.contains(&false)
}

/// An access with an offset through an index register while it is circular, such as `DM(1, I4)` after
/// `L4 = R1`. Such an address does not wrap: a compiler before the correction of its known problem 24
/// reads the word behind a ring buffer with it, in place of the first one. The register is circular on
/// every way from there to `L4 = 0`; what a function does with it elsewhere is of no concern.
/// Calls are not followed: the compiler makes rings only in loops without calls, and every L register is
/// 0 at a call and at a return (docs/abi.md of the compiler).
// TRLC-LINKS: REQ-SND-115
fn passes_ring(asm: &str) -> Option<&str> {
    let code = Code::read(asm);
    let mut lengths = code.insts.iter().enumerate().flat_map(|(at, inst)| {
        let set = inst.split(',').filter_map(length);
        set.filter(|(_, zero)| !zero).map(move |(n, _)| (at, n))
    });
    lengths.find_map(|(at, n)| code.offset_while_circular(at, n))
}

/// The index register whose length the operation `op` sets, and whether to 0: `L4 = R1`.
// TRLC-LINKS: REQ-SND-115
fn length(op: &str) -> Option<(&str, bool)> {
    let (n, length) = op.trim().strip_prefix('L')?.split_once(" = ")?;
    n.parse::<u8>().ok()?;
    Some((n, ["0", "0x0"].contains(&length)))
}

/// Whether `inst` accesses memory with an offset from index register `n`.
// TRLC-LINKS: REQ-SND-115
fn has_offset(inst: &str, n: &str) -> bool {
    let addresses = inst.split("M(").skip(1).filter_map(|a| a.split(')').next());
    let mut parts = addresses.filter_map(|a| a.split_once(", I"));
    parts.any(|(offset, i)| i == n && offset != "0")
}

/// The instructions of an assembly text, and where its labels stand among them.
struct Code<'a> {
    insts: Vec<&'a str>,
    labels: HashMap<&'a str, usize>,
}

impl<'a> Code<'a> {
    // TRLC-LINKS: REQ-SND-091
    fn read(asm: &'a str) -> Self {
        let mut code = Code {
            insts: Vec::new(),
            labels: HashMap::new(),
        };
        for part in asm.lines().flat_map(|l| l.split(';')).map(str::trim) {
            if let Some(label) = part.strip_suffix(':') {
                code.labels.insert(label, code.insts.len());
            } else if !part.is_empty() {
                code.insts.push(part);
            }
        }
        code
    }

    /// Marks the instructions that can come to a return by those already marked; whether there were more.
    // TRLC-LINKS: REQ-SND-091
    fn find_ends(&self, ends: &mut [bool]) -> bool {
        let mut more = false;
        for at in (0..self.insts.len()).rev() {
            let found = !ends[at] && self.can_end(at, ends);
            ends[at] |= found;
            more |= found;
        }
        more
    }

    // TRLC-LINKS: REQ-SND-091
    fn can_end(&self, at: usize, ends: &[bool]) -> bool {
        let inst = self.insts[at];
        match jump(inst) {
            // other code returns
            Some(to) if self.labels.get(to).is_none_or(|to| ends[*to]) => true,
            Some(_) => inst.starts_with("IF ") && ends[at + 1],
            None => inst.contains("RTS") || ends[at + 1],
        }
    }

    /// The first instruction that accesses memory with an offset from index register `n` on a way from
    /// `at`, where it gets its length, to where that is 0 again.
    // TRLC-LINKS: REQ-SND-115
    fn offset_while_circular(&self, at: usize, n: &str) -> Option<&'a str> {
        let mut seen = vec![false; self.insts.len()];
        let mut ways = self.after(at);
        while let Some(at) = ways.pop() {
            let Some(inst) = self.insts.get(at) else {
                continue;
            };
            if std::mem::replace(&mut seen[at], true) {
                continue;
            }
            if has_offset(inst, n) {
                return Some(inst);
            }
            if !inst.split(',').any(|op| length(op) == Some((n, true))) {
                ways.extend(self.after(at));
            }
        }
        None
    }

    /// The instructions that can run after the one at `at`.
    // TRLC-LINKS: REQ-SND-115
    fn after(&self, at: usize) -> Vec<usize> {
        // a delayed jump leaves behind the two instructions after it
        let delayed = |inst: &&str| inst.contains("(DB)");
        let here = Some(self.insts[at]).filter(|i| !delayed(i));
        let before = at.checked_sub(2).map(|k| self.insts[k]).filter(delayed);
        let leaving = [here, before].into_iter().flatten().find(|i| leaves(i));
        let mut to: Vec<usize> = self.rounds(at).collect();
        to.extend(leaving.and_then(jump).and_then(|l| self.labels.get(l)));
        if leaving.is_none_or(|i| i.starts_with("IF ")) {
            to.push(at + 1);
        }
        to
    }

    /// Where the hardware loops start again that end with the instruction at `at`.
    // TRLC-LINKS: REQ-SND-115
    fn rounds(&self, at: usize) -> impl Iterator<Item = usize> + '_ {
        let ends = move |inst: &str| {
            let label = inst
                .split_once("DO ")
                .and_then(|(_, l)| l.split(' ').next());
            label.and_then(|l| self.labels.get(l)) == Some(&at)
        };
        let starts = self.insts.iter().enumerate().filter(move |(_, i)| ends(i));
        starts.map(|(k, _)| k + 1)
    }
}

/// Whether `inst` is a jump or a return.
// TRLC-LINKS: REQ-SND-115
fn leaves(inst: &str) -> bool {
    jump(inst).is_some() || inst.contains("RTS")
}

/// Where a jump goes. A call comes back, so it is none.
// TRLC-LINKS: REQ-SND-091
fn jump(inst: &str) -> Option<&str> {
    let (before, to) = inst.split_once("JUMP ")?;
    let name = to.split([' ', ',']).next()?;
    (!before.ends_with('C')).then_some(name)
}

/// C to assembly and object.
// TRLC-LINKS: REQ-SND-611
pub fn compile(c: &str, name: &str) -> Result<(String, Object), String> {
    let args: Vec<String> = FLAGS.iter().map(|s| s.to_string()).collect();
    let o = sharc_cc::driver::parse_args(&args)?;
    let (asm, abi) = sharc_cc::driver::to_asm_abi(c, name, &o)?;
    if stops(&asm) {
        return Err(format!(
            "{name}: the compiler made code that stops the DSP (IDLE or a loop without an end)"
        ));
    }
    if let Some(line) = passes_ring(&asm) {
        return Err(format!(
            "{name}: the compiler made code that can read behind a ring buffer: {line}"
        ));
    }
    let (obj, d) = sharc_as::assemble_str(name, &asm, &sharc_as::Options::default());
    let mut obj = obj.ok_or_else(|| d.errors.join("\n"))?;
    if let Some(w) = d.warnings.first() {
        return Err(w.clone());
    }
    sharc_cc::driver::mark_float_abi(&mut obj, abi);
    Ok((asm, obj))
}

/// Where a section went: its base and offset there.
type Place = Option<(Base, u32)>;

/// The object as an image; `events` and `state_ext` go into its header.
// TRLC-LINKS: REQ-SND-604
pub fn link(obj: &Object, events: u32, state_ext: u32) -> Result<Image, String> {
    let mut l = Linker {
        obj,
        places: vec![None; obj.sections.len()],
        img: Image {
            state_ext,
            events,
            ..Image::default()
        },
    };
    l.place_loaded()?;
    l.place_zeroed();
    for (s, sec) in obj.sections.iter().enumerate() {
        let Some((base, off)) = l.places[s] else {
            continue;
        };
        for r in &sec.relocs {
            l.apply(r, (base == Base::Code, off + r.offset))
                .map_err(|e| format!("{}+{}: {e}", sec.name, r.offset))?;
        }
    }
    l.img.relocs.sort_by_key(|r| (!r.in_code, r.offset));
    l.read_class()?;
    l.img.validate().map_err(|e| e.to_string())?;
    Ok(l.img)
}

struct Linker<'a> {
    obj: &'a Object,
    places: Vec<Place>,
    img: Image,
}

impl Linker<'_> {
    /// Appends the sections with contents to the code and the data.
    // TRLC-LINKS: REQ-SND-604
    fn place_loaded(&mut self) -> Result<(), String> {
        let sections = self.obj.sections.iter().enumerate();
        for (k, s) in sections.filter(|(_, s)| s.flags.alloc && s.size > 0) {
            if s.name.starts_with(".ext") {
                return Err(format!("{}: use mem_alloc for external memory", s.name));
            }
            let img = &mut self.img;
            match (s.flags.exec, s.width) {
                (true, Width::W48) => {
                    self.places[k] = Some((Base::Code, img.code.len() as u32));
                    img.code.extend(&s.data);
                }
                (false, Width::W32) if s.flags.nobits => (),
                (false, Width::W32) => {
                    // (long words and SIMD pairs are at even addresses)
                    img.data.resize(img.data.len().next_multiple_of(2), 0);
                    self.places[k] = Some((Base::Data, img.data.len() as u32));
                    img.data.extend(s.data.iter().map(|w| *w as u32));
                }
                _ => return Err(format!("{} has words of {} bits", s.name, s.width.name())),
            }
        }
        Ok(())
    }

    /// Places the zeroed sections after the data.
    // TRLC-LINKS: REQ-SND-604
    fn place_zeroed(&mut self) {
        self.img
            .data
            .resize(self.img.data.len().next_multiple_of(2), 0);
        let start = self.img.data.len() as u32;
        let mut end = start;
        for (k, s) in self.obj.sections.iter().enumerate() {
            if s.flags.alloc && s.flags.nobits {
                self.places[k] = Some((Base::Data, end));
                end = (end + s.size).next_multiple_of(2);
            }
        }
        self.img.bss = end - start;
    }

    /// A symbol's base (none: absolute) and value.
    // TRLC-LINKS: REQ-SND-604
    fn symbol(&mut self, k: usize) -> Result<(Option<Base>, i64), String> {
        let s = &self.obj.symbols[k];
        match s.section {
            SymSection::Abs => Ok((None, s.value as i64)),
            SymSection::Undef if s.bind == Bind::Weak => Ok((None, 0)),
            SymSection::Undef => Ok((Some(self.import(&s.name)?), 0)),
            SymSection::Sec(sec) => {
                let (b, off) = self.places[sec].ok_or_else(|| format!("{}: not loaded", s.name))?;
                Ok((Some(b), off as i64 + s.value as i64))
            }
        }
    }

    /// The place of a symbol in the image's import list.
    // TRLC-LINKS: REQ-SND-605
    fn import(&mut self, name: &str) -> Result<Base, String> {
        let plain = name.strip_prefix('_').unwrap_or(name);
        let id = dspx::import_names()
            .position(|n| n == name)
            .ok_or_else(|| format!("{plain} is not a function a module can call"))?
            as u32;
        let list = &mut self.img.imports;
        let k = list.iter().position(|i| *i == id).unwrap_or(list.len());
        if k == list.len() {
            list.push(id);
        }
        Ok(Base::Import(k as u16))
    }

    /// Applies one relocation at `(in the code, offset)`: the part known now goes into the
    /// field, the base's address is left to the loader.
    // TRLC-LINKS: REQ-SND-604
    fn apply(&mut self, r: &ObjReloc, (in_code, at): (bool, u32)) -> Result<(), String> {
        let (base, value) = self.symbol(r.sym)?;
        let value = value + r.addend;
        let word = if in_code {
            self.img.code[at as usize]
        } else {
            self.img.data[at as usize] as u64
        };
        let fixed = |v: i64| r.rtype.apply(word, v).map_err(|e| e.to_string());
        let new = match base {
            Some(Base::Code) if r.rtype.pcrel && in_code => fixed(value - at as i64)?,
            _ if r.rtype.pcrel => return Err("a relative branch out of the module".into()),
            None => fixed(value)?,
            Some(base) => {
                let mask = dspx::field_mask(r.rtype.code, in_code)
                    .ok_or_else(|| format!("relocation {} is not supported", r.rtype.name))?;
                self.img.relocs.push(Reloc {
                    ty: r.rtype.code,
                    base,
                    in_code,
                    offset: at,
                });
                word & !mask | value as u64 & mask
            }
        };
        if in_code {
            self.img.code[at as usize] = new;
        } else {
            self.img.data[at as usize] = new as u32;
        }
        Ok(())
    }

    /// Copies the header's fields from `module_class`.
    // TRLC-LINKS: REQ-SND-611
    fn read_class(&mut self) -> Result<(), String> {
        const NONE: &str = "the source does not define `const blk_class module_class`";
        let k = self.obj.symbol_index("_module_class").ok_or(NONE)?;
        let (base, off) = self.symbol(k)?;
        let img = &mut self.img;
        let end = off as usize + dspx::CLASS_WORDS as usize;
        if base != Some(Base::Data) || end > img.data.len() {
            return Err("module_class must be an initialised blk_class".into());
        }
        let f = |k: usize| img.data[off as usize + k];
        (img.n_in, img.n_out, img.n_params, img.state_int) = (f(1), f(2), f(3), f(5));
        img.class_off = off as u32;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CLASS: &str = "static int init(void *s) { return s != 0; }
        static void param(void *s, unsigned i, float v) { ((float *)s)[i] = v; }
        static void run(void *s, float *const *i, float *const *o, unsigned n) { WORK }
        const unsigned long module_class[12] = {0, 1, 1, 0, 0, 4, (unsigned long)init,
            (unsigned long)param, (unsigned long)run};";

    // TRLC-LINKS: REQ-SND-604
    fn image(top: &str, work: &str) -> Result<Image, String> {
        let c = format!("{top}\n{}", CLASS.replace("WORK", work));
        link(&compile(&c, "t.c")?.1, 0, 7)
    }

    // TRLC-LINKS: REQ-SND-115
    #[test]
    fn an_offset_from_a_ring_is_refused() {
        let ring =
            |access: &str| format!("    B4 = R1;\n    L4 = R2;\n    {access};\n    L4 = 0x0;\n");
        for access in [
            "R0 = DM(1, I4)",
            "DM(-1, I4) = R0",
            "F1 = F0 + F2, R0 = DM(1, I4)",
            "R0 = DM(I4, M6), PM(I12, M14) = R1, DM(M4, I4) = R3",
        ] {
            let asm = ring(access);
            assert_eq!(passes_ring(&asm), Some(access));
            // the same access where no register is circular
            assert_eq!(passes_ring(&asm.replace("L4 = R2", "L4 = 0")), None);
        }
        for access in [
            "R0 = DM(0, I4)",
            "R0 = DM(I4, M6)",
            "I4 = MODIFY(I4, 1)",
            "R0 = DM(1, I2)",
        ] {
            assert_eq!(passes_ring(&ring(access)), None, "{access}");
        }
    }

    // TRLC-LINKS: REQ-SND-115
    /// What v0.3.2 of the compiler makes of the program of its known problem 24. Its loop for a ring reads
    /// the next word with `DM(1, I4)`; the one for an index outside the buffer, where `L4` is 0, may use
    /// `DM(M4, I4)`.
    #[test]
    fn the_wrong_code_of_a_release_is_refused() {
        let wrong = include_str!("../tests/data/ring-v0.3.2.s");
        let access = "F2 = F2 + F0, R0 = DM(1, I4)";
        assert_eq!(passes_ring(wrong), Some(access));
        assert!(wrong.contains("R8 = DM(M4, I4);"));
        assert_eq!(passes_ring(&wrong.replace("DM(1, I4)", "DM(0, I4)")), None);
    }

    // TRLC-LINKS: REQ-SND-115
    /// The ways on which a register stays circular: jumps with and without delay slots, the next round of
    /// a hardware loop, and none behind a return.
    #[test]
    fn a_ring_is_followed_on_every_way() {
        let access = "R0 = DM(1, I4)";
        for (way, met) in [
            ("L4 = R2; JUMP .Lb; L4 = 0; .Lb: ACCESS; RTS;", true),
            (
                "L4 = R2; JUMP .Lb (DB); L4 = 0; NOP; .Lb: ACCESS; RTS;",
                false,
            ),
            (
                "L4 = R2; JUMP .Lb (DB); NOP; NOP; L4 = 0; .Lb: ACCESS; RTS;",
                true,
            ),
            (
                "L4 = R2; IF EQ JUMP .Lb; L4 = 0; ACCESS; RTS; .Lb: L4 = 0; RTS;",
                false,
            ),
            (
                "L4 = R2; IF EQ JUMP .Lb; L4 = 0; RTS; .Lb: ACCESS; RTS;",
                true,
            ),
            (
                "LCNTR = 4, DO .Lb UNTIL LCE; ACCESS; .Lb: L4 = R2; L4 = 0; RTS;",
                true,
            ),
            (
                "LCNTR = 4, DO .Lb UNTIL LCE; ACCESS; L4 = R2; .Lb: L4 = 0; RTS;",
                false,
            ),
            ("L4 = R2; RTS; _g: ACCESS; RTS;", false),
            (
                "L4 = R2; JUMP (M14, I12) (DB); NOP; NOP; _g: ACCESS; RTS;",
                false,
            ),
            ("L4 = R2; CJUMP _g (DB); NOP; NOP; ACCESS; RTS;", true),
        ] {
            let asm = way.replace("ACCESS", access);
            let asm = asm.replace("; ", ";\n").replace(": ", ":\n");
            assert_eq!(passes_ring(&asm), met.then_some(access), "{way}");
        }
    }

    // TRLC-LINKS: REQ-SND-115
    /// The program of known problem 24 of the compiler, a delay line that is changed in place.
    #[test]
    fn a_ring_changed_in_place_has_no_wrong_code() {
        let c =
            "float delay(float *restrict w, const float *restrict from, int n, int at, int size) {
            float sum = 0;
            for (int i = 0; i < n; i++) {
                float mixed = w[at] + from[i];
                w[at] = mixed + from[i];
                sum += mixed;
                if (++at >= size) at = 0;
            }
            return sum; }";
        match compile(c, "ring.c") {
            Ok((asm, _)) => assert_eq!(passes_ring(&asm), None),
            Err(e) => assert!(
                e.starts_with("ring.c: the compiler made code that can read behind a ring"),
                "{e}"
            ),
        }
    }

    #[test]
    // TRLC-LINKS: REQ-SND-091
    fn code_that_halts_the_dsp_is_refused() {
        let refusal = |work: &str| {
            let c = format!("volatile unsigned told; float g; void other(void); void f(unsigned n) {{ {work} }}");
            compile(&c, "x.c").err()
        };
        for work in [
            "__builtin_idle();",
            "if (n > 99u) for (;;) { }",
            "if (n > 99u) for (;;) { g = 1.0f; }",
            "if (n > 99u) for (;;) { (void)told; }",
            "if (n > 99u) for (;;) { other(); }",
            "for (;;) { if (told) g = 1.0f; else other(); }",
        ] {
            let e = refusal(work).expect(work);
            assert!(e.contains("x.c: the compiler made code that stops"), "{e}");
        }
        for work in [
            "g = 1.0f;",
            "while (!told) { }",
            "for (;;) { if (told) return; }",
            "do { g = g * 0.5f; } while (g > 1.0f);",
        ] {
            assert_eq!(refusal(work), None, "{work}");
        }
    }

    #[test]
    // TRLC-LINKS: REQ-SND-091
    fn a_loop_without_an_end_is_seen_in_every_form() {
        for code in [
            ".L_1:\n    JUMP .L_1;\n",
            ".L_1:\n    JUMP .L_1 (DB);\n    NOP;\n    NOP;\n",
            ".L_1:\n.L_2:\n    NOP; JUMP .L_1;\n",
            // in two pieces with other code between
            ".L_1:\n    JUMP .L_2;\n_f:\n    JUMP (M14, I12);\n.L_2:\n    NOP;\n    JUMP .L_1;\n",
            ".L_1:\n    IF EQ JUMP .L_1;\n    CJUMP _f (DB);\n    JUMP .L_1;\n",
        ] {
            assert!(
                stops(&format!("{code}_end:\n    JUMP (M14, I12);\n")),
                "{code}"
            );
        }
        for code in [
            ".L_1:\n    IF EQ JUMP .L_2;\n    JUMP .L_1;\n.L_2:\n",
            ".L_1:\n    IF EQ RTS;\n    JUMP .L_1;\n",
            ".L_1:\n    JUMP .L_2;\n.L_2:\n    IF NE JUMP .L_1;\n",
            "_f:\n    JUMP _elsewhere;\n",
        ] {
            assert!(
                !stops(&format!("{code}_end:\n    JUMP (M14, I12);\n")),
                "{code}"
            );
        }
    }

    #[test]
    // TRLC-LINKS: REQ-SND-604
    fn an_object_becomes_an_image() {
        let top = "extern float expf(float); static float t[3] = {1, 2, 3}; static float z[5];";
        let i = image(top, "z[n & 3] += t[n & 1]; o[0][0] = expf(z[2]);").unwrap();
        assert_eq!((i.n_in, i.n_out, i.state_int, i.state_ext), (1, 1, 4, 7));
        assert_eq!(i.bss, 6);
        let names: Vec<&str> = dspx::import_names().collect();
        let used: Vec<&str> = i.imports.iter().map(|k| names[*k as usize]).collect();
        assert!(used.contains(&"_expf"), "{used:?}");
        // the loader's reference and the file format accept it
        let bytes = i.encode().unwrap();
        assert_eq!(Image::parse(&bytes).unwrap(), i);
        let (code, data) = i.relocate(0x8C100, 0xC0000, &|_| Some(0xAC000)).unwrap();
        assert_eq!(code.len(), i.code.len());
        assert_eq!(
            data[i.class_off as usize + 6],
            0x8C100 + i.data[i.class_off as usize + 6]
        );
    }

    #[test]
    // TRLC-LINKS: REQ-SND-605
    fn what_a_module_cannot_have_is_refused() {
        let e = image("extern void open(void);", "open();").unwrap_err();
        assert!(
            e.contains("open is not a function a module can call"),
            "{e}"
        );
        let ext = "__attribute__((section(\".ext\"))) float far[9] = {1};";
        assert!(image(ext, "far[n] = 1;").unwrap_err().contains("mem_alloc"));
        let none = compile("int x;", "t.c").unwrap().1;
        assert!(link(&none, 0, 0).unwrap_err().contains("module_class"));
        assert!(compile("int x", "t.c").is_err());
    }
}
