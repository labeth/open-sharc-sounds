// ENGMODEL-OWNER-UNIT: FU-SND-SOUNDC
//! The check of a module's memory accesses. The DSP has no memory protection, so a module is built
//! only when the check finds each load and store to stay inside the memory that the module interface gives
//! it, for any input, parameter value and event (`c/contract.txt`, `c/imports.c`).
//!
//! `sir-bounds` makes the check over the compiler's middle language, after the optimiser. Its word
//! "proven" is the word of a program that had faults itself: it finds many mistakes, but not every
//! one. It says nothing about a file that another program built: a module carries no proof.

use crate::control::Zone;
use crate::faust::Program;
use crate::image::FLAGS;
use crate::ui::Ui;
use crate::wrap::BLOCK_H;
use crate::Diagnostic;
use sir_bounds::analyze::{Access, AccessKind, Verdict};
use sir_bounds::config::Config;
use sir_bounds::link;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

const CONTRACT: &str = include_str!("../c/contract.txt");
const IMPORTS: &str = include_str!("../c/imports.c");
const IMPORTS_NAME: &str = "imports.c";
const ITEMS: &str = include_str!("../c/items.h");
/// Messages about one module unless all are asked for: the first places usually explain the others.
const MESSAGES: usize = 5;

// TRLC-LINKS: REQ-SND-074
fn compile(c: &str, name: &str) -> Result<sir::Module, String> {
    let mut o = sharc_cc::driver::parse_args(&FLAGS.map(String::from))?;
    o.debug = true; // (the lines of the accesses)
    o.array_marks = true;
    sharc_cc::c_to_sir(c, name, &o)
}

/// The symbols the code refers to.
// TRLC-LINKS: REQ-SND-074
fn symbols(m: &sir::Module) -> BTreeSet<&str> {
    let blocks = m.funcs.iter().flat_map(|f| &f.blocks);
    blocks
        .flat_map(|b| &b.insts)
        .filter_map(|i| match &i.imm {
            sir::Imm::Sym(name, _) => Some(name.as_str()),
            _ => None,
        })
        .collect()
}

/// The models of the imports the module uses (one that nothing calls would be held to what it
/// asks of any caller).
// TRLC-LINKS: REQ-SND-074
fn imports(module: &sir::Module, block_size: u32) -> Result<sir::Module, String> {
    let bp = if block_size == 32 {
        String::new()
    } else {
        format!("#define DSP_BLOCK {block_size}\n")
    };
    let models = compile(&format!("{bp}{BLOCK_H}\n{IMPORTS}"), IMPORTS_NAME)?;
    let used = symbols(module).into_iter();
    let used = used.filter(|name| module.func(name).is_none() && models.func(name).is_some());
    let used: Vec<String> = used
        .filter_map(|name| name.strip_prefix('_').map(String::from))
        .collect();
    link::extract_refs(models, &used)
}

/// The accesses of a module that are not proven.
#[derive(Debug, Clone, Default)]
pub struct Unproven {
    /// May leave the memory of the module: they endanger the engine and the other sounds.
    pub outside: Vec<Access>,
    /// May leave an array inside the module's own memory: they make the sound wrong.
    pub array: Vec<Access>,
    /// The check did not come to an end: then no access is proven, and none is named.
    pub unfinished: bool,
}

/// The C of a module `name` with the engine's library items modelled in it, on the same lines.
// TRLC-LINKS: REQ-SND-074
fn with_items(c: &str, name: &str) -> String {
    let Some((before, after)) = c.split_once(BLOCK_H) else {
        return c.into();
    };
    let line = (before.to_string() + BLOCK_H).matches('\n').count() + 1;
    format!("{before}{BLOCK_H}\n{ITEMS}\n#line {line} \"{name}\"\n{after}")
}

/// The accesses of a module's C that are not proven (32-sample block). The check gives up when it
/// has evaluated `steps` instructions.
// TRLC-LINKS: REQ-SND-074
pub fn unproven((c, name): (&str, &str), steps: u64) -> Result<Unproven, String> {
    unproven_block((c, name), 32, steps)
}

