// ENGMODEL-OWNER-UNIT: FU-SND-SOUNDC
//! Takes Faust's C apart: the structure, the tables and the functions of one program, with the
//! large arrays moved to external memory (docs/sound-modules.md §4).

use crate::faust::{FaustOutput, Program};
use crate::Diagnostic;
use std::fmt::Write;

/// Arrays of this many words are always external.
const EXTERNAL_WORDS: u32 = 4096;
/// The internal state of a node stays under this where moving arrays out can do it.
const INTERNAL_WORDS: u32 = 4096;
/// Smaller arrays never move: their access costs more than their words.
const SMALL: u32 = 64;
/// Faust writes this line before every loop.
const LOOP: &str = "\t/* C99 loop */\n";

/// A member of Faust's structure, or a table at file level.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Array {
    ty: String,
    pub name: String,
    /// 1 for a scalar.
    pub words: u32,
    /// In external memory, behind a pointer.
    pub ext: bool,
}

impl Array {
    // TRLC-LINKS: REQ-SND-614
    fn c(&self) -> String {
        let (ty, name) = (&self.ty, &self.name);
        match (self.ext, self.words) {
            (true, _) => format!("{ty} *{name};"),
            (false, 1) => format!("{ty} {name};"),
            (false, n) => format!("{ty} {name}[{n}];"),
        }
    }
}

/// One Faust program.
#[derive(Debug)]
pub struct Part {
    name: &'static str,
    /// Constants and table generators.
    head: String,
    members: Vec<Array>,
    pub tables: Vec<Array>,
    body: String,
    pub n_in: u32,
    pub n_out: u32,
}

// TRLC-LINKS: REQ-SND-610
fn unexpected(what: &str) -> Diagnostic {
    Diagnostic::error(format!("unexpected Faust output: {what}"))
}

/// `TYPE NAME[N];` or `TYPE NAME;` with a type of one word per value.
// TRLC-LINKS: REQ-SND-614
fn declaration(line: &str) -> Option<Array> {
    let d = line.trim().strip_suffix(';')?;
    let (ty, rest) = d.rsplit_once(' ')?;
    let (name, words) = match rest.split_once('[') {
        Some((n, w)) => (n, w.strip_suffix(']')?.parse().ok()?),
        None => (rest, 1),
    };
    let word = |s: &str| !s.is_empty() && s.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_');
    (word(name) && ty.split(' ').all(word)).then(|| Array {
        ty: ty.into(),
        name: name.into(),
        words,
        ext: false,
    })
}

/// The span of the function that starts with `head`, to its closing line.
// TRLC-LINKS: REQ-SND-610
fn function(c: &str, head: &str) -> Option<std::ops::Range<usize>> {
    let a = c.find(head)?;
    Some(a..a + c[a..].find("\n}\n")? + 3)
}

/// A function's text without the loops `drop` says.
// TRLC-LINKS: REQ-SND-614
fn strip_loops(f: &str, drop: impl Fn(&str) -> bool) -> String {
    let mut parts = f.split(LOOP);
    let mut out = parts.next().unwrap_or("").to_string();
    for part in parts {
        let end = part.find("\n\t}\n").map_or(part.len(), |e| e + 4);
        if !drop(&part[..end]) {
            out.push_str(LOOP);
            out.push_str(&part[..end]);
        }
        out.push_str(&part[end..]);
    }
    out
}

/// The array that a loop of Faust's clear function sets to zero, all `words` of it.
// TRLC-LINKS: REQ-SND-614
fn zeroed(l: &str) -> Option<(&str, u32)> {
    let (count, body) = l.split_once(" < ")?.1.split_once(';')?;
    let (_, store) = body.split_once("dsp->")?;
    let (name, rest) = store.split_once('[')?;
    let (_, value) = rest.split_once("] = ")?;
    let (value, rest) = value.split_once(';')?;
    let is_zero = matches!(value, "0" | "0.0f") && !rest.contains(';');
    is_zero.then_some((name, count.parse().ok()?))
}

