// ENGMODEL-OWNER-UNIT: FU-SND-SOUNDC
//! `soundc`: compiles a sound (Faust or C) to a sound module (`OHSX`, docs/sound-modules.md)
//! and measures it in the simulated ADSP-21469.
//!
//! * [`build`]: the whole way, with a [`faust::Faust`] that runs the Faust compiler.
//! * [`build_from_faust`]: from Faust's C output and JSON description, for a caller that runs
//!   Faust itself.
//!
//! Compiling C, assembling and linking run in this process; only Faust is a program of its own.

pub mod bounds;
pub mod control;
mod external;
pub mod faust;
pub mod image;
pub mod licence;
#[cfg(feature = "sim")]
pub mod measure;
mod member;
mod names;
pub mod native;
mod part;
mod polyphony;
#[cfg(feature = "sim")]
pub mod sim;
pub mod source;
mod stack;
pub mod ui;
mod wrap;

use faust::{Faust, FaustOutput, Job, Program};
use soundpack::dspx::Image;
use soundpack::licence::Provenance;
use soundpack::limits;
use soundpack::meta::Meta;
use soundpack::module::{Module, Param, Size, MAX_IR_SAMPLES, PF_IR, PF_SMOOTH};
use source::Source;
use ui::Ui;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    Error,
    Warning,
    Info,
}

/// A message about the source; line and column from 1, 0 when they do not apply.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    pub severity: Severity,
    /// The file of the source's bundle the position is in ("" for none).
    pub file: String,
    pub line: u32,
    pub col: u32,
    pub message: String,
}

/// Lines of a tool's message that are kept (an internal error goes on with a dump).
const MESSAGE_LINES: usize = 4;

impl Diagnostic {
    // TRLC-LINKS: REQ-SND-613
    pub fn new(severity: Severity, message: impl Into<String>) -> Diagnostic {
        Diagnostic {
            severity,
            file: String::new(),
            line: 0,
            col: 0,
            message: message.into(),
        }
    }

    // TRLC-LINKS: REQ-SND-613
    pub fn error(message: impl Into<String>) -> Diagnostic {
        Diagnostic::new(Severity::Error, message)
    }