/// The accesses of a module's C that are not proven for the given block size (16 or 32 samples).
/// The check gives up when it has evaluated `steps` instructions.
// TRLC-LINKS: REQ-SND-074
pub fn unproven_block(
    (c, name): (&str, &str),
    block_size: u32,
    steps: u64,
) -> Result<Unproven, String> {
    let module = compile(&with_items(c, name), name)?;
    let models = imports(&module, block_size)?;
    let parts = vec![(name.into(), module), (IMPORTS_NAME.into(), models)];
    let contract_text = if block_size == 32 {
        CONTRACT.to_string()
    } else {
        CONTRACT.replace("buf=32 n=32", &format!("buf={block_size} n={block_size}"))
    };
    let mut contract = Config::parse(&contract_text, Path::new("."))?;
    contract.steps = Some(steps);
    let found = sir_bounds::analyze_module(&link::merge(parts)?, &contract)?;
    if !found.converged {
        return Ok(Unproven {
            unfinished: true,
            ..Unproven::default()
        });
    }
    let open = |a: &Access| a.kind != AccessKind::WrapCompare && a.verdict != Verdict::Proven;
    let open = found.results.into_iter().filter(open);
    let (array, outside) = open.partition(|a| a.kind == AccessKind::Array);
    Ok(Unproven {
        outside,
        array,
        unfinished: false,
    })
}

/// Why an access is not proven, as an author can act on it.
// TRLC-LINKS: REQ-SND-072
fn reason(a: &Access) -> String {
    match &a.verdict {
        _ if a.kind == AccessKind::Unmodelled => {
            "calls a function whose memory accesses are not known".into()
        }
        Verdict::Needs(all) if all.iter().all(|n| n.starts_with("A-NULL")) => {
            "uses a pointer that may be null: test it first".into()
        }
        _ if a.loc.starts_with(IMPORTS_NAME) => broken_rule(a),
        Verdict::Oob(why, _) => leaves(a.kind, why),
        _ => "may use memory that is not its own: test the index".into(),
    }
}

/// What a module does wrong in a call of the engine.
// TRLC-LINKS: REQ-SND-072
fn broken_rule(a: &Access) -> String {
    match a.kind {
        AccessKind::Array => format!("gives {} an array that may be too small", a.func),
        _ => format!("calls {} with arguments that may break its rules", a.func),
    }
}

/// Where an access may go, or what it writes.
// TRLC-LINKS: REQ-SND-072, REQ-SND-086
fn leaves(kind: AccessKind, why: &str) -> String {
    let what = match kind {
        _ if why.starts_with("writes ") => return why.into(),
        AccessKind::Array => "leave its array and use other data of the sound",
        _ => "use memory that is not its own",
    };
    format!("may {what} ({why}): test the index")
}

/// The line of an access, or for one inside a function of the engine the first line of the
/// module `name` that calls it.
// TRLC-LINKS: REQ-SND-072
fn place(a: &Access, (c, name): (&str, &str)) -> String {
    if !a.loc.starts_with(IMPORTS_NAME) {
        return a.loc.clone();
    }
    let start = format!("#line 1 \"{name}\"\n");
    let own = c.find(&start).map_or(c, |k| &c[k..]);
    let call = format!("{}(", a.func);
    let mut at = (name, 0); // the file and line that `l` is
    for l in own.lines() {
        if let Some(mark) = l.strip_prefix("#line ") {
            at = marked(mark).unwrap_or(at);
        } else if l.contains(&call) {
            break;
        } else {
            at.1 += 1;
        }
    }
    format!("{}:{}", at.0, at.1)
}

/// The file and line of `LINE "FILE"`.
// TRLC-LINKS: REQ-SND-072
fn marked(mark: &str) -> Option<(&str, u32)> {
    let (line, file) = mark.split_once(' ')?;
    Some((file.trim_matches('"'), line.parse().ok()?))
}

/// The messages of `texts`, each once: all, or the first ones and how many are left.
// TRLC-LINKS: REQ-SND-072
fn messages(texts: BTreeSet<String>, all: bool) -> Vec<Diagnostic> {
    let kept = if all { texts.len() } else { MESSAGES };
    let mut d: Vec<Diagnostic> = texts
        .iter()
        .take(kept)
        .map(|t| Diagnostic::located(t))
        .collect();
    let left = texts.len().saturating_sub(kept);
    if let Some(last) = d.last_mut().filter(|_| left > 0) {
        last.message += &format!(" (and {left} more places: soundc prove lists them)");
    }
    d
}

