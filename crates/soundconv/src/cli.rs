// ENGMODEL-OWNER-UNIT: FU-SND-CONV
//! Command line: `soundconv <model|ir|pack|info|budget> ...`. `run` returns the text to print,
//! so the whole CLI is testable without a process.

use crate::{budget, irconv, nam, rtneural, wav};
use serde_json::{json, Value};
use soundpack::container::{Container, Kind};
use soundpack::ir::Normalisation;
use soundpack::licence::{known_spdx, LicenceClass, LicenceProblem};
use soundpack::meta::Meta;
use soundpack::model::{Activation, Arch, DType, LayerArray};
use soundpack::pack::{PackBuilder, PackHeader};
use soundpack::{Ir, Model, Pack, Provenance};
use std::path::{Path, PathBuf};

pub const USAGE: &str = "\
usage:
  soundconv model <in.nam|in.json> -o <out.ohm> LICENCE [--format nam|rtneural]
        [--sample-rate HZ] [--name NAME] [--quantize q15|q7] [--allow-unsupported] [--block N]
  soundconv ir <in.wav> -o <out.ohi> LICENCE [--max-ms MS | --max-samples N]
        [--tail-db DB | --no-tail-trim] [--lead-trim-db DB] [--fade-ms MS] [--min-phase]
        [--normalise energy|peak|none] [--gain-db DB] [--mono | --channel N] [--q15] [--name NAME]
  soundconv pack -o <out.ohp> --name NAME [--version V] [--author A] [--description D]
        [--category C] [--personal-use] <items.ohm|.ohi>...
  soundconv import <in.nam|in.json|in.wav> -o <out.ohm|out.ohi> --licence SPDX --author A
        --source-url URL [--title T] [--copyright C] [--bundle ATTRIBUTION.md] [model/ir options]
        third-party content, strict: only clearly free licences (CC0, CC-BY, MIT, BSD, ISC,
        Zlib, Unlicense, Apache-2.0, MPL-2.0, GPL/LGPL), author and source URL required, the
        input's sha256 recorded; --bundle (CC0 / CC-BY only) appends the attribution row to the
        given file for the user's own pack (no third-party content goes into this repository)
  soundconv content -o <dir>
        our factory content: the generated cab IRs (sound_ref::cabs, the light amp's cab) and
        the self-trained models (sound-bench models/), as .ohi / .ohm plus factory.ohp
  soundconv info <file.ohm|.ohi|.ohp>
  soundconv budget <file.ohm|.nam|.json> [--block N]
LICENCE (one of these is required):
  --licence SPDX-EXPRESSION | --licence-text TEXT | --personal-use
  with optional --author A --source-url U --title T --copyright C --notes N --no-redistribute
  --personal-use: no licence needed; the item is marked not for redistribution.
";

/// Parsed arguments: positionals plus `--key [value]` options.
struct Args {
    pos: Vec<String>,
    opts: Vec<(String, Option<String>)>,
}

const FLAGS: &[&str] = &[
    "--personal-use",
    "--no-redistribute",
    "--allow-unsupported",
    "--no-tail-trim",
    "--min-phase",
    "--mono",
    "--q15",
];

impl Args {
    // TRLC-LINKS: REQ-SND-332
    fn parse(a: &[String]) -> Result<Self, String> {
        let mut args = Args {
            pos: Vec::new(),
            opts: Vec::new(),
        };
        let mut rest = a.iter();
        while let Some(s) = rest.next() {
            args.take(s, &mut rest)?;
        }
        Ok(args)
    }
    /// One argument `s`; an option's value is the next of `rest`.
    // TRLC-LINKS: REQ-SND-332
    fn take(&mut self, s: &String, rest: &mut std::slice::Iter<'_, String>) -> Result<(), String> {
        if let Some(stripped) = s.strip_prefix("--") {
            let v = if FLAGS.contains(&s.as_str()) {
                None
            } else {
                Some(rest.next().ok_or(format!("{s} needs a value"))?.clone())
            };
            self.opts.push((stripped.to_string(), v));
        } else if s == "-o" {
            let v = rest.next().ok_or("-o needs a value")?;
            self.opts.push(("o".into(), Some(v.clone())));
        } else {
            self.pos.push(s.clone());
        }
        Ok(())
    }
    // TRLC-LINKS: REQ-SND-332
    fn get(&self, k: &str) -> Option<&str> {
        self.opts
            .iter()
            .rev()
            .find(|(kk, _)| kk == k)
            .and_then(|(_, v)| v.as_deref())
    }
    // TRLC-LINKS: REQ-SND-332
    fn flag(&self, k: &str) -> bool {
        self.opts.iter().any(|(kk, v)| kk == k && v.is_none())
    }
    // TRLC-LINKS: REQ-SND-332
    fn num(&self, k: &str) -> Result<Option<f64>, String> {
        self.get(k)
            .map(|v| {
                v.parse::<f64>()
                    .map_err(|_| format!("--{k}: not a number: {v}"))
            })
            .transpose()
    }
    // TRLC-LINKS: REQ-SND-332
    fn check_known(&self, known: &[&str]) -> Result<(), String> {
        for (k, _) in &self.opts {
            if !known.contains(&k.as_str()) {
                return Err(format!("unknown option --{k}\n{USAGE}"));
            }
        }
        Ok(())
    }
    // TRLC-LINKS: REQ-SND-332
    fn output(&self) -> Result<PathBuf, String> {
        self.get("o")
            .map(PathBuf::from)
            .ok_or_else(|| "missing -o <output>".into())
    }
}

const LICENCE_OPTS: &[&str] = &[
    "licence",
    "licence-text",
    "personal-use",
    "no-redistribute",
    "author",
    "source-url",
    "title",
    "copyright",
    "notes",
];

/// The provenance record the licence options describe.
// TRLC-LINKS: REQ-SND-031, REQ-SND-303
fn provenance_record(a: &Args) -> Provenance {
    let personal = a.flag("personal-use");
    let opt = |k: &str| a.get(k).unwrap_or("").to_string();
    Provenance {
        spdx: a.get("licence").unwrap_or("").trim().to_string(),
        licence_text: opt("licence-text"),
        author: opt("author"),
        source_url: opt("source-url"),
        title: opt("title"),
        copyright: opt("copyright"),
        notes: opt("notes"),
        redistributable: !personal && !a.flag("no-redistribute"),
        personal_use: personal,
    }
}

/// Refuse a record without a licence or with an invalid SPDX expression.
// TRLC-LINKS: REQ-SND-031, REQ-SND-303
fn check_licence(p: &Provenance) -> Result<(), String> {
    match p.check() {
        Ok(()) => Ok(()),
        Err(LicenceProblem::NoLicence) => Err(
            "refusing: no licence given. Pass --licence <SPDX id> or --licence-text \
                    <terms> as stated by the content's author, or --personal-use for content \
                    you may use but not share (it will be marked not for redistribution)"
                .into(),
        ),
        Err(LicenceProblem::BadSpdx(e)) => Err(format!("--licence: invalid SPDX expression: {e}")),
        Err(LicenceProblem::PersonalButRedistributable) => unreachable!(),
    }
}

/// The words of an SPDX expression (ids and operators), without parentheses.
// TRLC-LINKS: REQ-SND-303
fn spdx_words(e: &str) -> impl Iterator<Item = &str> {
    e.split(|c: char| c.is_whitespace() || c == '(' || c == ')')
        .filter(|t| !t.is_empty())
}

/// What we know about one licence id, as a warning.
// TRLC-LINKS: REQ-SND-303
fn licence_warning(id: &str) -> Option<String> {
    match known_spdx(id) {
        LicenceClass::Free => None,
        LicenceClass::Restricted => Some(format!(
            "licence {id} restricts commercial use or derivatives: recorded as given"
        )),
        LicenceClass::Unknown if !id.starts_with("LicenseRef-") => Some(format!(
            "licence id {id} is not in our short list; check it against spdx.org"
        )),
        LicenceClass::Unknown => None,
    }
}

/// Build and check the provenance record; returns it plus warnings.
// TRLC-LINKS: REQ-SND-031, REQ-SND-303
// ENGMODEL-LINKS: DO-SND-LICENCE, TR-SND-CONV-LICENCE, TR-SND-CONV-PERSONAL, TR-SND-CONV-NO-LICENCE, EVT-SND-CONV-LICENCE-GIVEN, EVT-SND-CONV-PERSONAL-USE, EVT-SND-CONV-NO-LICENCE, STATE-SND-CONV-LICENSED
fn provenance(a: &Args) -> Result<(Provenance, Vec<String>), String> {
    let p = provenance_record(a);
    check_licence(&p)?;
    let mut warn: Vec<String> = spdx_words(&p.spdx)
        .filter(|t| !["AND", "OR", "WITH"].contains(t))
        .filter_map(licence_warning)
        .collect();
    if p.personal_use {
        warn.push("personal use: the item is marked NOT FOR REDISTRIBUTION".into());
    }
    if p.author.is_empty() {
        warn.push("no --author given".into());
    }
    Ok((p, warn))
}

/// Licences `soundconv import` accepts for third-party content: free, GPL-3.0-compatible,
/// identified by SPDX id (no free-text terms, LicenseRef or exceptions).
pub const IMPORT_LICENCES: &[&str] = &[
    "CC0-1.0",
    "CC-BY-3.0",
    "CC-BY-4.0",
    "MIT",
    "BSD-2-Clause",
    "BSD-3-Clause",
    "0BSD",
    "ISC",
    "Zlib",
    "Unlicense",
    "Apache-2.0",
    "MPL-2.0",
    "GPL-2.0-or-later",
    "GPL-3.0-only",
    "GPL-3.0-or-later",
    "LGPL-2.1-or-later",
    "LGPL-3.0-or-later",
];

/// Licences under which imported content may go into a user's pack with an attribution file
/// (`--bundle`; users' own packs only: no third-party content enters this repository).
pub const BUNDLE_LICENCES: &[&str] = &["CC0-1.0", "CC-BY-3.0", "CC-BY-4.0"];

// TRLC-LINKS: REQ-SND-033
fn spdx_ids(e: &str) -> Vec<&str> {
    spdx_words(e)
        .filter(|t| !["AND", "OR"].contains(t))
        .collect()
}

/// Options `import` refuses, with the reason.
const IMPORT_REFUSED: [(&str, &str); 4] = [
    ("licence-text", "free-text terms are not accepted for import; give an SPDX id"),
    ("personal-use", "personal-use content cannot be imported; use `soundconv model/ir --personal-use` for your own unit"),
    ("no-redistribute", "imported content must be redistributable"),
    ("notes", "--notes is set by import (source sha256)"),
];

/// The `--licence` of an import: an SPDX expression of ids on the import list, no exceptions.
// TRLC-LINKS: REQ-SND-033
fn import_licence(a: &Args) -> Result<&str, String> {
    let lic = a.get("licence").map(str::trim).unwrap_or("");
    if lic.is_empty() {
        return Err("refusing: no licence. Import needs --licence with an SPDX id the content's author states".into());
    }
    soundpack::licence::validate_spdx(lic)
        .map_err(|e| format!("--licence: invalid SPDX expression: {e}"))?;
    if lic.contains(" WITH ") {
        return Err("refusing: licence exceptions (WITH) are not accepted for import".into());
    }
    if let Some(id) = spdx_ids(lic)
        .into_iter()
        .find(|id| !IMPORT_LICENCES.contains(id))
    {
        return Err(format!(
            "refusing: licence {id} is not on the import list ({})",
            IMPORT_LICENCES.join(", ")
        ));
    }
    Ok(lic)
}

/// The converting command for the input's extension.
// TRLC-LINKS: REQ-SND-033
fn import_kind(input: &Path) -> Result<&'static str, String> {
    let ext = input
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    match ext.as_str() {
        "nam" | "json" => Ok("model"),
        "wav" => Ok("ir"),
        _ => Err(format!("{}: expected .nam, .json or .wav", input.display())),
    }
}