// TRLC-LINKS: REQ-SND-610
fn channels(c: &str, name: &str, what: &str) -> Result<u32, Diagnostic> {
    let head = format!("int getNum{what}{name}(");
    let value = |a: usize| {
        let (_, r) = c[a..].split_once("return ")?;
        r.split_once(';')?.0.parse().ok()
    };
    let n = c.find(&head).and_then(value);
    n.ok_or_else(|| unexpected("no channel count"))
}

/// A line of a table generator: its object on the heap becomes a static one, and an empty
/// structure (a generator without state) gets a member, as C demands.
// TRLC-LINKS: REQ-SND-610
fn generator_line(l: &str) -> String {
    if let Some((head, call)) = l.split_once("{ return (").filter(|_| l.contains("calloc(")) {
        let ty = call.split('*').next().unwrap_or("");
        return format!("{head}{{ static {ty} s; return &s; }}\n");
    }
    let keep = l.replace("{ free(dsp); }", "{ (void)dsp; }");
    let storage = if l.starts_with("int getNum") {
        "static "
    } else {
        ""
    };
    format!("{storage}{keep}\n")
}

/// The text before the structure without its zeroed tables, and the tables.
// TRLC-LINKS: REQ-SND-614
fn split_tables(head: &str) -> (String, Vec<Array>) {
    let mut out = String::from("\n");
    let mut tables = Vec::new();
    for l in head.lines() {
        match l.strip_prefix("static ").and_then(declaration) {
            Some(t) => tables.push(t),
            None => out.push_str(&generator_line(l)),
        }
    }
    let empty = ("typedef struct {\n}", "typedef struct {\n\tint unused;\n}");
    (out.replace(empty.0, empty.1), tables)
}

/// The functions a module has: static, and those for set-up compiled for size.
// TRLC-LINKS: REQ-SND-610
fn module_functions(body: &str, name: &str) -> String {
    const UNUSED: [&str; 9] = [
        "* new",
        "void delete",
        "void metadata",
        "int getSampleRate",
        "int getNumInputs",
        "int getNumOutputs",
        "void instanceInit",
        "void init",
        "void buildUserInterface",
    ];
    const SETUP: [&str; 4] = [
        "classInit",
        "instanceResetUserInterface",
        "instanceClear",
        "instanceConstants",
    ];
    let mut b = body.to_string();
    for f in UNUSED {
        let owner = if f.starts_with('*') { name } else { "" };
        if let Some(r) = function(&b, &format!("\n{owner}{f}{name}(")) {
            b.replace_range(r.start + 1..r.end, "");
        }
    }
    let with = |b: String, f: &str, storage: &str| {
        let from = format!("\nvoid {f}{name}(");
        b.replace(&from, &format!("\n{storage} void {f}{name}("))
    };
    b = SETUP.iter().fold(b, |b, f| with(b, f, "HX_COLD static"));
    ["control", "compute"]
        .iter()
        .fold(b, |b, f| with(b, f, "static"))
}

/// Moves arrays out until the rest of `copies` structures fits: first those of
/// [`EXTERNAL_WORDS`], then the largest.
// TRLC-LINKS: REQ-SND-614
fn spill(arrays: &mut [Array], copies: u32) {
    for a in arrays.iter_mut() {
        a.ext = a.words >= EXTERNAL_WORDS;
    }
    while internal(arrays) * copies > INTERNAL_WORDS {
        let movable = arrays.iter_mut().filter(|a| !a.ext && a.words >= SMALL);
        match movable.max_by_key(|a| a.words) {
            Some(a) => a.ext = true,
            None => return,
        }
    }
}

// TRLC-LINKS: REQ-SND-614
fn internal(arrays: &[Array]) -> u32 {
    arrays.iter().map(|a| if a.ext { 1 } else { a.words }).sum()
}