    /// A tool's message, which starts with `FILE:LINE[:COL]:` when it has a position.
    // TRLC-LINKS: REQ-SND-613
    pub fn located(text: &str) -> Diagnostic {
        let kept: Vec<&str> = text.trim().lines().take(MESSAGE_LINES).collect();
        let mut d = Diagnostic::error(kept.join("\n"));
        let mut parts = text.trim().split(':');
        let file = parts.next().unwrap_or("");
        let mut number = || parts.next()?.trim().parse::<u32>().ok();
        if let Some(line) = number() {
            d.file = file.into();
            d.line = line;
            d.col = number().unwrap_or(0);
        }
        d
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    Faust,
    C,
}

/// What to build.
#[derive(Debug, Clone)]
pub struct Request {
    /// The source, with the files of ours it uses ([`source::Source::bundle`]).
    pub source: String,
    pub lang: Lang,
    /// The file's stem; the module's name when the source declares none.
    pub name: String,
    /// The UI description of a C module (`name.ui.json`).
    pub ui: Option<String>,
    /// The presets (`name.presets.json`), to be embedded.
    pub presets: Option<String>,
    /// Accept a module over the limits (it is marked `experimental`).
    pub experimental: bool,
    /// Put the source into the file, so that others can open it.
    pub include_source: bool,
    /// Measure in the simulator (needs the `sim` feature); a module that is not measured is
    /// marked `experimental`.
    pub measure: bool,
    /// Name every memory access that is not proven, not only the first ones.
    pub every_access: bool,
    /// Instructions evaluated after which the check of its memory accesses gives up. It is a count,
    /// not a time: the verdict is the same on every machine.
    pub check_steps: u64,
    /// Only check the memory accesses: no module is made.
    pub only_check: bool,
    /// Samples per process() block (32 by default; 16 for 16-sample hosts).
    pub block_size: u32,
    /// Told of each block of the measurement; it takes seconds.
    pub progress: Progress,
}

/// Blocks that were measured, and blocks in all.
pub type Progress = fn(done: usize, of: usize);

impl Request {
    // TRLC-LINKS: REQ-SND-610
    pub fn new(source: impl Into<String>, lang: Lang, name: impl Into<String>) -> Request {
        Request {
            source: source.into(),
            lang,
            name: name.into(),
            ui: None,
            presets: None,
            experimental: false,
            include_source: true,
            measure: cfg!(feature = "sim"),
            every_access: false,
            check_steps: sir_bounds::analyze::MAX_STEPS,
            only_check: false,
            block_size: Module::DEFAULT_BLOCK,
            progress: |_, _| (),
        }
    }
}

/// The result of a build; `module` and `ohx` are set when it is ok.
#[derive(Debug, Clone, Default)]
pub struct Built {
    pub ohx: Option<Vec<u8>>,
    pub module: Option<Module>,
    pub diagnostics: Vec<Diagnostic>,
    /// The memory accesses that are not proven.
    pub unproven: bounds::Unproven,
    /// The generated C and the assembly.
    pub c: String,
    pub asm: String,
}

// TRLC-LINKS: REQ-SND-610
fn check_block_size(block_size: u32) -> Result<(), Diagnostic> {
    match block_size {
        16 | 32 => Ok(()),
        n => Err(Diagnostic::error(format!(
            "block size must be 16 or 32, not {n}"
        ))),
    }
}

/// Builds a module from its source.
// ENGMODEL-LINKS: IF-SND-BUILD-API, DO-SND-MODULE-SOURCE
// TRLC-LINKS: REQ-SND-610
pub fn build(faust: &dyn Faust, req: &Request) -> Built {
    outcome(|b| {
        check_block_size(req.block_size)?;
        let source = Source::parse(&req.source).map_err(Diagnostic::error)?;
        if req.lang == Lang::C {
            return c_module(&source, req, b);
        }
        let name = slug(&req.name);
        let run = |program| {
            let job = Job {
                name: &name,
                source: &source,
                program,
            };
            faust.compile(&job).map_err(|e| Diagnostic::located(&e))
        };
        let main = run(Program::Process)?;
        let effect = match source.defines_effect() {
            true => Some(run(Program::Effect)?),
            false => None,
        };
        faust_module((&main, effect.as_ref()), req, b)
    })
}

/// Builds a module from Faust's output for [`Program::args`], for the program and the effect.
// TRLC-LINKS: REQ-SND-610
pub fn build_from_faust(main: &FaustOutput, effect: Option<&FaustOutput>, req: &Request) -> Built {
    outcome(|b| {
        check_block_size(req.block_size)?;
        faust_module((main, effect), req, b)
    })
}

/// Runs a build that notes its messages in the result and stops at a fault.
// TRLC-LINKS: REQ-SND-613
fn outcome(run: impl FnOnce(&mut Built) -> Result<Option<Module>, Diagnostic>) -> Built {
    let mut b = Built::default();
    let file = |m: &Module| {
        let file = m.to_bytes();
        file.map_err(|e| Diagnostic::error(format!("the module file: {e}")))
    };
    let made = run(&mut b).and_then(|m| Ok((m.as_ref().map(file).transpose()?, m)));
    match made {
        Ok((f, m)) => (b.ohx, b.module) = (f, m),
        Err(e) => b.diagnostics.push(e),
    }
    b
}

// TRLC-LINKS: REQ-SND-610
fn faust_module(
    (main, effect): (&FaustOutput, Option<&FaustOutput>),
    req: &Request,
    b: &mut Built,
) -> Result<Option<Module>, Diagnostic> {
    let u = Ui::from_faust(main, effect, &req.name)?;
    b.diagnostics.extend(u.notes.iter().cloned());
    let own = u.meta("license").unwrap_or("");
    licence::check(own, &u.metadata).map_err(Diagnostic::error)?;
    if size(&u)? == Size::Unit {
        let text =
            "a sound for the whole unit must be written in C: a Faust program has no helix_part";
        return Err(Diagnostic::error(text));
    }
    let g = wrap::faust_module((main, effect), &u, req.block_size)?;
    b.c = g.c.clone();
    finish(&u, (req, g.state_ext), (&[g.c], b))
}

// TRLC-LINKS: REQ-SND-611
fn c_module(source: &Source, req: &Request, b: &mut Built) -> Result<Option<Module>, Diagnostic> {
    let u = Ui::from_c(&source.text, req.ui.as_deref().unwrap_or("[]"), &req.name)?;
    b.diagnostics.extend(u.notes.iter().cloned());
    let words = u.meta("state_ext").map(|w| w.trim().parse());
    let words = words.unwrap_or(Ok(0));
    let words = words.map_err(|_| Diagnostic::error("state_ext must be a number of words"))?;
    let texts: Vec<String> = match size(&u)? {
        Size::Unit => (0..2)
            .map(|part| wrap::c_module(source, &req.name, (Some(part), req.block_size)))
            .collect(),
        _ => vec![wrap::c_module(source, &req.name, (None, req.block_size))],
    };
    b.c = texts.concat();
    finish(&u, (req, words), (&texts, b))
}

/// Checks the memory accesses of the C of each part. One that may leave the module's memory refuses
/// the module, unless it is experimental; one that may only leave an array of its own is a warning.
// TRLC-LINKS: REQ-SND-074, REQ-SND-080, REQ-SND-072
fn check_accesses(
    (u, req): (&Ui, &Request),
    (parts, b): (&[String], &mut Built),
) -> Result<(), Diagnostic> {
    let name = format!("{}.c", req.name);
    let (mut array, mut outside) = (Vec::new(), Vec::new());
    for c in parts {
        let open = bounds::unproven_block((c, &name), req.block_size, req.check_steps)
            .map_err(|e| Diagnostic::located(&e))?;
        let about = |open: &[_]| match req.lang {
            Lang::C => bounds::in_source(open, (c, &name), req.every_access),
            Lang::Faust => bounds::in_program(open, (u, c), req.every_access),
        };
        if open.unfinished {
            let text = "the check of its memory accesses gave up at its limit of steps: no fault was found, but nothing is proven either";
            add_new(&mut outside, vec![Diagnostic::error(text)]);
        }
        // (the parts share code, which is named once)
        add_new(&mut array, about(&open.array));
        add_new(&mut outside, about(&open.outside));
        b.unproven.array.extend(open.array);
        b.unproven.outside.extend(open.outside);
        b.unproven.unfinished |= open.unfinished;
    }
    let warning = |d| Diagnostic {
        severity: Severity::Warning,
        ..d
    };
    b.diagnostics.extend(array.into_iter().map(warning));
    if req.experimental {
        b.diagnostics.extend(outside.into_iter().map(warning));
        return Ok(());
    }
    let fault = outside.pop();
    b.diagnostics.extend(outside);
    fault.map_or(Ok(()), Err)
}

/// Adds the diagnostics that `to` does not have yet.
// TRLC-LINKS: REQ-SND-074, REQ-SND-080
fn add_new(to: &mut Vec<Diagnostic>, from: Vec<Diagnostic>) {
    for d in from {
        if !to.contains(&d) {
            to.push(d);
        }
    }
}

/// The assembly and the image of a C file, given with its name.
// TRLC-LINKS: REQ-SND-611, REQ-SND-078, REQ-SND-085
fn image_of(
    u: &Ui,
    (file, c): (&str, &str),
    state_ext: u32,
) -> Result<(String, Image), Diagnostic> {
    let (asm, obj) = image::compile(c, file).map_err(|e| Diagnostic::located(&e))?;
    stack::check(&asm, (c, file)).map_err(|e| Diagnostic::located(&e))?;
    let image = image::link(&obj, u.events, state_ext).map_err(Diagnostic::error)?;
    if image.has_event_function() && u.events == 0 {
        let text = "the module has an event function, but the source declares no events";
        return Err(Diagnostic::error(text));
    }
    Ok((asm, image))
}

/// Checks the memory accesses of the C of each part, compiles it, links the images and measures.
// TRLC-LINKS: REQ-SND-611, REQ-SND-076
fn finish(
    u: &Ui,
    (req, state_ext): (&Request, u32),
    (parts, b): (&[String], &mut Built),
) -> Result<Option<Module>, Diagnostic> {
    check_accesses((u, req), (parts, b))?;
    if req.only_check {
        return Ok(None);
    }
    let file = format!("{}.c", req.name);
    let images = parts.iter().map(|c| {
        let (asm, image) = image_of(u, (&file, c), state_ext)?;
        b.asm += &asm;
        Ok(image)
    });
    let images = images.collect::<Result<_, _>>()?;
    let mut m = module(images, u, req.block_size)?;
    if req.include_source {
        m.source = Some(req.source.clone().into_bytes());
    }
    m.experimental = req.experimental || !req.measure;
    if let Some(p) = &req.presets {
        if let Some(f) = m.preset_faults(p).first() {
            return Err(Diagnostic::error(format!("presets: {f}")));
        }
        m.presets = Some(p.clone());
    }
    if req.measure {
        b.diagnostics.extend(measured(&mut m, req.progress)?);
    }
    check_limits(&m, b)?;
    Ok(Some(m))
}

/// The limits of its size that a module is over, in words. A whole-unit module has those of a large
/// one on each DSP.
// TRLC-LINKS: REQ-SND-066, REQ-SND-067, REQ-SND-623, REQ-SND-076
pub fn over_limits(m: &Module) -> Vec<String> {
    let max = match m.size {
        Size::Normal => limits::NORMAL,
        Size::Large | Size::Unit => limits::LARGE,
    };
    let most = |amount: fn(&Image) -> u32| m.parts().map(amount).max().unwrap_or(0);
    let code = most(|i| i.code.len() as u32);
    let internal = most(|i| i.state_int + i.bss + i.data.len() as u32);
    let max_cycles = max.cycles * m.block_size() / Module::DEFAULT_BLOCK;
    [
        (m.cycles, max_cycles, "cycles per block"),
        (code, max.code, "instructions"),
        (internal, max.internal, "words of internal memory"),
    ]
    .iter()
    .filter(|(x, max, _)| x > max)
    .map(|(x, max, what)| format!("{x} {what}: the limit is {max}"))
    .collect()
}

/// Notes the limits the module is over; refuses it unless it is experimental.
// TRLC-LINKS: REQ-SND-623
fn check_limits(m: &Module, b: &mut Built) -> Result<(), Diagnostic> {
    let over = over_limits(m);
    if over.is_empty() {
        return Ok(());
    }
    let mut text = over.join("; ");
    if m.size == Size::Normal {
        text += " (a sound may use more if it declares helix_size \"large\"; it then needs a DSP to itself)";
    }
    if !m.experimental {
        return Err(Diagnostic::error(text));
    }
    b.diagnostics.push(Diagnostic::new(Severity::Warning, text));
    Ok(())
}

/// Measures the module and enters the cycles and the external memory it took.
#[cfg(feature = "sim")]
// TRLC-LINKS: REQ-SND-620, REQ-SND-071, REQ-SND-079
fn measured(m: &mut Module, on: Progress) -> Result<Vec<Diagnostic>, Diagnostic> {
    let r = measure::enter(m, on).map_err(Diagnostic::error)?;
    let mut notes = r.diagnostics;
    let item = r.over_item.map(|[loaded, counted]| {
        format!(
            "{loaded} cycles per block with an impulse response: the unit counts {counted}, which are the cycles without one and {} for each response",
            limits::IR_CYCLES
        )
    });
    let idle = (r.idle_max > limits::IDLE_CYCLES).then(|| {
        format!(
            "{} cycles in one call of idle: the unit has room for {} between two blocks",
            r.idle_max,
            limits::IDLE_CYCLES
        )
    });
    for text in item.into_iter().chain(idle) {
        if !m.experimental {
            return Err(Diagnostic::error(text));
        }
        notes.push(Diagnostic::new(Severity::Warning, text));
    }
    Ok(notes)
}

#[cfg(not(feature = "sim"))]
// TRLC-LINKS: REQ-SND-620
fn measured(_: &mut Module, _: Progress) -> Result<Vec<Diagnostic>, Diagnostic> {
    Err(Diagnostic::error("soundc was built without the simulator"))
}

/// `x.y.z` from a version that may lack parts (Faust programs often say "1.0").
// TRLC-LINKS: REQ-SND-610
fn semver(v: &str) -> String {
    let missing = 2usize.saturating_sub(v.matches('.').count());
    format!("{v}{}", ".0".repeat(missing))
}

/// A list with commas, without the spaces around its parts and without empty parts.
// TRLC-LINKS: REQ-SND-610
fn tags(list: &str) -> String {
    let parts: Vec<&str> = list.split(',').map(str::trim).collect();
    let named = parts.into_iter().filter(|t| !t.is_empty());
    named.collect::<Vec<_>>().join(",")
}

/// The samples of an impulse response that `helix_ir_samples` declares; 0 without one.
// TRLC-LINKS: REQ-SND-070
fn ir_samples(u: &Ui) -> Result<u32, Diagnostic> {
    let Some(text) = u.meta("helix_ir_samples") else {
        return Ok(0);
    };
    if u.params.iter().all(|p| p.flags & PF_IR == 0) {
        let m = "helix_ir_samples: no control has [resource:ir]";
        return Err(Diagnostic::error(m));
    }
    let number = text.parse().ok();
    let good = number.filter(|n| (1..=MAX_IR_SAMPLES).contains(n));
    good.ok_or_else(|| {
        let m = format!("helix_ir_samples must be 1 to {MAX_IR_SAMPLES}, not {text}");
        Diagnostic::error(m)
    })
}

/// Whether the source declares that its sound does not reach its goals yet.
// TRLC-LINKS: REQ-SND-084
fn unfinished(u: &Ui) -> Result<bool, Diagnostic> {
    match u.meta("helix_unfinished") {
        None => Ok(false),
        Some("1") if u.meta("description").is_some() => Ok(true),
        Some("1") => Err(Diagnostic::error(
            "helix_unfinished: the sound has no description, which has to say what does not work",
        )),
        Some(_) => Err(Diagnostic::error("helix_unfinished must be 1")),
    }
}

/// The size that the source declares.
// TRLC-LINKS: REQ-SND-628
fn size(u: &Ui) -> Result<Size, Diagnostic> {
    let named = Size::named(u.meta("helix_size").unwrap_or("normal"));
    named.ok_or(Diagnostic::error(
        "helix_size must be normal, large or unit",
    ))
}

/// The engine limits a value by the table in the code, the studio and the unit's screen use the
/// description: of a module in C both are written by hand. Whether the engine ramps a value is not said in
/// the description: a module in C may smooth its values itself.
// TRLC-LINKS: REQ-SND-087
fn tables_agree(image: &Image, u: &Ui) -> Result<(), Diagnostic> {
    for ((row, p), label) in image.params().iter().zip(&u.params).zip(&u.labels) {
        let [min, max, default] = [row[0], row[1], row[2]].map(f32::from_bits);
        let [flags, wanted] = [row[3], p.flags].map(|f| (f & !PF_SMOOTH) as f32);
        let fields = [
            ("min", min, p.min),
            ("max", max, p.max),
            ("the default", default, p.default),
            ("the sum of its PF_ flags", flags, wanted),
        ];
        if let Some((field, c, ui)) = fields.iter().find(|(_, c, ui)| c != ui) {
            return Err(Diagnostic::error(format!(
                "{label}: {field} is {c} in the table of module_class and {ui} in the UI description"
            )));
        }
    }
    Ok(())
}

/// The parameters as the engine runs them: with its ramps where the table of the code has them.
// TRLC-LINKS: REQ-SND-087
fn params(image: &Image, u: &Ui) -> Vec<Param> {
    let rows = image.params();
    let both = u.params.iter().zip(&rows);
    both.map(|(p, row)| Param {
        flags: row[3],
        ..*p
    })
    .collect()
}

/// The module of the linked images.
// TRLC-LINKS: REQ-SND-610
fn module(images: Vec<Image>, u: &Ui, block_size: u32) -> Result<Module, Diagnostic> {
    ui::check_size(&u.json)?;
    let count = u.params.len();
    if let Some(image) = images.iter().find(|i| i.n_params as usize != count) {
        return Err(Diagnostic::error(format!(
            "module_class has {} parameters, the UI description {count}",
            image.n_params
        )));
    }
    for image in &images {
        tables_agree(image, u)?;
    }
    let mut images = images.into_iter();
    let image = images.next().ok_or(Diagnostic::error("no image"))?;
    let (author, spdx) = (declared(u, "author")?, declared(u, "license")?);
    Ok(Module {
        class: u.class,
        emits: u.emits,
        cycles: 0,
        cycles_bound: 0,
        experimental: false,
        unfinished: unfinished(u)?,
        size: size(u)?,
        ir_samples: ir_samples(u)?,
        block_size,
        params: params(&image, u),
        ui: u.json.clone(),
        image,
        second: images.next(),
        presets: None,
        source: None,
        meta: meta(u),
        provenance: Provenance {
            spdx,
            copyright: u.meta("copyright").unwrap_or(&author).to_string(),
            author,
            title: u.name.clone(),
            notes: licence::notices(&u.metadata),
            redistributable: true,
            ..Provenance::default()
        },
        signature: None,
    })
}

/// What the source declares under `key`, which it must.
// TRLC-LINKS: REQ-SND-610
fn declared(u: &Ui, key: &str) -> Result<String, Diagnostic> {
    let missing = || Diagnostic::error(format!("the source must declare {key}"));
    u.meta(key).map(str::to_string).ok_or_else(missing)
}

/// The name, version and other text about the module.
// TRLC-LINKS: REQ-SND-610
fn meta(u: &Ui) -> Meta {
    let user_module = format!("org.openhelix.user.{}", slug(&u.name));
    let mut meta = Meta::new();
    for (k, v) in [
        ("name", u.name.as_str()),
        ("module", u.meta("helix_module").unwrap_or(&user_module)),
        ("version", &semver(u.meta("version").unwrap_or("1.0.0"))),
        ("description", u.meta("description").unwrap_or("")),
        ("tags", &tags(u.meta("tags").unwrap_or(""))),
        ("converter", "soundc"),
    ] {
        meta.set(k, v);
    }
    meta
}

/// A name as a file name and as a part of a module name.
// TRLC-LINKS: REQ-SND-610
fn slug(name: &str) -> String {
    let word = |c: char| {
        if c.is_ascii_alphanumeric() {
            c.to_ascii_lowercase()
        } else {
            '-'
        }
    };
    let s: String = name.chars().map(word).collect();
    match s.trim_matches('-') {
        "" => "sound".into(),
        s => s.into(),
    }
}