/// `--bundle`: only CC0 / CC-BY content goes into a pack with an attribution file.
// TRLC-LINKS: REQ-SND-033
fn check_bundle(lic: &str) -> Result<(), String> {
    match spdx_ids(lic)
        .into_iter()
        .find(|id| !BUNDLE_LICENCES.contains(id))
    {
        Some(id) => Err(format!(
            "refusing to bundle: {id} content may be imported for a unit, but only CC0 / CC-BY content goes into a pack with an attribution file"
        )),
        None => Ok(()),
    }
}

/// The import's options as the converting command takes them (all but `--bundle`).
// TRLC-LINKS: REQ-SND-033
fn forwarded_opts(a: &Args) -> Vec<String> {
    let mut sub = Vec::new();
    for (k, v) in a.opts.iter().filter(|(k, _)| k != "bundle") {
        sub.push(if k == "o" {
            "-o".into()
        } else {
            format!("--{k}")
        });
        sub.extend(v.clone());
    }
    sub
}

/// A checked import: input, licence, attribution and the input's sha256.
struct Import<'a> {
    input: PathBuf,
    lic: &'a str,
    author: &'a str,
    url: &'a str,
    sha: String,
}

impl Import<'_> {
    /// The attribution table row of the imported item.
    // TRLC-LINKS: REQ-SND-033
    fn row(&self, a: &Args) -> Result<String, String> {
        let input = &self.input;
        let title = a
            .get("title")
            .unwrap_or_else(|| input.file_name().and_then(|n| n.to_str()).unwrap_or(""));
        Ok(format!(
            "| {title} | {} | {} | {} | `{}` | {} |\n",
            self.author,
            self.url,
            self.lic,
            self.sha,
            a.output()?
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("")
        ))
    }
}

/// Append `row` to the attribution file `b`, starting the file when it is new or empty.
// TRLC-LINKS: REQ-SND-033
// ENGMODEL-LINKS: DO-SND-ATTRIBUTION
fn append_attribution(b: &Path, row: &str) -> Result<(), String> {
    let mut doc = std::fs::read_to_string(b).unwrap_or_default();
    if doc.is_empty() {
        doc = "# Third-party content in this pack\n\nAdded by `soundconv import --bundle` (CC0 / CC-BY only).\n\n| title | author | source | licence | sha256 | file |\n|---|---|---|---|---|---|\n".into();
    }
    doc.push_str(row);
    write(b, doc.as_bytes())
}

/// The checks of `import` up to reading the input.
// TRLC-LINKS: REQ-SND-033
// ENGMODEL-LINKS: FLOW-SND-CONV-IMPORT, TR-SND-CONV-IMPORT, TR-SND-CONV-IMPORT-REFUSED, EVT-SND-CONV-IMPORT-ACCEPTED, EVT-SND-CONV-IMPORT-REFUSED
fn check_import(a: &Args) -> Result<Import<'_>, String> {
    let input = PathBuf::from(a.pos.get(1).ok_or("missing input file")?);
    if let Some((_, why)) = IMPORT_REFUSED
        .iter()
        .find(|(k, _)| a.opts.iter().any(|(kk, _)| kk == k))
    {
        return Err(format!("refusing: {why}"));
    }
    let lic = import_licence(a)?;
    let author = a.get("author").unwrap_or("").trim();
    let url = a.get("source-url").unwrap_or("").trim();
    if author.is_empty() || url.is_empty() {
        return Err("refusing: import needs --author and --source-url (attribution)".into());
    }
    let data = read(&input)?;
    let sha: String = soundpack::sha256::sha256(&data)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    Ok(Import {
        input,
        lic,
        author,
        url,
        sha,
    })
}

/// `import`: strict third-party import (see USAGE).
// TRLC-LINKS: REQ-SND-033
fn cmd_import(a: &Args) -> Result<String, String> {
    let im = check_import(a)?;
    let kind = import_kind(&im.input)?;
    let bundle = a.get("bundle").map(PathBuf::from);
    if bundle.is_some() {
        check_bundle(im.lic)?;
    }
    // the conversion itself: the model / ir command with the recorded sha256
    let mut sub: Vec<String> = vec![kind.into(), im.input.display().to_string()];
    sub.extend(forwarded_opts(a));
    sub.extend([
        "--notes".into(),
        format!("imported by soundconv import; source sha256 {}", im.sha),
    ]);
    let out = run(&sub)?;
    let mut text = format!("{out}source sha256 {}\n", im.sha);
    if let Some(b) = bundle {
        append_attribution(&b, &im.row(a)?)?;
        text.push_str(&format!("attribution appended to {}\n", b.display()));
    }
    Ok(text)
}

/// The self-trained models of open-helixlt-sounds (crates/sound-bench/models, provenance in
/// its README): (file name, display name, NAM JSON).
pub const FACTORY_MODELS: &[(&str, &str, &str)] = &[
    (
        "light-amp-nano",
        "Light amp (nano)",
        include_str!("../../sound-bench/models/light-amp-nano.nam"),
    ),
    (
        "light-amp-feather",
        "Light amp (feather)",
        include_str!("../../sound-bench/models/light-amp-feather.nam"),
    ),
    (
        "bass-amp-nano",
        "Tweed-style bass amp (nano)",
        include_str!("../../sound-bench/models/bass-amp-nano.nam"),
    ),
    (
        "bass-amp-feather",
        "Tweed-style bass amp (feather)",
        include_str!("../../sound-bench/models/bass-amp-feather.nam"),
    ),
    (
        "clean-amp-nano",
        "Clean high-headroom amp (nano)",
        include_str!("../../sound-bench/models/clean-amp-nano.nam"),
    ),
    (
        "clean-amp-4x7-2x3",
        "Clean high-headroom amp (4x7-2x3)",
        include_str!("../../sound-bench/models/clean-amp-4x7-2x3.nam"),
    ),
    (
        "high-gain-amp-nano",
        "High-gain amp (nano)",
        include_str!("../../sound-bench/models/high-gain-amp-nano.nam"),
    ),
];

