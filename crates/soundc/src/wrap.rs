// ENGMODEL-OWNER-UNIT: FU-SND-SOUNDC
//! The C of a module: block.h, Faust's programs, and the wrapper of c/ that makes them an
//! engine block, configured by the constants and tables written here.

use crate::control::Zone;
use crate::external::{self, External};
use crate::faust::{FaustOutput, Program};
use crate::member::{self, Controls};
use crate::part::Part;
use crate::source::Source;
use crate::ui::Ui;
use crate::Diagnostic;
use std::fmt::Write;

pub const BLOCK_H: &str = include_str!("../../soundpack/abi/block.h");
const PRELUDE: &str = include_str!("../c/prelude.h");
const VOICES: &str = include_str!("../c/voices.h");
const STATE: &str = include_str!("../c/state.h");
const WRAPPER: &str = include_str!("../c/wrapper.c");

const MAX_IO: u32 = soundpack::dspx::MAX_IO;

/// The C and the external words of a module.
#[derive(Debug, Default)]
pub struct Generated {
    pub c: String,
    pub state_ext: u32,
}

// TRLC-LINKS: REQ-SND-610
fn block_prefix(block_size: u32) -> String {
    if block_size == 32 {
        String::new()
    } else {
        format!("#define DSP_BLOCK {block_size}\n")
    }
}

/// A C module's text: its files and block.h in place of their includes. For a module of two parts
/// `helix_part` says which one it is.
// TRLC-LINKS: REQ-SND-611, REQ-SND-076
pub fn c_module(source: &Source, name: &str, (part, block_size): (Option<u32>, u32)) -> String {
    let source = source
        .with_includes(&format!("{name}.c"))
        .replace("#include \"block.h\"", "/* block.h */");
    let part = part.map_or(String::new(), |p| format!("#define helix_part {p}\n"));
    let bp = block_prefix(block_size);
    format!("{bp}{BLOCK_H}\n{part}{source}")
}

/// The C of a Faust module.
// TRLC-LINKS: REQ-SND-610
pub fn faust_module(
    (main, effect): (&FaustOutput, Option<&FaustOutput>),
    ui: &Ui,
    block_size: u32,
) -> Result<Generated, Diagnostic> {
    let voices = ui.nvoices.max(1);
    let w = Wrapper {
        ui,
        main: Part::new(main, Program::Process, voices)?,
        effect: match effect {
            Some(e) => Some(Part::new(e, Program::Effect, 1)?),
            None => None,
        },
        voices,
        block_size,
    };
    w.check()?;
    Ok(Generated {
        c: w.c(),
        state_ext: w.external_words(),
    })
}

struct Wrapper<'a> {
    ui: &'a Ui,
    main: Part,
    effect: Option<Part>,
    voices: u32,
    block_size: u32,
}

/// A table of the wrapper: its rows, and the constant with their number.
struct Table {
    head: &'static str,
    count: &'static str,
    rows: Vec<String>,
}

impl Table {
    // TRLC-LINKS: REQ-SND-610
    fn c(&self) -> String {
        format!(
            "#define {} {}u\n{}",
            self.count,
            self.rows.len(),
            list(self.head, &self.rows)
        )
    }
}

/// A constant table, or nothing where there is no row.
// TRLC-LINKS: REQ-SND-610
fn list(head: &str, rows: &[String]) -> String {
    if rows.is_empty() {
        return String::new();
    }
    let rows: String = rows.iter().map(|r| format!("    {r},\n")).collect();
    format!("static const {head} = {{\n{rows}}};\n")
}

// TRLC-LINKS: REQ-SND-610
fn float(x: f32) -> String {
    format!("{x:e}f")
}