/// The messages about the accesses of a C module, each with its line.
// TRLC-LINKS: REQ-SND-072
pub fn in_source(open: &[Access], (c, name): (&str, &str), all: bool) -> Vec<Diagnostic> {
    let text = |a: &Access| format!("{}: {}", place(a, (c, name)), reason(a));
    messages(open.iter().map(text).collect(), all)
}

/// The names in a piece of C.
// TRLC-LINKS: REQ-SND-072
fn names(c: &str) -> impl Iterator<Item = &str> {
    c.split(|x: char| !x.is_ascii_alphanumeric() && x != '_')
        .filter(|w| w.starts_with(|x: char| x.is_ascii_alphabetic() || x == '_'))
}

/// The pieces in square brackets, without nesting them apart.
// TRLC-LINKS: REQ-SND-072
fn indices(line: &str) -> String {
    let mut depth = 0i32;
    let mut kept = String::new();
    for x in line.chars() {
        depth -= i32::from(x == ']');
        kept.push(if depth > 0 { x } else { ' ' });
        depth += i32::from(x == '[');
    }
    kept
}

/// What each variable of a Faust program's C is computed from.
// TRLC-LINKS: REQ-SND-072
fn sources(c: &str) -> BTreeMap<&str, BTreeSet<&str>> {
    let mut from: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for (to, value) in c.lines().filter_map(|l| l.split_once(" = ")) {
        let to = to.split('[').next().unwrap_or(to);
        if let Some(name) = names(to).last() {
            from.entry(name).or_default().extend(names(value));
        }
    }
    from
}

/// The part of the generated C that belongs to a program, by the class in its functions' names.
// TRLC-LINKS: REQ-SND-072
fn program_of(func: &str) -> Program {
    if func.ends_with(Program::Effect.class()) {
        Program::Effect
    } else {
        Program::Process
    }
}

/// The controls that the indices of a line depend on, by their labels.
// TRLC-LINKS: REQ-SND-072
fn controls((ui, program): (&Ui, Program), c: &str, line: &str) -> BTreeSet<String> {
    let from = sources(c);
    let within = indices(line);
    let mut seen: BTreeSet<&str> = names(&within).collect();
    let mut work: Vec<&str> = seen.iter().copied().collect();
    while let Some(next) = work.pop().map(|n| from.get(n)) {
        let new = next.into_iter().flatten().filter(|n| seen.insert(n));
        work.extend(new);
    }
    let hit = |zones: &[Zone]| {
        let mut mine = zones.iter().filter(|z| z.program == program);
        mine.any(|z| seen.contains(z.var.as_str()))
    };
    let labels = ui.labels.iter().zip(&ui.zones);
    labels
        .filter(|(_, zones)| hit(zones))
        .map(|(label, _)| format!("\"{label}\""))
        .collect()
}

/// The messages about the accesses of a Faust sound, each with the controls it depends on.
// TRLC-LINKS: REQ-SND-072
pub fn in_program(open: &[Access], (ui, c): (&Ui, &str), all: bool) -> Vec<Diagnostic> {
    let texts = open.iter().map(|a| program_text(a, ui, c));
    messages(texts.collect(), all)
}