/// The licence options of our own factory content.
const OWN: [&str; 6] = [
    "--licence",
    "GPL-3.0-or-later",
    "--author",
    "open-helixlt-sounds",
    "--copyright",
    "open-helixlt-sounds contributors",
];

/// Provenance of our own generated content.
// TRLC-LINKS: REQ-SND-340
fn own_prov(title: &str, notes: String) -> Provenance {
    Provenance {
        spdx: "GPL-3.0-or-later".into(),
        author: "open-helixlt-sounds".into(),
        copyright: "open-helixlt-sounds contributors".into(),
        title: title.into(),
        notes,
        redistributable: true,
        ..Default::default()
    }
}

/// A generated cab IR: id, display name, samples at 48 kHz, how it was made.
type GeneratedIr = (String, String, Vec<f32>, String);

// TRLC-LINKS: REQ-SND-340
fn factory_irs() -> Vec<GeneratedIr> {
    let fs = 48000.0;
    let mut irs: Vec<GeneratedIr> = sound_ref::cabs::CABS
        .iter()
        .map(|c| {
            (
                c.id.to_string(),
                c.name.to_string(),
                sound_ref::cabs::cab(c, 1024, fs),
                format!("generated by sound_ref::cabs::cab ({})", c.id),
            )
        })
        .collect();
    irs.push((
        "cab-light-amp".into(),
        "Light amp cab".into(),
        sound_ref::patch::cab_ir(1024, fs, 77),
        "generated by sound_ref::patch::cab_ir (seed 77)".into(),
    ));
    irs
}

// TRLC-LINKS: REQ-SND-340
fn kit_of(k: &sound_ref::fwdrums::KitDef) -> soundpack::Kit {
    let mut meta = Meta::new();
    meta.set("name", k.name);
    meta.set(
        "converter",
        concat!("soundconv ", env!("CARGO_PKG_VERSION")),
    );
    soundpack::Kit {
        sample_rate: 48_000,
        block_type: 50,
        params: k.params(),
        samples: k
            .one_shots()
            .into_iter()
            .map(
                |(name, note, voice, mode, samples)| soundpack::kit::KitSample {
                    name,
                    note,
                    voice,
                    mode,
                    samples,
                },
            )
            .collect(),
        meta,
        provenance: own_prov(
            k.name,
            format!(
                "rendered by sound_ref::fwdrums (the engine's drums block, type 50) from preset {}",
                k.id
            ),
        ),
    }
}

// TRLC-LINKS: REQ-SND-340
fn wavetable_of(set: &sound_ref::wavetables::WtSetDef) -> soundpack::Wavetable {
    let mut meta = Meta::new();
    meta.set("name", set.name);
    soundpack::Wavetable {
        frames: sound_ref::wavetables::FRAMES as u32,
        levels: sound_ref::wavetables::LEVELS as u32,
        len: sound_ref::wavetables::LEN as u32,
        stride: sound_ref::wavetables::STRIDE as u32,
        harmonics: sound_ref::wavetables::harmonics(0) as u32,
        data: sound_ref::wavetables::build(set),
        meta,
        provenance: own_prov(
            set.name,
            format!("generated by sound_ref::wavetables ({})", set.id),
        ),
    }
}

/// A factory preset bank: file id, display name, block type, parameter table, presets, and
/// the sound_ref module they come from.
struct BankDef {
    id: &'static str,
    name: &'static str,
    ty: u32,
    module: &'static str,
    table: &'static [sound_ref::synthpresets::Param],
    presets: &'static [sound_ref::synthpresets::PresetDef],
}

const BANKS: [BankDef; 6] = [
    BankDef {
        id: "presets-fm6",
        name: "6-operator FM presets",
        ty: sound_ref::synthpresets::SYNTH_FM6_TYPE,
        module: "synthpresets",
        table: sound_ref::synthpresets::SYNTH_FM6,
        presets: sound_ref::synthpresets::FM6_PRESETS,
    },
    BankDef {
        id: "presets-wavetable",
        name: "Wavetable synth presets",
        ty: sound_ref::synthpresets::SYNTH_WT_TYPE,
        module: "synthpresets",
        table: sound_ref::synthpresets::SYNTH_WT,
        presets: sound_ref::synthpresets::WT_PRESETS,
    },
    BankDef {
        id: "presets-photovibe",
        name: "Photocell vibe presets",
        ty: sound_ref::fxpresets::PHOTOVIBE_TYPE,
        module: "fxpresets",
        table: sound_ref::fxpresets::PHOTOVIBE,
        presets: sound_ref::fxpresets::PHOTOVIBE_PRESETS,
    },
    BankDef {
        id: "presets-rotary",
        name: "Rotary speaker presets",
        ty: sound_ref::fxpresets::ROTARY_TYPE,
        module: "fxpresets",
        table: sound_ref::fxpresets::ROTARY,
        presets: sound_ref::fxpresets::ROTARY_PRESETS,
    },
    BankDef {
        id: "presets-shimmer",
        name: "Shimmer reverb presets",
        ty: sound_ref::fxpresets::SHIMMER_TYPE,
        module: "fxpresets",
        table: sound_ref::fxpresets::SHIMMER,
        presets: sound_ref::fxpresets::SHIMMER_PRESETS,
    },
    BankDef {
        id: "presets-harmonizer",
        name: "Harmonizer presets",
        ty: sound_ref::fxpresets::HARMONIZER_TYPE,
        module: "fxpresets",
        table: sound_ref::fxpresets::HARMONIZER,
        presets: sound_ref::fxpresets::HARMONIZER_PRESETS,
    },
];

// TRLC-LINKS: REQ-SND-340, REQ-SND-343
fn bank_of(d: &BankDef) -> soundpack::PresetBank {
    let mut meta = Meta::new();
    meta.set("name", d.name);
    soundpack::PresetBank {
        block_type: d.ty,
        presets: d
            .presets
            .iter()
            .map(|p| soundpack::presetbank::BlockPreset {
                name: p.name.into(),
                category: p.category.into(),
                values: sound_ref::synthpresets::values(d.table, p),
            })
            .collect(),
        meta,
        provenance: own_prov(
            d.name,
            format!("sound_ref::{}, block type {}", d.module, d.ty),
        ),
    }
}

/// The factory content being written to `dir`: item paths and the listing so far.
struct Content {
    dir: PathBuf,
    items: Vec<String>,
    s: String,
}

impl Content {
    /// Run a converting command (`ir` / `model`) from staged `src` to `id.ext` with our
    /// licence, then remove the staged file.
    // TRLC-LINKS: REQ-SND-340
    fn convert(
        &mut self,
        cmd: [&str; 2],
        src: &Path,
        extra: Vec<String>,
    ) -> Result<PathBuf, String> {
        let [kind, ext] = cmd;
        let o = self.dir.join(format!(
            "{}.{ext}",
            src.file_stem().and_then(|x| x.to_str()).unwrap_or("")
        ));
        let mut v: Vec<String> = vec![
            kind.into(),
            src.display().to_string(),
            "-o".into(),
            o.display().to_string(),
        ];
        v.extend(OWN.iter().map(|x| x.to_string()));
        v.extend(extra);
        run(&v)?;
        std::fs::remove_file(src).ok();
        self.items.push(o.display().to_string());
        Ok(o)
    }

    // TRLC-LINKS: REQ-SND-340
    fn ir(&mut self, (id, name, h, how): GeneratedIr) -> Result<(), String> {
        let w = self.dir.join(format!("{id}.wav"));
        let ch: Vec<f64> = h.iter().map(|&v| v as f64).collect();
        let fmt = wav::WavFormat {
            rate: 48_000,
            bits: 32,
            float: true,
            extensible: false,
        };
        write(&w, &wav::write(&fmt, &[ch]))?;
        let extra = vec![
            "--name".into(),
            name.clone(),
            "--title".into(),
            name.clone(),
            "--notes".into(),
            how,
            "--no-tail-trim".into(),
        ];
        self.convert(["ir", "ohi"], &w, extra)?;
        self.s += &format!("{id}.ohi  {name}\n");
        Ok(())
    }

    // TRLC-LINKS: REQ-SND-340
    fn model(&mut self, (id, name, json): (&str, &str, &str)) -> Result<(), String> {
        let n = self.dir.join(format!("{id}.nam"));
        write(&n, json.as_bytes())?;
        let extra = vec![
            "--name".into(),
            name.to_string(),
            "--title".into(),
            name.to_string(),
            "--notes".into(),
            format!("trained by open-helixlt-sounds (sound-bench train-nam), crates/sound-bench/models/{id}.nam"),
        ];
        self.convert(["model", "ohm"], &n, extra)?;
        self.s += &format!("{id}.ohm  {name}\n");
        Ok(())
    }