impl Wrapper<'_> {
    /// Channels out of the last program, and of the module: an instrument is stereo.
    // TRLC-LINKS: REQ-SND-610
    fn outputs(&self) -> (u32, u32) {
        let last = self.effect.as_ref().unwrap_or(&self.main).n_out;
        let stereo = self.ui.nvoices > 0 && last == 1;
        (last, if stereo { 2 } else { last })
    }

    // TRLC-LINKS: REQ-SND-610
    fn check(&self) -> Result<(), Diagnostic> {
        let (i, o) = (self.main.n_in, self.outputs().1);
        if i > MAX_IO || !(1..=MAX_IO).contains(&o) {
            return Err(Diagnostic::error(format!(
                "the sound has {i} inputs and {o} outputs: at most {MAX_IO} inputs and 1 to {MAX_IO} outputs"
            )));
        }
        let voice = self.main.n_out;
        match &self.effect {
            Some(e) if voice != 1 && voice != e.n_in && (voice, e.n_in) != (2, 1) => {
                Err(Diagnostic::error(format!(
                    "effect takes {} of the {voice} channels that a voice gives",
                    e.n_in
                )))
            }
            _ => Ok(()),
        }
    }

    /// Every external array of the state, those a reset clears first.
    // TRLC-LINKS: REQ-SND-614
    fn arrays(&self) -> Vec<External> {
        let of = |part: &Part, owner, copies| -> Vec<External> {
            let ext = part.external();
            ext.map(|(name, words, clear)| External {
                member: format!("{owner}.{name}"),
                copies,
                words,
                clear,
            })
            .collect()
        };
        let mut v = of(&self.main, "s->v[k]", self.voices);
        if let Some(e) = &self.effect {
            v.extend(of(e, "s->e", 1));
        }
        v.sort_by_key(|a| !a.clear);
        v
    }

    // TRLC-LINKS: REQ-SND-614
    fn tables(&self) -> impl Iterator<Item = &crate::part::Array> {
        let effect = self.effect.iter().flat_map(|e| &e.tables);
        self.main.tables.iter().chain(effect).filter(|t| t.ext)
    }

    /// External words of a node, with the tables of the module.
    // TRLC-LINKS: REQ-SND-614
    fn external_words(&self) -> u32 {
        let state: u32 = self.arrays().iter().map(External::total).sum();
        state + self.tables().map(|t| t.words).sum::<u32>()
    }

    // TRLC-LINKS: REQ-SND-610
    fn c(&self) -> String {
        let bp = block_prefix(self.block_size);
        let mut c = format!("{bp}{BLOCK_H}{PRELUDE}{}", self.main.c());
        if let Some(e) = &self.effect {
            c.push_str(&e.c());
        }
        c.push_str(&self.constants());
        if self.ui.nvoices > 0 {
            c.push_str(VOICES);
        }
        c.push_str(STATE);
        for t in self.wrapper_tables() {
            c.push_str(&t.c());
        }
        c.push_str(&self.parameters());
        c.push_str(&self.members());
        c.push_str(&self.set_up_tables());
        c.push_str(&external::functions(&self.arrays()));
        c + WRAPPER
    }

    // TRLC-LINKS: REQ-SND-610
    fn constants(&self) -> String {
        let (last, out) = self.outputs();
        let arrays = self.arrays();
        let clears = arrays.iter().filter(|a| a.clear);
        let (clears, words) = clears.fold((0, 0), |(n, w), a| (n + a.copies, w + a.total()));
        let mut c = String::from("\n");
        for (name, x) in [
            ("NV", self.voices),
            ("VOICES", u32::from(self.ui.nvoices > 0)),
            ("FX", u32::from(self.effect.is_some())),
            ("VOICE_OUT", self.main.n_out),
            ("FX_IN", self.effect.as_ref().map_or(0, |e| e.n_in)),
            ("IN", self.main.n_in),
            ("OUT", out),
            ("TO_STEREO", u32::from(last < out)),
            ("EVENTS", self.ui.events),
            ("CLEARS", clears),
            ("EXT_WORDS", words),
            ("KEYS", self.key_zones().len() as u32),
            ("BEND_FACTOR", u32::from(self.ui.bends_by_factor())),
        ] {
            let _ = writeln!(c, "#define HX_{name} {x}u");
        }
        let _ = writeln!(c, "#define HX_KEY0 {}u", self.ui.params.len());
        let bend = member::voice(self.ui, "bend");
        let bend = bend.map_or(member::NONE.into(), |z| self.controls().number(&z));
        let _ = writeln!(c, "#define HX_BEND {bend}");
        c.push_str(&member::notes(self.ui));
        c.push_str(&member::spread(self.ui));
        let [_, low, high] = self.ui.bends.first().unwrap_or(&[0.0; 3]);
        let _ = writeln!(c, "#define HX_BEND_MIN {}", float(*low));
        let _ = writeln!(c, "#define HX_BEND_MAX {}", float(*high));
        let legato = member::voice(self.ui, "legato");
        let legato = legato.map_or("0.0f".into(), |z| format!("(s)->v[0].{}", z.var));
        let _ = writeln!(c, "#define HX_LEGATO(s) {legato}");
        c
    }

    /// The zones notes strike, each once.
    // TRLC-LINKS: REQ-SND-616
    fn key_zones(&self) -> Vec<&Zone> {
        let mut v: Vec<&Zone> = Vec::new();
        for k in &self.ui.keys {
            if !v.contains(&&k.zone) {
                v.push(&k.zone);
            }
        }
        v
    }

    // TRLC-LINKS: REQ-SND-612
    fn controls(&self) -> Controls {
        Controls::new(self.ui, &self.key_zones())
    }

    // TRLC-LINKS: REQ-SND-610
    fn wrapper_tables(&self) -> Vec<Table> {
        let ui = self.ui;
        let table = |head, count, rows| Table { head, count, rows };
        let zones = self.key_zones();
        let key = |k: &crate::ui::Key| {
            let at = zones.iter().position(|z| **z == k.zone).unwrap_or(0);
            format!("{{{}u, {at}u}}", k.note)
        };
        let controls = self.controls();
        let ctrl = |c: &crate::ui::Ctrl| {
            let (min, range) = (float(c.min), float(c.max - c.min));
            let control = controls.number(&c.zone);
            format!("{{{}u, {control}, {min}, {range}}}", c.number)
        };
        vec![
            table(
                "hx_ctrl hx_ctrls[]",
                "HX_CTRLS",
                ui.ctrls.iter().map(ctrl).collect(),
            ),
            table(
                "hx_key hx_key_map[]",
                "HX_KEY_MAP",
                ui.keys.iter().map(key).collect(),
            ),
        ]
    }

    /// Where the controls are, and the function that reads the meters.
    // TRLC-LINKS: REQ-SND-612, REQ-SND-618
    fn members(&self) -> String {
        let controls = self.controls();
        let mut c = format!("#define HX_CONTROLS {}u\n", controls.count());
        let mut place = |head, program| {
            let rows = controls.places(program);
            c.push_str(&list(head, &rows));
        };
        place("uint32_t hx_voice_at[]", Program::Process);
        if self.effect.is_some() {
            place("uint32_t hx_effect_at[]", Program::Effect);
        }
        let meters = &self.ui.meters;
        let _ = writeln!(c, "#define HX_METERS {}u", meters.len());
        if !meters.is_empty() {
            c.push_str(&member::meters(meters));
        }
        c
    }

    /// The parameters' ranges.
    // TRLC-LINKS: REQ-SND-610
    fn parameters(&self) -> String {
        let range = |p: &soundpack::module::Param| {
            let (min, max, def) = (float(p.min), float(p.max), float(p.default));
            format!("{{{min}, {max}, {def}, {}u}}", p.flags)
        };
        let ranges = Table {
            head: "blk_param hx_params[]",
            count: "HX_PARAMS",
            rows: self.ui.params.iter().map(range).collect(),
        };
        let table = if self.ui.params.is_empty() {
            "0"
        } else {
            "hx_params"
        };
        format!("{}#define HX_PARAM_TABLE {table}\n", ranges.c())
    }

    /// `hx_tables`: Faust's tables at file level, filled once for all nodes of the module.
    // TRLC-LINKS: REQ-SND-614, REQ-SND-130
    fn set_up_tables(&self) -> String {
        let mut c = String::from("HX_COLD static int hx_tables(void)\n{\n");
        for t in self.tables() {
            let (words, name) = (t.words, &t.name);
            let _ = write!(
                c,
                "    if (!mem_alloc_hot({words}u * sizeof(uint32_t), (float **)&{name}))\n        return 0;\n"
            );
        }
        c.push_str("    classInitmd(DSP_FS);\n");
        if self.effect.is_some() {
            c.push_str("    classInitfx(DSP_FS);\n");
        }
        c + "    return 1;\n}\n"
    }
}