// TRLC-LINKS: REQ-SND-072
fn program_text(a: &Access, ui: &Ui, c: &str) -> String {
    let line = a.loc.rsplit(':').next().and_then(|n| n.parse().ok());
    let text = c.lines().nth(line.unwrap_or(1usize).saturating_sub(1));
    let on = controls((ui, program_of(&a.func)), c, text.unwrap_or(""));
    let controls: Vec<String> = on.into_iter().collect();
    let on = match controls.as_slice() {
        [] => "the signal".into(),
        [one] => format!("the control {one}"),
        all => format!("the controls {}", all.join(", ")),
    };
    format!(
        "a delay or table of this sound may be used past its end, at a place that depends on {on}: limit it with min and max (generated C, {}, {}: {})",
        a.loc,
        a.func,
        reason(a)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An access of `func` at a line of the C in these tests.
    fn access(func: &str, line: u32) -> Access {
        Access {
            func: func.into(),
            loc: format!("t.c:{line}"),
            kind: AccessKind::Load,
            words: 1,
            verdict: Verdict::Oob("offset".into(), String::new()),
            detail: String::new(),
            contexts: 1,
        }
    }

    const C: &str = "dsp->fSlow0 = (float)(dsp->fHslider0) * 2.0f;
dsp->fSlow1 = dsp->fHslider1;
int iTemp0 = (int)(dsp->fSlow0 + dsp->fRec0[1]);
dsp->fRec0[0] = dsp->fRec0[1] * dsp->fSlow2;
output0[i0] = dsp->fSlow1 * ftbl0md[iTemp0];
dsp->fRec1[0] = dsp->fVec0[(dsp->IOTA0 - iTemp1) & 1023];
output0[i0] = ftbl0md[max(0, iTemp0)] + dsp->fVec0[(int)(dsp->fHslider1)];
";

    fn ui() -> Ui {
        let zone = |program, var: &str| {
            vec![Zone {
                program,
                var: var.into(),
            }]
        };
        Ui {
            labels: ["Place", "Level", "Tail"].map(String::from).to_vec(),
            zones: vec![
                zone(Program::Process, "fHslider0"),
                zone(Program::Process, "fHslider1"),
                zone(Program::Effect, "fHslider0"),
            ],
            ..Ui::default()
        }
    }

    // TRLC-LINKS: REQ-SND-072
    #[test]
    fn a_message_about_a_faust_sound_names_the_controls_behind_the_index() {
        let on = |func: &str, line: u32| {
            in_program(&[access(func, line)], (&ui(), C), false)[0]
                .message
                .clone()
        };
        assert!(on("computemd", 5).contains("depends on the control \"Place\": limit"));
        assert!(on("computefx", 5).contains("depends on the control \"Tail\":"));
        assert!(on("computemd", 6).contains("depends on the signal:"));
        assert!(on("computemd", 7).contains("the controls \"Level\", \"Place\":"));
    }

    // TRLC-LINKS: REQ-SND-072
    #[test]
    fn a_c_module_gets_one_message_for_each_place() {
        let mut open: Vec<Access> = (1..=9).map(|k| access("f", k)).collect();
        open.push(access("f", 1));
        let lines = |all| {
            let d = in_source(&open, ("", "t.c"), all);
            let last = d.last().map(|d| d.message.contains("4 more places"));
            (d.iter().map(|d| d.line).collect::<Vec<_>>(), last)
        };
        assert_eq!(lines(false), (vec![1, 2, 3, 4, 5], Some(true)));
        assert_eq!(lines(true), ((1..=9).collect(), Some(false)));
        let mut calls = access("mod_meters", 40);
        calls.loc = "imports.c:40".into();
        let place = |c: &str| {
            let d = in_source(&[calls.clone()], (c, "t.c"), false).remove(0);
            (d.file, d.line)
        };
        let c = "mod_meters(\n#line 1 \"t.c\"\nint a;\nmod_meters(v, 9u);\n";
        assert_eq!(place(c), ("t.c".into(), 2));
        let c = "#line 1 \"t.c\"\n#line 1 \"a.h\"\nint a;\nmod_meters(v, 9u);\n#line 2 \"t.c\"\nint b;\n";
        assert_eq!(place(c), ("a.h".into(), 2));
        let c = "#line 1 \"t.c\"\n#line 1 \"a.h\"\nint a;\n#line 2 \"t.c\"\nmod_meters(v, 9u);\n";
        assert_eq!(place(c), ("t.c".into(), 2));
    }

    // TRLC-LINKS: REQ-SND-074
    #[test]
    fn the_contract_knows_every_function_a_module_can_import() {
        let models = compile(&format!("{BLOCK_H}\n{IMPORTS}"), IMPORTS_NAME).unwrap();
        // (inlined into the module, so they leave no function)
        let inlined = |name: &str| ITEMS.contains(&format!("#define {name} "));
        let listed: BTreeSet<&str> = CONTRACT.split_whitespace().collect();
        // (the compiler calls its run-time helpers only after the check)
        let imports = soundpack::dspx::import_names().filter(|n| !n.starts_with("__"));
        for symbol in imports {
            let name = symbol.trim_start_matches('_');
            let known = listed.contains(name) || inlined(name) || models.func(symbol).is_some();
            assert!(known, "{name}");
        }
    }
}