    /// Write one container item `id.ext`.
    // TRLC-LINKS: REQ-SND-340
    fn item(&mut self, file: &str, bytes: Result<Vec<u8>, soundpack::Error>) -> Result<(), String> {
        let o = self.dir.join(file);
        let id = file.split('.').next().unwrap_or("");
        write(&o, &bytes.map_err(|e| format!("{id}: {e}"))?)?;
        self.items.push(o.display().to_string());
        Ok(())
    }

    // TRLC-LINKS: REQ-SND-340
    fn kits_wavetables_banks(&mut self) -> Result<(), String> {
        for k in sound_ref::fwdrums::KITS {
            let kit = kit_of(k);
            self.item(&format!("{}.ohk", k.id), kit.to_bytes())?;
            self.s += &format!("{}.ohk  {} ({} samples)\n", k.id, k.name, kit.samples.len());
        }
        for set in sound_ref::wavetables::SETS {
            self.item(&format!("{}.ohw", set.id), wavetable_of(set).to_bytes())?;
            self.s += &format!("{}.ohw  {}\n", set.id, set.name);
        }
        for d in &BANKS {
            let b = bank_of(d);
            self.item(&format!("{}.ohb", d.id), b.to_bytes())?;
            self.s += &format!("{}.ohb  {} ({} presets)\n", d.id, d.name, b.presets.len());
        }
        Ok(())
    }

    /// Factory patches (crate::patches), referring to the items so far by item id.
    // TRLC-LINKS: REQ-SND-340, REQ-SND-341
    fn patches(&mut self) -> Result<(), String> {
        let mut ids = crate::patches::Items::new();
        for it in &self.items {
            let path = Path::new(it);
            let stem = path
                .file_stem()
                .and_then(|x| x.to_str())
                .unwrap_or("")
                .to_string();
            let h = soundpack::sha256::sha256(&read(path)?);
            ids.insert(stem, h[..16].try_into().unwrap());
        }
        for (id, patch) in crate::patches::factory(&ids)? {
            let o = self.dir.join(format!("{id}.ohr"));
            write(&o, &patch.encode().map_err(|e| format!("{id}: {e}"))?)?;
            self.s.push_str(&format!("{id}.ohr  {}\n", patch.name));
            self.items.push(o.display().to_string());
        }
        Ok(())
    }

    /// `factory.ohp` with every item.
    // TRLC-LINKS: REQ-SND-340
    fn pack(self) -> Result<String, String> {
        let p = self.dir.join("factory.ohp");
        let mut v: Vec<String> = vec![
            "pack".into(),
            "-o".into(),
            p.display().to_string(),
            "--name".into(),
            "open-helixlt-sounds factory".into(),
            "--author".into(),
            "open-helixlt-sounds".into(),
            "--description".into(),
            "Generated cab IRs, self-trained amp models and synthesised drum kits (GPL-3.0-or-later)"
                .into(),
        ];
        v.extend(self.items);
        Ok(self.s + &run(&v)?)
    }
}

/// `content -o DIR`: builds our factory content through the same commands as user content.
// TRLC-LINKS: REQ-SND-340
// ENGMODEL-LINKS: FLOW-SND-CONV-FACTORY
fn cmd_content(a: &Args) -> Result<String, String> {
    a.check_known(&["o"])?;
    let dir = a.output()?;
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let mut c = Content {
        dir,
        items: Vec::new(),
        s: String::new(),
    };
    for ir in factory_irs() {
        c.ir(ir)?;
    }
    for &m in FACTORY_MODELS {
        c.model(m)?;
    }
    c.kits_wavetables_banks()?;
    c.patches()?;
    c.pack()
}

// TRLC-LINKS: REQ-SND-030
fn read(path: &Path) -> Result<Vec<u8>, String> {
    std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))
}

// TRLC-LINKS: REQ-SND-030
fn write(path: &Path, data: &[u8]) -> Result<(), String> {
    std::fs::write(path, data).map_err(|e| format!("{}: {e}", path.display()))
}

/// Activations the runtime implements (sound-dsp: tanh/fasttanh share one approximation).
// TRLC-LINKS: REQ-SND-322
fn runtime_supports(a: Activation) -> bool {
    use Activation::*;
    matches!(
        a,
        Identity | Tanh | FastTanh | HardTanh | ReLU | LeakyReLU | Sigmoid
    )
}

/// A model file as read: its path and text.
struct ModelFile<'a> {
    path: &'a Path,
    text: &'a str,
}