/// C in which Faust fills the external `table`, a member or one at file level, only if it was given its
/// memory.
// TRLC-LINKS: REQ-SND-614
fn filled_if_given(c: &str, table: &str) -> String {
    let given = format!(", {table});");
    let line = |l: &str| match l.trim_start() {
        call if call.starts_with("fill") && call.ends_with(&given) => {
            format!("\tif ({table}) {call}\n")
        }
        _ => format!("{l}\n"),
    };
    c.lines().map(line).collect()
}

impl Part {
    /// `copies`: how many of it a node has (the voices).
    // TRLC-LINKS: REQ-SND-610
    pub fn new(o: &FaustOutput, program: Program, copies: u32) -> Result<Part, Diagnostic> {
        let name = program.class();
        const START: &str = "#include <stdlib.h>\n";
        const OPEN: &str = "typedef struct {\n";
        let a = o.c.find(START).map_or(0, |k| k + START.len());
        let z = o.c.rfind("\n#ifdef __cplusplus").unwrap_or(o.c.len());
        let c = &o.c[a..z.max(a)];
        let mark = format!("\n}} {name};\n");
        let (front, body) = c
            .split_once(&mark)
            .ok_or_else(|| unexpected("no structure"))?;
        let (head, members) = front
            .rsplit_once(OPEN)
            .ok_or_else(|| unexpected("no structure"))?;
        let member = |l: &str| declaration(l).ok_or_else(|| unexpected(l));
        let mut members: Vec<Array> = members.lines().map(member).collect::<Result<_, _>>()?;
        let (head, mut tables) = split_tables(head);
        spill(&mut members, copies);
        spill(&mut tables, 1);
        Ok(Part {
            name,
            head,
            members,
            tables,
            n_in: channels(body, name, "Inputs")?,
            n_out: channels(body, name, "Outputs")?,
            body: module_functions(body, name),
        })
    }

    /// The external arrays of the structure: (name, words, whether a reset clears it). Faust
    /// fills the others, its tables, once.
    // TRLC-LINKS: REQ-SND-614
    pub fn external(&self) -> impl Iterator<Item = (&str, u32, bool)> {
        let clear = function(&self.body, &self.clear_head()).map_or("", |r| &self.body[r]);
        let ext = self.members.iter().filter(|m| m.ext);
        ext.map(move |m| {
            let cleared = clear.contains(&format!("dsp->{}[", m.name));
            (m.name.as_str(), m.words, cleared)
        })
    }

    // TRLC-LINKS: REQ-SND-614
    fn clear_head(&self) -> String {
        format!("static void instanceClear{}(", self.name)
    }

    /// The structure and the functions, with the external arrays behind pointers.
    // TRLC-LINKS: REQ-SND-610
    pub fn c(&self) -> String {
        let table = |t: &Array| format!("static {}\n", t.c());
        let tables: String = self.tables.iter().map(table).collect();
        // scalars and pointers first (short offsets), then the arrays by size: side by side
        // those that one call clears, last those that are tables
        let zeroed = self.zeroed();
        let place = |m: &Array| match (m.ext || m.words == 1, zeroed.contains(&m)) {
            (true, _) => (0, 1),
            (false, true) => (1, m.words),
            (false, false) => (2, m.words),
        };
        let mut m: Vec<&Array> = self.members.iter().collect();
        m.sort_by_key(|m| place(m));
        let members: String = m.iter().map(|m| format!("\t{}\n", m.c())).collect();
        let (head, name, functions) = (&self.head, self.name, self.functions());
        format!("{head}{tables}typedef struct {{\n{members}}} {name};\n{functions}")
    }

    /// The internal arrays that a reset sets to zero.
    // TRLC-LINKS: REQ-SND-614
    fn zeroed(&self) -> Vec<&Array> {
        let clear = function(&self.body, &self.clear_head()).map_or("", |r| &self.body[r]);
        let loops: Vec<_> = clear.split(LOOP).filter_map(zeroed).collect();
        let whole =
            |m: &&Array| !m.ext && m.words > 1 && loops.contains(&(m.name.as_str(), m.words));
        self.members.iter().filter(whole).collect()
    }

