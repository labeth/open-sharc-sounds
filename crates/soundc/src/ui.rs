// ENGMODEL-OWNER-UNIT: FU-SND-SOUNDC
//! From the UI description of a source to a module's parameters, pages, meters and note
//! controls (docs/sound-modules.md §4).

use crate::control::{controls, is_wheel, numbered, pairs, Control, Zone};
use crate::faust::{FaustOutput, Program};
use crate::names;
use crate::polyphony::Voices;
use crate::{Diagnostic, Severity};
use soundpack::dspx::MAX_PARAMS;
use soundpack::json::Json;
use soundpack::module::{class_code, class_name, Param, CLASSES, MAX_METERS, MAX_UI};

/// Controls of one page (the unit has six knobs).
pub const PAGE: usize = 6;
/// Characters of a label the unit shows.
const LABEL: usize = 12;

/// The events a module can take or send, in the order of their EV_ numbers (from 1).
const EVENTS: [&str; 9] = [
    "note_on",
    "note_off",
    "bend",
    "control",
    "all_off",
    "transport",
    "pattern",
    "chain",
    "command",
];
const NOTE_ON: u32 = 1 << 1;
const CONTROL: u32 = 1 << 4;
const ALL_OFF: u32 = 1 << 5;
/// Notes, bend, controls, all off.
const VOICE_EVENTS: u32 = 0b11_1110;

/// The controls the voice allocator writes, which are no parameters.
const VOICE_CONTROLS: [&str; 8] = [
    "freq", "key", "gain", "vel", "gate", "bend", "mod", "sustain",
];
/// Those an instrument cannot do without: one of each.
const NEEDED: [&[&str]; 2] = [&["freq", "key"], &["gate"]];
const NO_VOICES: &str = "no key plays this sound: the controls of its notes, such as gate, are ordinary ones. For a sound with 8 voices, add the line: declare nvoices \"8\";";
/// Those that follow a MIDI controller.
const VOICE_CTRLS: [(&str, u32); 2] = [("mod", 1), ("sustain", 64)];

/// A MIDI note that strikes a zone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Key {
    pub note: u32,
    pub zone: Zone,
}

/// A MIDI controller that moves a zone over its range.
#[derive(Debug, Clone, PartialEq)]
pub struct Ctrl {
    pub number: u32,
    pub zone: Zone,
    pub min: f32,
    pub max: f32,
}

#[derive(Debug, Clone, Default)]
pub struct Ui {
    pub name: String,
    pub class: u32,
    /// EV_ kinds the module takes and sends (bit k: kind k).
    pub events: u32,
    pub emits: u32,
    pub params: Vec<Param>,
    pub labels: Vec<String>,
    /// Where each parameter is written.
    pub zones: Vec<Vec<Zone>>,
    pub meters: Vec<Zone>,
    pub keys: Vec<Key>,
    pub ctrls: Vec<Ctrl>,
    /// Voices of an instrument (0: not one).
    pub nvoices: u32,
    /// The controls of [`VOICE_CONTROLS`] and `legato` there are, and their variables: a control that
    /// is in several groups has a variable in each.
    pub voice: Vec<(String, String)>,
    /// Where each control of the pitch wheel rests (0 semitones or a factor of 1), and its range.
    pub bends: Vec<[f32; 3]>,
    /// The UI tree (`UIJS`).
    pub json: String,
    pub notes: Vec<Diagnostic>,
    /// Every `declare` of the source and of the libraries it uses.
    pub metadata: Vec<(String, String)>,
}

/// A control on a page, with the index of its parameter or meter.
type Shown<'a> = (usize, &'a Control);

// TRLC-LINKS: REQ-SND-612
fn fail<T>(m: impl Into<String>) -> Result<T, Diagnostic> {
    Err(Diagnostic::error(m))
}

/// Refuses a UI tree that is longer than the unit reads.
// TRLC-LINKS: REQ-SND-970
pub fn check_size(json: &str) -> Result<(), Diagnostic> {
    let n = json.len();
    if n > MAX_UI {
        return fail(format!(
            "the user interface takes {n} bytes; a sound can have {MAX_UI}: shorten its tooltips and choices"
        ));
    }
    Ok(())
}

// TRLC-LINKS: REQ-SND-612
fn parse(json: &str) -> Result<Json, Diagnostic> {
    Json::parse(json).map_err(|e| Diagnostic::error(format!("the UI description: {e}")))
}