/// `nam` or `rtneural`, from the JSON's top-level keys.
// TRLC-LINKS: REQ-SND-320, REQ-SND-321
fn detect_format(f: &ModelFile<'_>) -> Result<&'static str, String> {
    let v: Value = serde_json::from_str(f.text).map_err(|e| format!("not valid JSON: {e}"))?;
    if v.get("architecture").is_some() && v.get("weights").is_some() {
        return Ok("nam");
    }
    if v.get("layers").is_some() && v.get("in_shape").is_some() {
        return Ok("rtneural");
    }
    Err(format!(
        "{}: neither a .nam file nor an RTNeural/AIDA-X model (use --format)",
        f.path.display()
    ))
}

/// `--sample-rate` replaces a `.nam` file's rate (with a warning).
// TRLC-LINKS: REQ-SND-320
fn override_nam_rate(im: &mut nam::Imported, a: &Args) -> Result<(), String> {
    if let Some(sr) = a.num("sample-rate")? {
        im.warnings.push(format!(
            "--sample-rate overrides the file's {}",
            im.model.header.sample_rate
        ));
        im.model.header.sample_rate = sr as f32;
    }
    Ok(())
}

// TRLC-LINKS: REQ-SND-320, REQ-SND-321
fn import_model(f: &ModelFile<'_>, a: &Args, p: Provenance) -> Result<nam::Imported, String> {
    let fmt = match a.get("format") {
        Some(fmt) => fmt.to_string(),
        None => detect_format(f)?.to_string(),
    };
    match fmt.as_str() {
        "nam" => {
            let mut im = nam::import(f.text, p)?;
            override_nam_rate(&mut im, a)?;
            Ok(im)
        }
        "rtneural" | "aidax" => Ok(rtneural::import(
            f.text,
            p,
            a.num("sample-rate")?.unwrap_or(48_000.0) as f32,
        )?),
        other => Err(format!("unknown --format {other}")),
    }
}

/// Refuse an activation the runtime lacks (unless `allow`); warn about a gated array.
// TRLC-LINKS: REQ-SND-322, REQ-SND-327
fn check_array(arr: &LayerArray, allow: bool, warn: &mut Vec<String>) -> Result<(), String> {
    if !runtime_supports(arr.activation) && !allow {
        return Err(format!(
            "activation {} is not implemented by the runtime (pass --allow-unsupported to convert anyway)",
            arr.activation.name()
        ));
    }
    if arr.gated {
        warn.push("gated WaveNet: runs in the reference implementation; DSP kernel pending".into());
    }
    Ok(())
}

/// Refuse activations the runtime lacks (unless `--allow-unsupported`); warn about kernels
/// that are not on the DSP yet.
// TRLC-LINKS: REQ-SND-322, REQ-SND-327
fn runtime_checks(m: &Model, a: &Args, warn: &mut Vec<String>) -> Result<(), String> {
    let allow = a.flag("allow-unsupported");
    match &m.arch {
        Arch::WaveNet(w) => w
            .arrays
            .iter()
            .try_for_each(|arr| check_array(arr, allow, warn)),
        Arch::Gru(_) => {
            warn.push(
                "GRU: reference only, not yet runnable on the DSP (sound_dsp::gru pending)".into(),
            );
            Ok(())
        }
        _ => Ok(()),
    }
}

/// The file name of `input`, as metadata.
// TRLC-LINKS: REQ-SND-326
fn file_name(input: &Path) -> String {
    input
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default()
}

// TRLC-LINKS: REQ-SND-326
fn file_stem(input: &Path) -> String {
    input
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default()
}

/// Source file, its sha256 and the converter, after the name.
// TRLC-LINKS: REQ-SND-326
fn set_source_meta(meta: &mut Meta, input: &Path, bytes: &[u8]) {
    meta.set("source_file", &file_name(input));
    meta.set(
        "source_sha256",
        &soundpack::sha256::hex(&soundpack::sha256::sha256(bytes)),
    );
    meta.set(
        "converter",
        concat!("soundconv ", env!("CARGO_PKG_VERSION")),
    );
}

/// `--quantize q15|q7`: per-row quantised matrices of 64 elements or more.
// TRLC-LINKS: REQ-SND-325
fn quantize(m: Model, a: &Args, warn: &mut Vec<String>) -> Result<Model, String> {
    let Some(q) = a.get("quantize") else {
        return Ok(m);
    };
    let dt = match q {
        "q15" => DType::Q15Row,
        "q7" => DType::Q7Row,
        _ => return Err(format!("--quantize {q}: use q15 or q7")),
    };
    warn.push(format!(
        "quantised weights ({q}) save storage only: the loader expands them to f32 (the DSP has no integer SIMD MAC)"
    ));
    Ok(m.quantized(dt, 64))
}

/// Keep a sound-bench measurement with the model (without the local file path).
// TRLC-LINKS: REQ-SND-326, REQ-SND-330
fn keep_measurement(m: &mut Model, measured: &Measured) {
    let Some(Ok(j)) = measured else {
        return;
    };
    if let Ok(Value::Object(mut o)) = serde_json::from_str::<Value>(j) {
        o.remove("name");
        m.meta.set("sound_bench", &Value::Object(o).to_string());
    }
}

// TRLC-LINKS: REQ-SND-303, REQ-SND-327
fn warnings_text(warn: &[String]) -> String {
    warn.iter().map(|w| format!("warning: {w}\n")).collect()
}

const MODEL_OPTS: [&str; 7] = [
    "o",
    "format",
    "sample-rate",
    "name",
    "quantize",
    "allow-unsupported",
    "block",
];

/// The model as converted from `input`, with the warnings so far.
// TRLC-LINKS: REQ-SND-030, REQ-SND-320, REQ-SND-321
// ENGMODEL-LINKS: TR-SND-CONV-CONVERT, TR-SND-CONV-REJECT, EVT-SND-CONV-INPUT-CONVERTED, EVT-SND-CONV-INPUT-REJECTED, STATE-SND-CONV-CONVERTED, IF-REF-RTNEURAL-FORMAT, DO-SND-RTNEURAL-MODEL
fn convert_model(a: &Args, input: &Path) -> Result<(Model, Vec<String>), String> {
    let (p, mut warn) = provenance(a)?;
    let bytes = read(input)?;
    let text = String::from_utf8(bytes.clone()).map_err(|_| "model file is not UTF-8 text")?;
    let f = ModelFile {
        path: input,
        text: &text,
    };
    let mut im = import_model(&f, a, p)?;
    warn.append(&mut im.warnings);
    let mut m = im.model;
    runtime_checks(&m, a, &mut warn)?;
    if let Some(n) = a.get("name") {
        m.meta.set("name", n);
    }
    if m.meta.get("name").is_none() {
        m.meta.set("name", &file_stem(input));
    }
    set_source_meta(&mut m.meta, input, &bytes);
    let m = quantize(m, a, &mut warn)?;
    Ok((m, warn))
}

// TRLC-LINKS: REQ-SND-030
// ENGMODEL-LINKS: STATE-SND-CONV-REQUESTED, TR-SND-CONV-WRITE, EVT-SND-CONV-ITEM-WRITTEN, STATE-SND-CONV-WRITTEN, DO-SND-CONTENT-ITEM
fn cmd_model(a: &Args) -> Result<String, String> {
    let mut known = LICENCE_OPTS.to_vec();
    known.extend(MODEL_OPTS);
    a.check_known(&known)?;
    let input = PathBuf::from(a.pos.get(1).ok_or("missing input file")?);
    let out = a.output()?;
    let (mut m, warn) = convert_model(a, &input)?;
    let block = a.num("block")?.unwrap_or(64.0) as usize;
    let measured = budget::sound_bench(&input, block);
    keep_measurement(&mut m, &measured);
    let data = m.to_bytes().map_err(|e| e.to_string())?;
    write(&out, &data)?;
    let est = budget::analytic(&m, block);
    let mut s = warnings_text(&warn);
    s += &format!(
        "wrote {} ({} bytes): {} {}, {} parameters, receptive field {} samples, {} Hz\n",
        out.display(),
        data.len(),
        m.arch.name(),
        m.meta.get("name").unwrap_or(""),
        m.param_count(),
        m.arch.receptive_field(),
        m.header.sample_rate
    );
    s += &budget_text(&est, Some(measured));
    Ok(s)
}

type Measured = Option<Result<String, String>>;

// TRLC-LINKS: REQ-SND-330
fn budget_text(e: &budget::Estimate, measured: Option<Measured>) -> String {
    let mut s = format!(
        "budget (analytic): {:.0} MAC/sample, {:.0} nonlinearities/sample, weights {} B, state {} B, ~{:.1} % of one DSP at 48 kHz (rough guide)\n",
        e.macs_per_sample, e.nonlinear_per_sample, e.weight_bytes, e.state_bytes, e.pct_dsp_guess
    );
    if let Some(m) = measured {
        match m {
            None => {
                s += "budget (measured): sound-bench not found (set SOUND_BENCH or install it)\n"
            }
            Some(Ok(j)) => s += &format!("budget (sound-bench): {j}\n"),
            Some(Err(e)) => s += &format!("budget (sound-bench): {e}\n"),
        }
    }
    s
}

// TRLC-LINKS: REQ-SND-324
fn normalisation(n: &str) -> Result<Normalisation, String> {
    match n {
        "energy" => Ok(Normalisation::Energy),
        "peak" => Ok(Normalisation::Peak),
        "none" => Ok(Normalisation::None),
        n => Err(format!("--normalise {n}: use energy, peak or none")),
    }
}

/// Milliseconds at 48 kHz as samples.
// TRLC-LINKS: REQ-SND-324
fn ms(v: f64) -> usize {
    (v * 48.0).round() as usize
}

/// The length options: `--max-ms`, `--max-samples` (the later wins), tail trim.
// TRLC-LINKS: REQ-SND-324
fn length_options(a: &Args, opt: &mut irconv::IrOptions) -> Result<(), String> {
    if let Some(v) = a.num("max-ms")? {
        opt.max_length = ms(v);
    }
    if let Some(v) = a.num("max-samples")? {
        opt.max_length = v as usize;
    }
    if a.flag("no-tail-trim") {
        opt.tail_db = None;
    } else if let Some(v) = a.num("tail-db")? {
        opt.tail_db = Some(v);
    }
    Ok(())
}

// TRLC-LINKS: REQ-SND-324
fn ir_options(a: &Args) -> Result<irconv::IrOptions, String> {
    let mut opt = irconv::IrOptions::default();
    length_options(a, &mut opt)?;
    opt.lead_trim_db = a.num("lead-trim-db")?;
    opt.fade_length = a.num("fade-ms")?.map_or(0, ms);
    opt.minimum_phase = a.flag("min-phase");
    opt.normalisation = normalisation(a.get("normalise").unwrap_or("energy"))?;
    opt.gain_db = a.num("gain-db")?.unwrap_or(0.0);
    opt.mono = a.flag("mono");
    opt.channel = a.num("channel")?.map(|c| c as usize);
    opt.q15 = a.flag("q15");
    Ok(opt)
}

/// What the IR conversion changed, as printed.
// TRLC-LINKS: REQ-SND-324
fn ir_details(r: &irconv::IrReport, w: &wav::Wav, opt: &irconv::IrOptions) -> String {
    let mut s = format!(
        "source: {} Hz, {} samples, {}-bit {}; resampled to {} samples\n",
        r.source_rate,
        r.source_length,
        w.bits,
        if w.float { "float" } else { "PCM" },
        r.resampled_length
    );
    if r.leading_trim > 0 {
        s += &format!("leading silence removed: {} samples\n", r.leading_trim);
    }
    s += &if r.loss_db.is_finite() {
        format!(
            "trim energy loss: {:.4} % of the energy ({:.1} dB below the total)\n",
            100.0 * (1.0 - r.kept_energy),
            r.loss_db
        )
    } else {
        "trim energy loss: none\n".to_string()
    };
    s += &format!(
        "gain applied: {:+.2} dB ({:?} normalisation)\n",
        r.applied_gain_db, opt.normalisation
    );
    s
}

const IR_OPTS: [&str; 14] = [
    "o",
    "max-ms",
    "max-samples",
    "tail-db",
    "no-tail-trim",
    "lead-trim-db",
    "fade-ms",
    "min-phase",
    "normalise",
    "gain-db",
    "mono",
    "channel",
    "q15",
    "name",
];

// TRLC-LINKS: REQ-SND-030, REQ-SND-324
// ENGMODEL-LINKS: STATE-SND-CONV-REQUESTED, TR-SND-CONV-WRITE, STATE-SND-CONV-WRITTEN, DO-SND-CONTENT-ITEM
fn cmd_ir(a: &Args) -> Result<String, String> {
    let mut known = LICENCE_OPTS.to_vec();
    known.extend(IR_OPTS);
    a.check_known(&known)?;
    let input = PathBuf::from(a.pos.get(1).ok_or("missing input file")?);
    let out = a.output()?;
    let (p, warn) = provenance(a)?;
    let bytes = read(&input)?;
    let w = wav::parse(&bytes).map_err(|e| e.to_string())?;
    let opt = ir_options(a)?;
    let mut meta = Meta::new();
    meta.set("name", a.get("name").unwrap_or(&file_stem(&input)));
    set_source_meta(&mut meta, &input, &bytes);
    let labels = irconv::Labels {
        meta,
        provenance: p,
    };
    let (ir, r) = irconv::convert(&w, &opt, labels)?;
    let data = ir.to_bytes().map_err(|e| e.to_string())?;
    write(&out, &data)?;
    let mut s = warnings_text(&warn);
    s += &format!(
        "wrote {} ({} bytes): {} ch, {} samples ({:.1} ms) at 48 kHz\n",
        out.display(),
        data.len(),
        r.channels,
        r.length,
        r.length as f64 / 48.0
    );
    s += &ir_details(&r, &w, &opt);
    Ok(s)
}

/// A pack item as `pack` adds it: display name, default category, redistributable flag.
struct PackItem {
    name: String,
    category: &'static str,
    redistributable: bool,
    patch: bool,
}

// TRLC-LINKS: REQ-SND-308
fn named(meta: &Meta, f: &str) -> String {
    meta.get("name").unwrap_or(f).to_string()
}

/// A module's name, class (its category) and flag.
// TRLC-LINKS: REQ-SND-600
fn module_item(m: &soundpack::Module, f: &str) -> (String, &'static str, bool) {
    let class = soundpack::module::class_name(m.class).unwrap_or("");
    (named(&m.meta, f), class, m.provenance.redistributable)
}

/// A container item's name (its metadata, else the file name), category and flag.
// TRLC-LINKS: REQ-SND-308
fn container_item(f: &str, c: &Container<'_>) -> Result<PackItem, String> {
    let (name, category, redistributable) = match c.kind {
        Kind::Model => Model::from_container(c)
            .map(|m| (named(&m.meta, f), "amp", m.provenance.redistributable)),
        Kind::Ir => {
            Ir::from_container(c).map(|i| (named(&i.meta, f), "cab", i.provenance.redistributable))
        }
        Kind::Kit => soundpack::Kit::from_container(c)
            .map(|k| (named(&k.meta, f), "drums", k.provenance.redistributable)),
        Kind::Wavetable => soundpack::Wavetable::from_container(c)
            .map(|w| (named(&w.meta, f), "wavetable", w.provenance.redistributable)),
        Kind::PresetBank => soundpack::PresetBank::from_container(c)
            .map(|b| (named(&b.meta, f), "presets", b.provenance.redistributable)),
        Kind::Module => soundpack::Module::from_bytes(c.bytes).map(|m| module_item(&m, f)),
        Kind::Pack | Kind::Patch => Err(soundpack::Error::Invalid("pack item kind")),
    }
    .map_err(|e| format!("{f}: {e}"))?;
    Ok(PackItem {
        name,
        category,
        redistributable,
        patch: false,
    })
}

// TRLC-LINKS: REQ-SND-308
fn pack_item(f: &str, bytes: &[u8]) -> Result<PackItem, String> {
    if bytes.starts_with(&soundpack::ohpr::MAGIC) {
        let p = soundpack::ohpr::Patch::decode(bytes).map_err(|e| format!("{f}: {e}"))?;
        return Ok(PackItem {
            name: p.name,
            category: "patch",
            redistributable: true,
            patch: true,
        });
    }
    let c = Container::parse(bytes).map_err(|e| format!("{f}: {e}"))?;
    container_item(f, &c)
}

/// Add file `f` to the pack; returns its listing line.
// TRLC-LINKS: REQ-SND-308
// ENGMODEL-LINKS: TR-SND-PACK-BUILD-REFUSE-NFR
fn add_item(b: &mut PackBuilder, f: &str, a: &Args) -> Result<String, String> {
    let bytes = read(&PathBuf::from(f))?;
    let it = pack_item(f, &bytes)?;
    if !it.redistributable && !a.flag("personal-use") {
        return Err(format!(
            "{f} is not for redistribution; pass --personal-use to build a personal pack (marked not for redistribution)"
        ));
    }
    let id = b
        .add(
            bytes,
            soundpack::pack::ItemMeta {
                name: &it.name,
                category: a.get("category").unwrap_or(it.category),
                tags: "",
            },
        )
        .map_err(|e| format!("{f}: {e}"))?;
    Ok(if it.patch {
        format!("{id}  {}  (patch)\n", it.name)
    } else {
        format!("  {id}  {}\n", it.name)
    })
}

// TRLC-LINKS: REQ-SND-308
// ENGMODEL-LINKS: STATE-SND-PACK-BUILD-NEW, TR-SND-PACK-BUILD-START, TR-SND-PACK-BUILD-START-PERSONAL, EVT-SND-PACK-START, EVT-SND-PACK-START-PERSONAL, TR-SND-PACK-BUILD-REFUSE-EMPTY, EVT-SND-PACK-BUILD-REQ, STATE-SND-PACK-BUILD-REFUSED
fn cmd_pack(a: &Args) -> Result<String, String> {
    a.check_known(&[
        "o",
        "name",
        "version",
        "author",
        "description",
        "category",
        "personal-use",
    ])?;
    let out = a.output()?;
    let name = a.get("name").ok_or("missing --name")?;
    let mut b = PackBuilder::new(PackHeader {
        name: name.into(),
        version: a.get("version").unwrap_or("1.0.0").into(),
        author: a.get("author").unwrap_or("").into(),
        description: a.get("description").unwrap_or("").into(),
    });
    if a.pos.len() < 2 {
        return Err("no items given".into());
    }
    let mut s = String::new();
    for f in &a.pos[1..] {
        s += &add_item(&mut b, f, a)?;
    }
    let data = b.build();
    write(&out, &data)?;
    let p = Pack::parse(&data).map_err(|e| e.to_string())?;
    Ok(format!(
        "wrote {} ({} bytes, {} items{})\n{s}",
        out.display(),
        data.len(),
        p.entries.len(),
        if p.not_for_redistribution {
            ", NOT FOR REDISTRIBUTION"
        } else {
            ""
        }
    ))
}

// TRLC-LINKS: REQ-SND-331
fn prov_json(p: &Provenance) -> Value {
    json!({"spdx": p.spdx, "licence_text": p.licence_text, "author": p.author,
           "source_url": p.source_url, "title": p.title, "copyright": p.copyright,
           "notes": p.notes, "redistributable": p.redistributable, "personal_use": p.personal_use})
}

// TRLC-LINKS: REQ-SND-331
fn meta_json(m: &Meta) -> Value {
    Value::Object(
        m.entries
            .iter()
            .map(|(k, v)| (k.clone(), json!(v)))
            .collect(),
    )
}

// TRLC-LINKS: REQ-SND-331
fn f(x: f32) -> Value {
    if x.is_finite() {
        json!(x)
    } else {
        Value::Null
    }
}

// TRLC-LINKS: REQ-SND-331
pub fn model_json(m: &Model) -> Value {
    json!({"kind": "model", "architecture": m.arch.name(), "sample_rate": m.header.sample_rate,
        "parameters": m.param_count(), "receptive_field": m.arch.receptive_field(),
        "control_inputs": m.arch.control_inputs(), "weight_bytes": m.weight_bytes(),
        "input_gain_db": m.header.input_gain_db, "output_gain_db": m.header.output_gain_db,
        "input_level_dbu": f(m.header.input_level_dbu), "output_level_dbu": f(m.header.output_level_dbu),
        "loudness_db": f(m.header.loudness_db), "gain": f(m.header.gain_heuristic),
        "meta": meta_json(&m.meta), "licence": prov_json(&m.provenance)})
}

// TRLC-LINKS: REQ-SND-331
pub fn ir_json(i: &Ir) -> Value {
    json!({"kind": "ir", "sample_rate": i.header.sample_rate, "channels": i.channels.len(),
        "length": i.len(), "phase": format!("{:?}", i.header.phase),
        "normalisation": format!("{:?}", i.header.normalisation),
        "applied_gain_db": i.header.applied_gain_db, "kept_energy": i.header.kept_energy,
        "source_rate": i.header.source_rate, "meta": meta_json(&i.meta), "licence": prov_json(&i.provenance)})
}

// TRLC-LINKS: REQ-SND-331
pub fn wt_json(w: &soundpack::Wavetable) -> Value {
    json!({"kind": "wavetable", "frames": w.frames, "levels": w.levels, "len": w.len,
           "stride": w.stride, "harmonics": w.harmonics, "meta": meta_json(&w.meta),
           "licence": prov_json(&w.provenance)})
}

// TRLC-LINKS: REQ-SND-331
pub fn patch_json(p: &soundpack::ohpr::Patch) -> Value {
    let hex = |b: &[u8; 16]| soundpack::sha256::hex(b);
    let blk = |b: &soundpack::ohpr::Block| {
        json!({"type": format!("0x{:04x}", b.type_id), "dsp": b.dsp, "on": b.on,
               "item": if b.item == [0; 16] { Value::Null } else { json!(hex(&b.item)) },
               "params": b.params})
    };
    json!({"kind": "patch", "name": p.name, "mode": format!("{:?}", p.mode).to_lowercase(),
           "layers": p.layers, "tempo": p.tempo,
           "chain": p.chain.iter().map(blk).collect::<Vec<_>>(),
           "synth_engine": p.synth_engine.as_ref().map(blk),
           "synth_fx": p.synth_fx.iter().map(blk).collect::<Vec<_>>(),
           "drum_kit": p.kit.as_ref().map(blk),
           "patterns": p.patterns.len()})
}

// TRLC-LINKS: REQ-SND-331
pub fn bank_json(b: &soundpack::PresetBank) -> Value {
    let presets: Vec<Value> = b
        .presets
        .iter()
        .map(|p| {
            json!({"name": p.name, "category": p.category, "count": p.values.len(),
                        "values": p.values.iter().map(|&x| f(x)).collect::<Vec<_>>()})
        })
        .collect();
    json!({"kind": "preset_bank", "block_type": b.block_type, "presets": presets,
           "meta": meta_json(&b.meta), "licence": prov_json(&b.provenance)})
}

// TRLC-LINKS: REQ-SND-331
pub fn kit_json(k: &soundpack::Kit) -> Value {
    let samples: Vec<Value> = k
        .samples
        .iter()
        .map(|s| {
            json!({"name": s.name, "note": s.note, "voice": s.voice, "mode": s.mode,
                        "length": s.samples.len()})
        })
        .collect();
    json!({"kind": "kit", "sample_rate": k.sample_rate, "block_type": k.block_type,
           "params": k.params.iter().map(|&x| f(x)).collect::<Vec<_>>(), "samples": samples,
           "meta": meta_json(&k.meta), "licence": prov_json(&k.provenance)})
}

// TRLC-LINKS: REQ-SND-600
fn module_json(m: &soundpack::Module) -> Value {
    let (i, last) = (&m.image, m.second.as_ref().unwrap_or(&m.image));
    json!({"kind": "module", "class": soundpack::module::class_name(m.class),
           "n_in": i.n_in, "n_out": last.n_out, "params": m.params.len(), "events": i.events,
           "emits": m.emits, "state_int": i.state_int, "state_ext": i.state_ext,
           "cycles": m.cycles, "cycles_bound": m.cycles_bound, "code_words48": i.code.len(),
           "signed": m.signature.is_some(), "meta": meta_json(&m.meta),
           "licence": prov_json(&m.provenance)})
}

/// One pack item's details (null when it does not read).
// TRLC-LINKS: REQ-SND-331
fn item_json(kind: Kind, it: &[u8]) -> Value {
    match kind {
        Kind::Model => Model::from_bytes(it).map(|m| model_json(&m)),
        Kind::Kit => soundpack::Kit::from_bytes(it).map(|k| kit_json(&k)),
        Kind::Wavetable => soundpack::Wavetable::from_bytes(it).map(|w| wt_json(&w)),
        Kind::PresetBank => soundpack::PresetBank::from_bytes(it).map(|b| bank_json(&b)),
        Kind::Patch => soundpack::ohpr::Patch::decode(it).map(|p| patch_json(&p)),
        Kind::Module => soundpack::Module::from_bytes(it).map(|m| module_json(&m)),
        _ => Ir::from_bytes(it).map(|i| ir_json(&i)),
    }
    .unwrap_or(Value::Null)
}

// TRLC-LINKS: REQ-SND-331
fn pack_json(p: &Pack<'_>) -> Value {
    let items: Vec<Value> = p
        .entries
        .iter()
        .zip(&p.items)
        .map(|(e, it)| {
            json!({"id": e.id(), "name": e.name, "category": e.category, "tags": e.tags,
                   "size": e.size, "redistributable": e.redistributable(),
                   "item": item_json(e.kind, it)})
        })
        .collect();
    json!({"kind": "pack", "name": p.header.name, "version": p.header.version,
           "author": p.header.author, "description": p.header.description,
           "not_for_redistribution": p.not_for_redistribution, "items": items})
}

/// The JSON description of a parsed container.
// TRLC-LINKS: REQ-SND-331
fn container_json(c: &Container<'_>, bytes: &[u8]) -> Result<Value, String> {
    let v = match c.kind {
        Kind::Model => Model::from_container(c).map(|m| model_json(&m)),
        Kind::Ir => Ir::from_container(c).map(|i| ir_json(&i)),
        Kind::Kit => soundpack::Kit::from_container(c).map(|k| kit_json(&k)),
        Kind::Wavetable => soundpack::Wavetable::from_container(c).map(|w| wt_json(&w)),
        Kind::PresetBank => soundpack::PresetBank::from_container(c).map(|b| bank_json(&b)),
        Kind::Module => soundpack::Module::from_bytes(bytes).map(|m| module_json(&m)),
        Kind::Pack | Kind::Patch => Pack::parse(bytes).map(|p| pack_json(&p)),
    };
    v.map_err(|e| e.to_string())
}

// TRLC-LINKS: REQ-SND-331
// ENGMODEL-LINKS: FLOW-SND-PACK-LOAD
fn cmd_info(a: &Args) -> Result<String, String> {
    a.check_known(&[])?;
    let f = a.pos.get(1).ok_or("missing file")?;
    let bytes = read(Path::new(f))?;
    if bytes.starts_with(&soundpack::ohpr::MAGIC) {
        let p = soundpack::ohpr::Patch::decode(&bytes).map_err(|e| e.to_string())?;
        let mut out = serde_json::to_string_pretty(&patch_json(&p)).unwrap_or_default();
        out.push('\n');
        return Ok(out);
    }
    let c = Container::parse(&bytes).map_err(|e| e.to_string())?;
    let v = container_json(&c, &bytes)?;
    Ok(serde_json::to_string_pretty(&v).unwrap() + "\n")
}

// TRLC-LINKS: REQ-SND-330
fn cmd_budget(a: &Args) -> Result<String, String> {
    a.check_known(&["block", "format", "sample-rate"])?;
    let f = PathBuf::from(a.pos.get(1).ok_or("missing file")?);
    let bytes = read(&f)?;
    let block = a.num("block")?.unwrap_or(64.0) as usize;
    if let Ok(m) = Model::from_bytes(&bytes) {
        return Ok(budget_text(&budget::analytic(&m, block), None));
    }
    let text = String::from_utf8(bytes).map_err(|_| "not a model container or JSON model")?;
    // Provenance does not matter for an estimate; personal use passes the licence rule.
    let p = Provenance {
        personal_use: true,
        ..Default::default()
    };
    let im = import_model(
        &ModelFile {
            path: &f,
            text: &text,
        },
        a,
        p,
    )?;
    Ok(budget_text(
        &budget::analytic(&im.model, block),
        Some(budget::sound_bench(&f, block)),
    ))
}

/// A subcommand.
type Command = fn(&Args) -> Result<String, String>;

const COMMANDS: [(&str, Command); 7] = [
    ("model", cmd_model),
    ("ir", cmd_ir),
    ("pack", cmd_pack),
    ("import", cmd_import),
    ("content", cmd_content),
    ("info", cmd_info),
    ("budget", cmd_budget),
];

// TRLC-LINKS: REQ-SND-332
// ENGMODEL-LINKS: IF-SND-CONV-CLI, SM-SND-CONV-ITEM, STATE-SND-CONV-REFUSED
pub fn run(args: &[String]) -> Result<String, String> {
    let a = Args::parse(args)?;
    let cmd = a.pos.first().map_or("help", String::as_str);
    if cmd == "help" {
        return Ok(USAGE.into());
    }
    let (_, f) = COMMANDS
        .iter()
        .find(|(name, _)| *name == cmd)
        .ok_or_else(|| format!("unknown command {cmd}\n{USAGE}"))?;
    f(&a)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nam::tests::ramp_wavenet;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("soundconv-test-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        d.join(name)
    }
    fn run_s(v: &[&str]) -> Result<String, String> {
        run(&v.iter().map(|s| s.to_string()).collect::<Vec<_>>())
    }

    /// `model`: refused without a licence or with an invalid one, written with one; `info`
    /// shows the licence.
    fn check_model_command(n: &str, o: &str) {
        let e = run_s(&["model", n, "-o", o]).unwrap_err();
        assert!(e.contains("refusing"), "{e}");
        assert!(run_s(&["model", n, "-o", o, "--licence", "MIT OR"]).is_err());
        let out = run_s(&[
            "model",
            n,
            "-o",
            o,
            "--licence",
            "CC-BY-4.0",
            "--author",
            "me",
        ])
        .unwrap();
        assert!(out.contains("wavenet"), "{out}");
        let info = run_s(&["info", o]).unwrap();
        assert!(info.contains("\"spdx\": \"CC-BY-4.0\""));
    }

    /// A decaying sine IR as a 96 kHz 16-bit WAV.
    fn write_test_wav(path: &Path) {
        let ir: Vec<f64> = (0..2000)
            .map(|i| 0.995f64.powi(i) * ((i as f64) * 0.7).sin())
            .collect();
        let fmt = wav::WavFormat {
            rate: 96_000,
            bits: 16,
            float: false,
            extensible: false,
        };
        std::fs::write(path, wav::write(&fmt, &[ir])).unwrap();
    }

    /// `pack` of the model `o` and the personal IR `i` into `p`: refused, then personal.
    fn check_pack_command(o: &str, i: &str, p: &str) {
        let e = run_s(&["pack", "-o", p, "--name", "P", o, i]).unwrap_err();
        assert!(e.contains("not for redistribution"));
        let out = run_s(&["pack", "-o", p, "--name", "P", "--personal-use", o, i]).unwrap();
        assert!(out.contains("2 items, NOT FOR REDISTRIBUTION"), "{out}");
        let info = run_s(&["info", p]).unwrap();
        assert!(info.contains("\"kind\": \"pack\""));
    }

    // TRLC-LINKS: REQ-SND-030, REQ-SND-031, REQ-SND-308, REQ-SND-324, REQ-SND-330, REQ-SND-331, REQ-SND-332
    #[test]
    fn end_to_end() {
        let nam = tmp("m.nam");
        std::fs::write(&nam, ramp_wavenet(false).0).unwrap();
        let ohm = tmp("m.ohm");
        let (n, o) = (nam.to_str().unwrap(), ohm.to_str().unwrap());
        // Licence check: refused without a licence.
        check_model_command(n, o);

        let wavp = tmp("c.wav");
        write_test_wav(&wavp);
        let ohi = tmp("c.ohi");
        let (w, i) = (wavp.to_str().unwrap(), ohi.to_str().unwrap());
        let out = run_s(&[
            "ir",
            w,
            "-o",
            i,
            "--personal-use",
            "--min-phase",
            "--fade-ms",
            "1",
        ])
        .unwrap();
        assert!(
            out.contains("NOT FOR REDISTRIBUTION") && out.contains("trim energy loss"),
            "{out}"
        );

        check_pack_command(o, i, tmp("p.ohp").to_str().unwrap());
        assert!(run_s(&["budget", n]).unwrap().contains("MAC/sample"));
        assert!(run_s(&["budget", o]).unwrap().contains("MAC/sample"));
        assert!(run_s(&["model", n, "-o", o, "--licence", "MIT", "--bogus", "x"]).is_err());
    }

    /// The factory patches are in the pack, and every item they refer to is too (a block
    /// preset by its bank's id with the preset index in bytes 14-15).
    fn check_patch_items(p: &Pack<'_>) {
        let ids: Vec<[u8; 16]> = p
            .entries
            .iter()
            .map(|e| e.sha256[..16].try_into().unwrap())
            .collect();
        let patches: Vec<_> = p
            .entries
            .iter()
            .zip(&p.items)
            .filter(|(e, _)| e.kind == Kind::Patch)
            .map(|(_, it)| soundpack::ohpr::Patch::decode(it).unwrap())
            .collect();
        assert_eq!(patches.len(), 11);
        for pt in &patches {
            let blocks = pt.chain.iter().chain(&pt.synth_engine).chain(&pt.kit);
            for b in blocks.filter(|b| b.item != [0; 16]) {
                let mut bank = b.item;
                bank[14..].copy_from_slice(
                    &ids.iter()
                        .find(|i| i[..14] == b.item[..14])
                        .map_or([0, 0], |i| [i[14], i[15]]),
                );
                assert!(
                    ids.contains(&b.item) || ids.contains(&bank),
                    "{}: dangling item",
                    pt.name
                );
            }
        }
    }

    /// No staged sources left behind, and generic names only.
    fn check_content_dir(d: &Path, out: &str) {
        assert!(std::fs::read_dir(d).unwrap().all(|e| {
            let p = e.unwrap().path();
            !matches!(p.extension().and_then(|x| x.to_str()), Some("wav" | "nam"))
        }));
        let low = out.to_lowercase();
        for brand in [
            "bassman", "mesa", "twin", "fender", "marshall", "ampeg", "boogie", "vox",
        ] {
            assert!(!low.contains(brand), "{brand}");
        }
    }

    // TRLC-LINKS: REQ-SND-030, REQ-SND-052
    // TRLC-LINKS: REQ-SND-340, REQ-SND-341, REQ-SND-343
    #[test]
    fn factory_content() {
        let d = tmp("factory");
        let out = run_s(&["content", "-o", d.to_str().unwrap()]).unwrap();
        assert!(
            out.contains("cab-4x12-closed.ohi") && out.contains("light-amp-nano.ohm"),
            "{out}"
        );
        assert!(
            out.contains("presets-photovibe.ohb  Photocell vibe presets (5 presets)")
                && out.contains("presets-rotary.ohb  Rotary speaker presets (3 presets)")
                && out.contains("presets-shimmer.ohb  Shimmer reverb presets (3 presets)")
                && out.contains("presets-harmonizer.ohb  Harmonizer presets (3 presets)"),
            "{out}"
        );
        let info = run_s(&["info", d.join("factory.ohp").to_str().unwrap()]).unwrap();
        assert!(info.contains("\"kind\": \"pack\""), "{info}");
        let pack = std::fs::read(d.join("factory.ohp")).unwrap();
        check_patch_items(&Pack::parse(&pack).unwrap());
        let ir = run_s(&["info", d.join("cab-4x10-bass.ohi").to_str().unwrap()]).unwrap();
        assert!(
            ir.contains("GPL-3.0-or-later") && ir.contains("4x10 bass cab"),
            "{ir}"
        );
        check_content_dir(&d, &out);
    }

    const WHO: [&str; 4] = [
        "--author",
        "A. Person",
        "--source-url",
        "https://example.org/m",
    ];

    /// `import n -o o` with `extra` options.
    fn import_args(n: &str, o: &str, extra: &[&str]) -> Vec<String> {
        let mut v = vec!["import", n, "-o", o];
        v.extend(extra);
        v.iter().map(|s| s.to_string()).collect()
    }

    /// Refused: no licence, free text, LicenseRef, non-commercial, share-alike, exception,
    /// personal use, missing attribution.
    fn check_import_refusals(n: &str, o: &str) {
        for (extra, want) in [
            (vec![], "no licence"),
            (vec!["--licence-text", "do what you want"], "free-text"),
            (
                vec!["--licence", "LicenseRef-mine"],
                "not on the import list",
            ),
            (vec!["--licence", "CC-BY-NC-4.0"], "not on the import list"),
            (vec!["--licence", "CC-BY-SA-4.0"], "not on the import list"),
            (
                vec!["--licence", "GPL-2.0-or-later WITH Classpath-exception-2.0"],
                "WITH",
            ),
            (vec!["--personal-use"], "personal-use"),
            (
                vec!["--licence", "MIT OR CC-BY-NC-4.0"],
                "not on the import list",
            ),
        ] {
            let mut e = extra.clone();
            e.extend(WHO);
            let r = run(&import_args(n, o, &e));
            assert!(
                r.as_ref().is_err_and(|m| m.contains(want)),
                "{extra:?}: {r:?}"
            );
        }
        let r = run(&import_args(n, o, &["--licence", "MIT"]));
        assert!(r.is_err_and(|m| m.contains("--author and --source-url")));
    }

    /// Bundling: MIT refused, CC-BY-4.0 appends the attribution row to `a`.
    fn check_bundle(n: &str, o: &str, a: &str) -> String {
        let mut e = vec!["--licence", "MIT", "--bundle", a];
        e.extend(WHO);
        assert!(run(&import_args(n, o, &e)).is_err_and(|m| m.contains("refusing to bundle")));
        let mut e = vec![
            "--licence",
            "CC-BY-4.0",
            "--title",
            "Test model",
            "--bundle",
            a,
        ];
        e.extend(WHO);
        run(&import_args(n, o, &e)).unwrap();
        let doc = std::fs::read_to_string(a).unwrap();
        assert!(
            doc.contains("| Test model | A. Person | https://example.org/m | CC-BY-4.0 |"),
            "{doc}"
        );
        doc
    }

    /// Strict third-party import: only allow-listed SPDX licences, author and source URL
    /// required, sha256 recorded, bundling only for CC0 / CC-BY with the attribution row.
    // TRLC-LINKS: REQ-SND-031, REQ-SND-033
    #[test]
    fn strict_import() {
        let nam = tmp("i.nam");
        std::fs::write(&nam, ramp_wavenet(false).0).unwrap();
        let n = nam.to_str().unwrap();
        let ohm = tmp("i.ohm");
        let o = ohm.to_str().unwrap();
        check_import_refusals(n, o);
        // accepted: the sha256 of the input is printed and recorded in the provenance notes
        let mut e = vec!["--licence", "MIT"];
        e.extend(WHO);
        let out = run(&import_args(n, o, &e)).unwrap();
        let sha: String = soundpack::sha256::sha256(&std::fs::read(&nam).unwrap())
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        assert!(out.contains(&sha), "{out}");
        let info = run_s(&["info", o]).unwrap();
        assert!(
            info.contains(&sha) && info.contains("https://example.org/m"),
            "{info}"
        );
        let doc = check_bundle(n, o, tmp("attribution.md").to_str().unwrap());
        assert!(doc.contains(&sha));
    }
}