    /// The clear function: one call for the arrays that become zero, and what is left of
    /// Faust's loops (the wrapper clears external arrays, in steps).
    // TRLC-LINKS: REQ-SND-614
    fn clear(&self, f: &str) -> String {
        let zeroed = self.zeroed();
        let elsewhere = self
            .members
            .iter()
            .filter(|m| m.ext)
            .chain(zeroed.iter().copied());
        let done: Vec<String> = elsewhere.map(|m| format!("dsp->{}[", m.name)).collect();
        let rest = strip_loops(f, |l| done.iter().any(|m| l.contains(m)));
        let words: u32 = zeroed.iter().map(|m| m.words).sum();
        match zeroed.iter().min_by_key(|m| m.words) {
            Some(first) => {
                // (the structure from there on: not `dsp->first`, which ends sooner)
                let (own, first) = (self.name, &first.name);
                let call = format!(") {{\n\tmem_zero((uint32_t *)dsp + __builtin_offsetof({own}, {first}) / sizeof(uint32_t), {words}u);\n");
                rest.replacen(") {\n", &call, 1)
            }
            None => rest,
        }
    }

    // TRLC-LINKS: REQ-SND-610
    fn functions(&self) -> String {
        let mut b = self.body.clone();
        if let Some(r) = function(&b, &self.clear_head()) {
            let f = self.clear(&b[r.clone()]);
            b.replace_range(r, &f);
        }
        for m in self.members.iter().filter(|m| m.ext) {
            b = filled_if_given(&b, &format!("dsp->{}", m.name));
        }
        for t in self.tables.iter().filter(|t| t.ext) {
            b = filled_if_given(&b, &t.name);
        }
        if let Some(r) = function(&b, &format!("static void compute{}(", self.name)) {
            let f = self.compute(&b[r.clone()]);
            b.replace_range(r, &f);
        }
        b
    }