/// A meter takes a place on its page, so in its group it comes after the controls: before one it
/// would push that off its knob.
// TRLC-LINKS: REQ-SND-634
fn meters_last(shown: &[Shown<'_>]) -> Result<(), Diagnostic> {
    for (k, (_, meter)) in shown.iter().enumerate().filter(|(_, s)| s.1.is_meter()) {
        let mut rest = shown[k..].iter().map(|(_, c)| c);
        if let Some(c) = rest.find(|c| c.group == meter.group && !c.is_meter()) {
            return fail(format!(
                "the meter {} comes before the control {} of its group and would push it off its knob: order it after the controls",
                meter.label, c.label
            ));
        }
    }
    Ok(())
}

/// The pages: each top-level group starts one, and none has more than six controls.
// TRLC-LINKS: REQ-SND-612
fn pages(shown: &[Shown<'_>]) -> Json {
    let mut pages: Vec<(&str, Vec<Json>)> = Vec::new();
    for (index, c) in shown {
        match pages.last_mut() {
            Some((title, items)) if *title == c.group && items.len() < PAGE => {
                items.push(c.item(*index));
            }
            _ => pages.push((&c.group, vec![c.item(*index)])),
        }
    }
    let page = |(title, items): (&str, Vec<Json>)| {
        Json::Obj(vec![
            ("title".into(), title.into()),
            ("items".into(), Json::Arr(items)),
        ])
    };
    Json::Arr(pages.into_iter().map(page).collect())
}

/// The colour a class has when the source declares none: the set of the unit and the studio.
// TRLC-LINKS: REQ-SND-612
fn colour(class: u32) -> &'static str {
    const C: [&str; CLASSES.len()] = [
        "#e4572e", "#d98e04", "#a8773a", "#4c9f70", "#2fa3a0", "#5b7fde", "#3ba7db", "#8a6fe0",
        "#c65bcf", "#e0559a", "#c9b458", "#e07a5f", "#8c96a0", "#6bbf3f",
    ];
    C[(class as usize).clamp(1, C.len()) - 1]
}

/// The bits of a list of event names.
// TRLC-LINKS: REQ-SND-615
fn event_bits(list: &str) -> Result<u32, Diagnostic> {
    let mut bits = 0;
    for w in list.split([',', ' ']).filter(|w| !w.is_empty()) {
        match EVENTS.iter().position(|n| *n == w) {
            Some(k) => bits |= 2 << k,
            None => return fail(format!("unknown event {w} (one of {})", EVENTS.join(" "))),
        }
    }
    Ok(bits)
}

/// The `declare key "value";` lines in the comments before a C source's first include.
// TRLC-LINKS: REQ-SND-611
fn c_declares(src: &str) -> Vec<(String, String)> {
    let one = |l: &str| {
        let l = l.trim_start_matches([' ', '\t', '/', '*']);
        let (k, v) = l
            .strip_prefix("declare ")?
            .trim()
            .split_once(char::is_whitespace)?;
        let v = v.trim().strip_prefix('"')?;
        Some((k.to_string(), v[..v.rfind('"')?].to_string()))
    };
    let top = src.split("#include").next().unwrap_or("");
    top.lines().filter_map(one).collect()
}

/// Whether a control has one of these labels, in whatever group it is.
// TRLC-LINKS: REQ-SND-615
fn has_one(all: &[Control], names: &[&str]) -> bool {
    all.iter().any(|c| names.contains(&c.label.as_str()))
}

impl Ui {
    /// The UI of a Faust sound, from the descriptions of its program and its effect.
    // TRLC-LINKS: REQ-SND-612
    pub fn from_faust(
        main: &FaustOutput,
        effect: Option<&FaustOutput>,
        file: &str,
    ) -> Result<Ui, Diagnostic> {
        let j = parse(&main.json)?;
        let none = Json::Null;
        let mut all = controls(j.get("ui").unwrap_or(&none), Program::Process)?;
        let mut u = Ui::declared(pairs(j.get("meta")), file)?;
        if let Some(e) = effect {
            let j = parse(&e.json)?;
            all.extend(controls(j.get("ui").unwrap_or(&none), Program::Effect)?);
            u.metadata.extend(pairs(j.get("meta")));
        }
        let voices = Voices::declared(u.meta("nvoices"), u.meta("options"))?;
        u.nvoices = voices.count;
        u.notes.extend(voices.notes);
        if effect.is_some() && u.nvoices == 0 {
            return fail("effect = ... needs declare nvoices");
        }
        let awaits_notes = u.nvoices == 0 && NEEDED.iter().all(|names| has_one(&all, names));
        u.sort(all)?;
        u.note_controls()?;
        if awaits_notes {
            u.warn(NO_VOICES.into());
        }
        Ok(u)
    }

    /// The UI of a C sound: `declare` lines before its first include, and its controls (`ui`, the
    /// `ui` array of Faust's JSON) in the order of the class's parameters.
    // TRLC-LINKS: REQ-SND-611
    pub fn from_c(source: &str, ui: &str, file: &str) -> Result<Ui, Diagnostic> {
        let mut u = Ui::declared(c_declares(source), file)?;
        let j = parse(ui)?;
        let all = controls(j.get("ui").unwrap_or(&j), Program::Process)?;
        u.sort(all)?;
        u.emits = event_bits(u.meta("emits").unwrap_or(""))?;
        u.events = event_bits(u.meta("events").unwrap_or(""))?;
        Ok(u)
    }

    /// Name and class from the source's declarations.
    // TRLC-LINKS: REQ-SND-612
    fn declared(metadata: Vec<(String, String)>, file: &str) -> Result<Ui, Diagnostic> {
        let mut u = Ui {
            metadata,
            ..Ui::default()
        };
        u.name = u.meta("name").unwrap_or(file).to_string();
        match class_code(u.meta("helix_class").unwrap_or("")) {
            Some(c) => u.class = c,
            None => {
                let list = CLASSES.join(", ");
                return fail(format!("declare helix_class must be one of: {list}"));
            }
        }
        Ok(u)
    }

    /// A `declare` of the source.
    // TRLC-LINKS: REQ-SND-612
    pub fn meta(&self, key: &str) -> Option<&str> {
        let m = self.metadata.iter().find(|(k, _)| k == key);
        m.map(|(_, v)| v.as_str()).filter(|v| !v.is_empty())
    }

    // TRLC-LINKS: REQ-SND-612
    fn warn(&mut self, m: String) {
        self.notes.push(Diagnostic::new(Severity::Warning, m));
    }

    /// Takes each control for what it is, then writes the UI tree.
    // TRLC-LINKS: REQ-SND-612
    fn sort(&mut self, mut all: Vec<Control>) -> Result<(), Diagnostic> {
        let named = all.iter_mut().filter(|c| self.is_named(c));
        names::qualify(named.collect());
        self.name_alike(&all);
        let mut shown: Vec<Shown<'_>> = Vec::new();
        for c in &all {
            self.name_unfollowed(c);
            let index = if c.is_meter() {
                self.add_meter(c)
            } else if self.take_note_control(c) {
                None
            } else {
                self.add_param(c)?
            };
            let page = !c.is_hidden() && !c.is_tempo();
            shown.extend(index.filter(|_| page).map(|k| (k, c)));
        }
        if self.params.len() > MAX_PARAMS as usize {
            let n = self.params.len();
            return fail(format!("{n} parameters: the limit is {MAX_PARAMS}"));
        }
        meters_last(&shown)?;
        self.json = self.tree(&shown);
        Ok(())
    }

    /// Whether the control becomes a parameter whose name is free: tempo and legato are known by theirs.
    // TRLC-LINKS: REQ-SND-131
    fn is_named(&self, c: &Control) -> bool {
        let taken = c.is_meter() || !c.midi("key").is_empty() || self.voice_name(c).is_some();
        !taken && !["tempo", "legato"].contains(&c.label.as_str())
    }

    /// Names the controls that look the same on the unit, which cuts their names.
    // TRLC-LINKS: REQ-SND-131
    fn name_alike(&mut self, all: &[Control]) {
        let shown = all.iter().filter(|c| self.is_named(c) && !c.is_hidden());
        let names: Vec<&str> = shown.map(|c| c.label.as_str()).collect();
        let head = |name: &str| name.chars().take(LABEL).collect::<String>();
        let texts = names.iter().enumerate().filter_map(|(i, name)| {
            let is_alike = |other: &&&str| *other != name && head(other) == head(name);
            let other = names[..i].iter().find(is_alike)?;
            Some(format!(
                "{other} and {name} look the same on the unit, which shows {LABEL} characters"
            ))
        });
        let texts: Vec<String> = texts.collect();
        texts.into_iter().for_each(|t| self.warn(t));
    }

    /// What the control is to the notes of an instrument.
    // TRLC-LINKS: REQ-SND-615
    fn voice_name(&self, c: &Control) -> Option<&'static str> {
        if self.nvoices == 0 || c.zone.program == Program::Effect {
            return None;
        }
        let label = match c.label.as_str() {
            "velocity" => "vel",
            label => label,
        };
        let own = VOICE_CONTROLS.iter().copied().find(|n| *n == label);
        own.or(c.follows().any(is_wheel).then_some("bend"))
    }

    // TRLC-LINKS: REQ-SND-618
    fn add_meter(&mut self, c: &Control) -> Option<usize> {
        if self.meters.len() == MAX_METERS {
            self.warn(format!(
                "{}: a module has at most {MAX_METERS} meters",
                c.label
            ));
            return None;
        }
        self.meters.push(c.zone.clone());
        Some(self.meters.len() - 1)
    }

    /// Takes the controls that notes move: those of the voices, and drum keys.
    // TRLC-LINKS: REQ-SND-616
    fn take_note_control(&mut self, c: &Control) -> bool {
        let notes = c.midi("key");
        self.keys.extend(notes.iter().map(|&note| Key {
            note,
            zone: c.zone.clone(),
        }));
        if self.nvoices == 0 || c.zone.program == Program::Effect {
            return !notes.is_empty();
        }
        let taken = self.voice_name(c);
        if let Some(name) = taken.or((c.label == "legato").then_some("legato")) {
            self.voice.push((name.into(), c.zone.var.clone()));
        }
        if taken == Some("bend") {
            self.bends.push([c.init, c.min, c.max]);
        }
        let ctrl = VOICE_CTRLS.iter().find(|(n, _)| *n == c.label);
        self.ctrls.extend(ctrl.map(|&(_, number)| Ctrl {
            number,
            zone: c.zone.clone(),
            min: 0.0,
            max: 1.0,
        }));
        taken.is_some() || !notes.is_empty()
    }

    /// Names what the control follows of MIDI elsewhere, but not here.
    // TRLC-LINKS: REQ-SND-099
    fn name_unfollowed(&mut self, c: &Control) {
        let voice = self.nvoices > 0 && c.zone.program == Program::Process;
        for text in c.follows() {
            let number = numbered(text, "key").or(numbered(text, "ctrl"));
            if number.is_none() && !(voice && is_wheel(text)) {
                let label = &c.label;
                self.warn(format!("{label}: it does not follow [midi:{text}] here"));
            }
        }
    }

    /// Adds the control's parameter; None when it is one more place of an earlier one (the
    /// voices and the effect may share a control).
    // TRLC-LINKS: REQ-SND-612
    fn add_param(&mut self, c: &Control) -> Result<Option<usize>, Diagnostic> {
        let p = c.param()?;
        self.ctrls.extend(c.midi("ctrl").iter().map(|&number| Ctrl {
            number,
            zone: c.zone.clone(),
            min: c.min,
            max: c.max,
        }));
        if let Some(k) = self.labels.iter().position(|l| *l == c.label) {
            let shared = self.zones[k][0].program != c.zone.program && self.zones[k].len() == 1;
            if !shared || self.params[k] != p {
                return fail(format!(
                    "two controls are named {}, and no group tells them apart",
                    c.label
                ));
            }
            self.zones[k].push(c.zone.clone());
            return Ok(None);
        }
        if c.label.chars().count() > LABEL && !c.is_hidden() {
            self.warn(format!(
                "{}: the unit shows {LABEL} characters of a label",
                c.label
            ));
        }
        self.params.push(p);
        self.labels.push(c.label.clone());
        self.zones.push(vec![c.zone.clone()]);
        Ok(Some(self.params.len() - 1))
    }

    /// The events the note controls need, once all are known.
    // TRLC-LINKS: REQ-SND-615
    fn note_controls(&mut self) -> Result<(), Diagnostic> {
        if !self.ctrls.is_empty() {
            self.events |= CONTROL;
        }
        if !self.keys.is_empty() {
            self.events |= NOTE_ON | ALL_OFF;
        }
        if self.nvoices > 0 {
            self.events |= VOICE_EVENTS;
            return self.check_voices();
        }
        Ok(())
    }

    /// Whether the voices have the controls that notes and the pitch wheel move.
    // TRLC-LINKS: REQ-SND-615
    fn check_voices(&self) -> Result<(), Diagnostic> {
        if !self.keys.is_empty() {
            return fail("[midi:key] controls and nvoices do not go together");
        }
        let has = |names: &[&str]| self.voice.iter().any(|(n, _)| names.contains(&n.as_str()));
        if let Some(names) = NEEDED.iter().find(|names| !has(names)) {
            let need = names.join(" or ");
            return fail(format!(
                "an instrument with nvoices needs the control {need}"
            ));
        }
        let first = self.bends.first();
        let rests = first.is_none_or(|b| [0.0, 1.0].contains(&b[0]));
        if rests && self.bends.iter().all(|b| Some(b) == first) {
            return Ok(());
        }
        fail("the control of the pitch wheel must rest at 0 (semitones) or at 1 (a factor for the frequency)")
    }

    /// Whether the pitch wheel moves a factor for the frequency, not semitones.
    // TRLC-LINKS: REQ-SND-615
    pub fn bends_by_factor(&self) -> bool {
        self.bends.first().is_some_and(|b| b[0] == 1.0)
    }

    // ENGMODEL-LINKS: IF-SND-MODULE-UI, DO-SND-MODULE-UI
    // TRLC-LINKS: REQ-SND-612
    fn tree(&self, shown: &[Shown<'_>]) -> String {
        let class = class_name(self.class).unwrap_or("");
        let color = self.meta("helix_color").unwrap_or(colour(self.class));
        let icon = self.meta("helix_icon").unwrap_or(class);
        let look = vec![("color".into(), color.into()), ("icon".into(), icon.into())];
        Json::Obj(vec![
            ("v".into(), Json::Num(1.0)),
            ("name".into(), self.name.as_str().into()),
            ("class".into(), class.into()),
            ("pages".into(), pages(shown)),
            ("look".into(), Json::Obj(look)),
        ])
        .to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use soundpack::module::{PF_HOLD, PF_INT, PF_IR, PF_SMOOTH, PF_TEMPO};

    // TRLC-LINKS: REQ-SND-612
    fn described(items: &[String], meta: &str) -> FaustOutput {
        let items = items.join(",");
        FaustOutput {
            c: String::new(),
            json: format!(
                r#"{{"meta":[{{"helix_class":"synth"}}{meta}],"ui":[{{"type":"vgroup","label":"T","items":[{items}]}}]}}"#
            ),
        }
    }

    // TRLC-LINKS: REQ-SND-612
    fn ui(items: &[String], meta: &str) -> Result<Ui, Diagnostic> {
        Ui::from_faust(&described(items, meta), None, "t")
    }

    // TRLC-LINKS: REQ-SND-612
    fn control(kind: &str, label: &str, more: &str) -> String {
        let (var, range) = (label.to_lowercase(), r#""init":1,"min":0,"max":2"#);
        format!(r#"{{"type":"{kind}","label":"{label}","varname":"{var}",{range}{more}}}"#)
    }

    // TRLC-LINKS: REQ-SND-612
    fn slider(label: &str, meta: &str) -> String {
        control("hslider", label, &format!(r#","step":0.1,"meta":[{meta}]"#))
    }

    // TRLC-LINKS: REQ-SND-612
    fn sizes(u: &Ui) -> Vec<usize> {
        let j = Json::parse(&u.json).unwrap();
        let pages = j.get("pages").unwrap().items().iter();
        pages
            .map(|p| p.get("items").unwrap().items().len())
            .collect()
    }

    #[test]
    // TRLC-LINKS: REQ-SND-612
    fn a_page_has_six_controls_and_a_group_starts_one() {
        let mut all: Vec<String> = (0..8).map(|k| slider(&format!("K{k}"), "")).collect();
        let bass = slider("Bass", r#"{"unit":"dB"},{"scale":"log"}"#);
        all.push(format!(
            r#"{{"type":"hgroup","label":"Tone","items":[{bass}]}}"#
        ));
        all.push(control("hbargraph", "Out", ""));
        let u = ui(&all, "").unwrap();
        let smooth = u.params.iter().filter(|p| p.flags == PF_SMOOTH).count();
        assert_eq!((smooth, u.meters.len()), (9, 1));
        assert_eq!(sizes(&u), [6, 2, 1, 1]);
        for item in [
            r#""widget":"meter","scale":"lin","min":0,"max":2"#,
            r#""widget":"knob","scale":"log","unit":"dB""#,
        ] {
            assert!(u.json.contains(item), "{}", u.json);
        }
    }

    #[test]
    // TRLC-LINKS: REQ-SND-612
    fn a_meter_takes_a_place_on_its_page() {
        let mut all: Vec<String> = (0..6).map(|k| slider(&format!("K{k}"), "")).collect();
        all.push(control("hbargraph", "Out", ""));
        assert_eq!(sizes(&ui(&all, "").unwrap()), [6, 1]);
    }

    #[test]
    // TRLC-LINKS: REQ-SND-970
    fn a_user_interface_that_is_too_long_is_refused_in_words() {
        assert!(check_size(&"x".repeat(24_576)).is_ok());
        let e = check_size(&"x".repeat(24_577)).unwrap_err().message;
        assert!(e.contains("24577 bytes; a sound can have 24576"), "{e}");
    }

    #[test]
    // TRLC-LINKS: REQ-SND-969
    fn a_control_that_no_unit_can_calculate_with_is_refused() {
        for (max, step) in [("1e39", "1"), ("8000001", "1"), ("1000", "0.0001")] {
            let wide = slider("Gain", "").replace(r#""max":2"#, &format!(r#""max":{max}"#));
            let wide = wide.replace(r#""step":0.1"#, &format!(r#""step":{step}"#));
            let e = ui(&[wide], "").unwrap_err().message;
            assert!(e.starts_with("Gain: no value may be above 8000000"), "{e}");
        }
    }

    #[test]
    // TRLC-LINKS: REQ-SND-634
    fn a_meter_before_a_control_of_its_group_is_refused() {
        let meter = |label: &str| control("vbargraph", label, "");
        let group = |name: &str, items: &[String]| {
            let items = items.join(",");
            format!(r#"{{"type":"hgroup","label":"{name}","items":[{items}]}}"#)
        };
        let gain = slider("Gain", "");
        let inside = group("Amp", &[slider("Bass", ""), meter("Level"), gain.clone()]);
        for all in [vec![meter("Level"), gain.clone()], vec![inside]] {
            let e = ui(&all, "").unwrap_err().message;
            assert!(
                e.contains("meter Level") && e.contains("control Gain"),
                "{e}"
            );
        }
        // after its group's controls, before those of another group, and before what no page shows
        let first = group("Amp", &[gain, meter("Level"), meter("Out")]);
        let hidden = slider("Trim", r#"{"hidden":"1"}"#);
        let all = [
            first,
            group("Tone", &[slider("Bass", ""), meter("Cut"), hidden]),
        ];
        assert_eq!(sizes(&ui(&all, "").unwrap()), [3, 2]);
    }

    #[test]
    // TRLC-LINKS: REQ-SND-612
    fn the_kind_of_a_control_sets_its_flags() {
        let all = [
            slider("tempo", r#"{"hidden":"1"}"#),
            slider("Mode", r#"{"style":"menu{'One':0;'Two: b':1}"}"#),
            slider("Cut", r#"{"smooth":"0"}"#),
            control("nentry", "File", r#","step":1,"meta":[{"resource":"ir"}]"#),
        ];
        let u = ui(&all, "").unwrap();
        let flags: Vec<u32> = u.params.iter().map(|p| p.flags).collect();
        assert_eq!(flags, [PF_TEMPO, PF_INT, 0, PF_INT | PF_IR]);
        assert!(u.json.contains(r#"["Two: b",1]"#) && !u.json.contains("tempo"));
    }

    #[test]
    // TRLC-LINKS: REQ-SND-612
    fn a_switch_may_hold_the_level() {
        let hold = |kind, value| {
            let more = format!(r#","step":1,"meta":[{{"hold":"{value}"}}]"#);
            let one = control(kind, "Freeze", &more).replace(r#""max":2"#, r#""max":1"#);
            ui(&[one], "").map(|u| u.params[0].flags)
        };
        assert_eq!(hold("checkbox", "1").unwrap(), PF_INT | PF_HOLD);
        for wrong in [("checkbox", "0"), ("button", "1"), ("nentry", "1")] {
            assert!(hold(wrong.0, wrong.1).is_err(), "{wrong:?}");
        }
    }

    #[test]
    // TRLC-LINKS: REQ-SND-615
    fn an_instrument_keeps_its_note_controls_off_the_pages() {
        let all = [
            slider("freq", ""),
            control("button", "gate", ""),
            slider("mod", ""),
            slider("Cut", r#"{"midi":"ctrl 74"}"#),
        ];
        let u = ui(&all, r#",{"nvoices":"8"}"#).unwrap();
        assert_eq!((u.labels.len(), u.nvoices, u.events), (1, 8, VOICE_EVENTS));
        let ctrls: Vec<(u32, f32)> = u.ctrls.iter().map(|c| (c.number, c.max)).collect();
        assert_eq!(ctrls, [(1, 1.0), (74, 2.0)]);
        // without nvoices they are parameters
        assert_eq!(ui(&all, "").unwrap().params.len(), 4);
    }

    #[test]
    // TRLC-LINKS: REQ-SND-615
    fn the_pitch_wheel_moves_semitones_or_a_factor() {
        let wheel = |label: &str, init: &str| {
            let bend = slider(label, r#"{"midi":"pitchwheel"}"#);
            bend.replace(r#""init":1"#, &format!(r#""init":{init}"#))
        };
        let with = |bends: &[String]| {
            let mut all = vec![slider("freq", ""), control("button", "gate", "")];
            all.extend_from_slice(bends);
            ui(&all, r#",{"options":"[nvoices:2]"}"#)
        };
        for (label, init, factor) in [
            ("bend", "0", false),
            ("bend", "1", true),
            ("Wheel", "1", true),
        ] {
            let u = with(&[wheel(label, init)]).unwrap();
            assert_eq!((u.bends_by_factor(), u.params.len()), (factor, 0));
            assert!(
                u.notes.is_empty() && u.voice[2].0 == "bend",
                "{:?}",
                u.notes
            );
        }
        for bends in [
            vec![wheel("bend", "0.5")],
            vec![wheel("bend", "1"), wheel("bend", "0")],
        ] {
            let e = with(&bends).unwrap_err().message;
            assert!(e.contains("must rest at 0"), "{e}");
        }
    }

    #[test]
    // TRLC-LINKS: REQ-SND-099
    fn what_no_note_and_no_wheel_moves_is_told() {
        let all = [
            slider("freq", r#"{"midi":"pitchwheel"}"#),
            control("button", "gate", ""),
            slider("Air", r#"{"midi":"chanpress"},{"midi":"ctrl 2"}"#),
        ];
        let u = ui(&all, "").unwrap();
        let texts: Vec<&str> = u.notes.iter().map(|n| n.message.as_str()).collect();
        assert!(
            texts.len() == 3
                && texts[0] == "freq: it does not follow [midi:pitchwheel] here"
                && texts[1] == "Air: it does not follow [midi:chanpress] here"
                && texts[2].contains("no key plays this sound"),
            "{texts:?}"
        );
        assert!(ui(&all[..1], "").unwrap().notes.len() == 1);
        // also where the groups give the frequencies other names
        let group = |name| {
            format!(
                r#"{{"type":"vgroup","label":"{name}","items":[{}]}}"#,
                slider("freq", "")
            )
        };
        let u = ui(&[group("Low"), group("High"), all[1].clone()], "").unwrap();
        assert_eq!(u.labels, ["Low freq", "High freq", "gate"]);
        assert!(u.notes[0].message.contains("no key plays this sound"));
        // the effect has no pitch: its control stays a parameter
        let notes = ui(&all[..2], r#",{"nvoices":"2"}"#).unwrap();
        assert!(notes.notes.is_empty(), "{:?}", notes.notes);
        let u = Ui::from_faust(
            &described(&all[..2], r#",{"nvoices":"2"}"#),
            Some(&described(
                &[slider("Sweep", r#"{"midi":"pitchwheel"}"#)],
                "",
            )),
            "t",
        );
        let u = u.unwrap();
        assert_eq!((u.labels, u.bends.len()), (vec!["Sweep".to_string()], 0));
        assert!(u.notes[0].message.contains("Sweep: it does not follow"));
    }

    #[test]
    // TRLC-LINKS: REQ-SND-131
    fn a_control_of_two_groups_is_two_with_names() {
        let cut = slider("Cut", "");
        let group = |name: &str| format!(r#"{{"type":"hgroup","label":"{name}","items":[{cut}]}}"#);
        let all = [group("Low"), group("High"), slider("Out", "")];
        let u = ui(&all, "").unwrap();
        assert_eq!(u.labels, ["Low Cut", "High Cut", "Out"]);
        assert!(u.json.contains(r#""label":"High Cut""#), "{}", u.json);
        // on the unit's screen these two are one, and those are not
        let alike = |a: &str, b: &str| {
            let long = |name: &str| group(name).replace("Cut", "Level");
            let u = ui(&[long(a), long(b)], "").unwrap();
            let text = format!("{a} Level and {b} Level look the same");
            u.notes.iter().filter(|n| n.message.contains(&text)).count()
        };
        assert_eq!(alike("Oscillator 1", "Oscillator 11"), 1);
        assert_eq!(alike("Osc 1", "Osc 2"), 0);
        // the engine and the voices know these by their names
        for (label, meta) in [("tempo", ""), ("legato", r#",{"nvoices":"1"}"#)] {
            let two = |name| group(name).replace("Cut", label);
            let mut all = vec![two("Low"), two("High")];
            all.extend([slider("freq", ""), control("button", "gate", "")]);
            let e = ui(&all, meta).unwrap_err().message;
            assert!(e.contains(&format!("named {label}")), "{e}");
        }
    }

    #[test]
    // TRLC-LINKS: REQ-SND-616
    fn a_key_may_strike_several_sounds() {
        let all = [
            slider("a", r#"{"midi":"key 36"},{"midi":"key 35"}"#),
            slider("b", r#"{"midi":"key 36"}"#),
        ];
        let u = ui(&all, "").unwrap();
        assert_eq!((u.params.len(), u.keys.len()), (0, 3));
        assert_eq!(u.events, NOTE_ON | ALL_OFF);
    }

    #[test]
    // TRLC-LINKS: REQ-SND-612
    fn faults_of_a_description_are_refused() {
        let s = |l: &str, m: &str| vec![slider(l, m)];
        let bad = [
            (vec![slider("A", ""), slider("A", "")], ""),
            (s("", ""), ""),
            (s("A", ""), r#",{"nvoices":"8"}"#),
            (s("freq", ""), r#",{"nvoices":"8"}"#),
            (s("freq", ""), r#",{"nvoices":"many"}"#),
            (s("A", r#"{"resource":"ir"}"#), ""),
            (s("A", r#"{"resource":"cat"}"#), ""),
            (vec![r#"{"type":"soundfile","label":"x"}"#.into()], ""),
            (
                vec![control("hslider", "A", r#","step":0.1"#).replace(":2", ":0.5")],
                "",
            ),
            ((0..41).map(|k| slider(&format!("K{k}"), "")).collect(), ""),
        ];
        for (k, (items, meta)) in bad.iter().enumerate() {
            assert!(ui(items, meta).is_err(), "case {k}");
        }
        assert!(Ui::from_faust(&FaustOutput::default(), None, "t").is_err());
    }

    #[test]
    // TRLC-LINKS: REQ-SND-629
    fn an_order_shorter_than_others_is_refused_with_its_label() {
        let (tone, last) = (slider("Tone", r#"{"2":""}"#), slider("Out", r#"{"10":""}"#));
        let e = ui(&[last.clone(), tone.clone()], "").unwrap_err().message;
        assert!(
            e.contains("Tone") && e.contains("[02]") && e.contains("[10]"),
            "{e}"
        );
        let hundred = slider("All", r#"{"100":""}"#);
        let e = ui(&[last.clone(), hundred], "").unwrap_err().message;
        assert!(e.contains("Out") && e.contains("[010]"), "{e}");
        let bank = |items: &str| {
            format!(r#"{{"type":"hgroup","label":"Bank","meta":[{{"3":""}}],"items":[{items}]}}"#)
        };
        let e = ui(&[bank(""), last.clone()], "").unwrap_err().message;
        assert!(e.contains("Bank"), "{e}");
        // one digit alone sorts well, as in Faust's own libraries, and each group sorts for itself
        assert!(ui(&[tone.clone(), bank(&last)], "").is_ok());
        assert!(ui(&[slider("Tone", r#"{"02":""}"#), last], "").is_ok());
    }

    #[test]
    // TRLC-LINKS: REQ-SND-611
    fn a_c_source_declares_before_its_first_include() {
        let src = "/* x\n * declare helix_class \"midi\";\n * declare emits \"note_on, note_off\"; */\n#include \"block.h\"\n// declare name \"no\";";
        let u = Ui::from_c(src, "[]", "t").unwrap();
        assert_eq!((u.name.as_str(), u.emits, u.events), ("t", 0b110, 0));
        assert!(Ui::from_c(&src.replace("note_on,", "nope"), "[]", "t").is_err());
        assert!(Ui::from_c(&src.replace("midi", "none"), "[]", "t").is_err());
        assert!(Ui::from_c(src, "{", "t").is_err());
    }
}