    /// `compute` with the pointers of the external arrays in locals: the compiler then knows
    /// that stores to the state do not move them. It returns if one is missing, so that every access
    /// through them can be proven; that never happens, as `hx_init` then refuses the sound and
    /// the engine calls no other function of it. (A call there, to clear the output, would cost
    /// registers in the loop.)
    // TRLC-LINKS: REQ-SND-610, REQ-SND-130
    fn compute(&self, f: &str) -> String {
        let mut f = f.to_string();
        let mut locals = String::new();
        let mut missing = Vec::new();
        let state = self.members.iter().map(|m| (m, "dsp->", "*__restrict__"));
        let tables = self.tables.iter().map(|t| (t, "", "*"));
        for (a, prefix, pointer) in state.chain(tables).filter(|(a, ..)| a.ext) {
            let from = format!("{prefix}{}[", a.name);
            if f.contains(&from) {
                f = f.replace(&from, &format!("hx_{}[", a.name));
                let (ty, name) = (&a.ty, &a.name);
                let _ = write!(locals, "\n\t{ty} {pointer} hx_{name} = {prefix}{name};");
                missing.push(format!("!hx_{name}"));
            }
        }
        if !missing.is_empty() {
            let _ = write!(locals, "\n\tif ({}) return;", missing.join(" || "));
        }
        f.replacen(") {\n", &format!(") {{{locals}\n"), 1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // TRLC-LINKS: REQ-SND-614
    fn array(words: u32) -> Array {
        Array {
            ty: "float".into(),
            name: format!("a{words}"),
            words,
            ext: false,
        }
    }

    #[test]
    // TRLC-LINKS: REQ-SND-614
    fn large_arrays_go_to_external_memory() {
        let sizes = [3000, 1, 5000, 900, 700, 40];
        let out = |copies: u32| -> Vec<u32> {
            let mut v: Vec<Array> = sizes.iter().map(|w| array(*w)).collect();
            spill(&mut v, copies);
            let ext = v.iter().filter(|a| a.ext);
            ext.map(|a| a.words).collect()
        };
        assert_eq!(out(1), [3000, 5000]);
        assert_eq!(out(4), [3000, 5000, 900]);
        // nothing left to move: small arrays stay
        assert_eq!(out(1000), [3000, 5000, 900, 700]);
    }

    // TRLC-LINKS: REQ-SND-614
    #[test]
    fn a_table_without_memory_is_not_filled() {
        for table in ["dsp->ftbl0", "ftbl0"] {
            let fill = |t: &str| format!("fillmdSIG0(sig0, 9, {t});\n");
            let other = fill(&format!("{table}1"));
            let c = format!("f() {{\n\t{}\t{other}}}\n", fill(table));
            let guarded = format!("f() {{\n\tif ({table}) {}\t{other}}}\n", fill(table));
            assert_eq!(filled_if_given(&c, table), guarded);
        }
    }

    #[test]
    // TRLC-LINKS: REQ-SND-614
    fn declarations_of_one_word_values() {
        let a = declaration("\tfloat fVec0[2];").unwrap();
        assert_eq!((a.ty.as_str(), a.words), ("float", 2));
        assert_eq!(declaration("\tint IOTA0;").unwrap().words, 1);
        assert!(declaration("static float f[2] = {1, 2};").is_none());
    }

    #[test]
    // TRLC-LINKS: REQ-SND-610
    fn other_text_is_refused() {
        for c in ["", "typedef struct {\n\tint a:3;\n} md;\n"] {
            let o = FaustOutput {
                c: c.into(),
                json: String::new(),
            };
            assert!(Part::new(&o, Program::Process, 1).is_err());
        }
    }

    /// Faust's loop over `n` words of a member.
    // TRLC-LINKS: REQ-SND-614
    fn faust_loop(name: &str, n: u32, value: &str) -> String {
        format!("{LOOP}\t{{\n\t\tint l;\n\t\tfor (l = 0; l < {n}; l = l + 1) {{\n\t\t\tdsp->{name}[l] = {value};\n\t\t}}\n\t}}\n")
    }

    /// What becomes zero is cleared in one call and lies side by side; the rest stays.
    #[test]
    // TRLC-LINKS: REQ-SND-614
    fn one_call_clears_the_state() {
        let loops = [
            faust_loop("fRec0", 3, "0.0f"),
            faust_loop("fOne", 2, "1.0f"),
            faust_loop("fPart", 4, "0.0f"),
            faust_loop("iVec1", 2, "0"),
        ];
        let c = format!(
            "typedef struct {{\n\tfloat fTable[2];\n\tfloat fRec0[3];\n\tfloat fOne[2];\n\tfloat fPart[8];\n\tint iVec1[2];\n\tfloat fGain;\n}} md;\nint getNumInputsmd(md* dsp) {{\n\treturn 1;\n}}\nint getNumOutputsmd(md* dsp) {{\n\treturn 1;\n}}\nvoid instanceClearmd(md* dsp) {{\n{}}}\n",
            loops.concat()
        );
        let json = String::new();
        let c = Part::new(&FaustOutput { c, json }, Program::Process, 1)
            .unwrap()
            .c();
        assert!(
            c.contains("float fGain;\n\tint iVec1[2];\n\tfloat fRec0[3];\n\tfloat fTable"),
            "{c}"
        );
        let one = "{\n\tmem_zero((uint32_t *)dsp + __builtin_offsetof(md, iVec1) / sizeof(uint32_t), 5u);\n";
        assert!(c.contains(one), "{c}");
        assert!(c.contains(&loops[1]) && c.contains(&loops[2]), "{c}");
        assert!(!c.contains(&loops[0]) && !c.contains(&loops[3]), "{c}");
    }
}
