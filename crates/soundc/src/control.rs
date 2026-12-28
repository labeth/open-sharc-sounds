// ENGMODEL-OWNER-UNIT: FU-SND-SOUNDC
//! One control of a source's UI description: the parameter and the picture of it.

use crate::faust::Program;
use crate::Diagnostic;
use soundpack::json::{num32, Json};
use soundpack::limits;
use soundpack::module::{Param, PF_HOLD, PF_INT, PF_IR, PF_MODEL, PF_SMOOTH, PF_TEMPO};

/// A place a value is written to: a member of a program's structure.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Zone {
    pub program: Program,
    pub var: String,
}

#[derive(Debug, Clone)]
pub struct Control {
    /// Faust's name of the element (`hslider`, `button`, ...).
    pub kind: String,
    pub label: String,
    pub meta: Vec<(String, String)>,
    pub zone: Zone,
    pub init: f32,
    pub min: f32,
    pub max: f32,
    pub step: f32,
    /// The top-level group it is in ("" for none).
    pub group: String,
    /// Every group it is in, but for the outermost and those without a name.
    pub path: Vec<String>,
}

/// The key/value pairs of a Faust `meta` array.
// TRLC-LINKS: REQ-SND-612
pub fn pairs(j: Option<&Json>) -> Vec<(String, String)> {
    let objects = j.map_or(&[][..], Json::items);
    objects
        .iter()
        .flat_map(Json::members)
        .filter_map(|(k, v)| Some((k.clone(), v.str()?.to_string())))
        .collect()
}

/// Where a UI element is: its program, depth and top-level group.
struct Place<'a> {
    program: Program,
    depth: u32,
    group: &'a str,
    path: &'a [String],
}

/// The controls of a program's UI description in order.
// TRLC-LINKS: REQ-SND-612
pub fn controls(ui: &Json, program: Program) -> Result<Vec<Control>, Diagnostic> {
    let mut out = Vec::new();
    for root in ui.items() {
        let at = Place {
            program,
            depth: 0,
            group: "",
            path: &[],
        };
        walk(root, &at, &mut out)?;
    }
    Ok(out)
}

// TRLC-LINKS: REQ-SND-612
fn walk(j: &Json, at: &Place<'_>, out: &mut Vec<Control>) -> Result<(), Diagnostic> {
    let kind = j.get("type").and_then(Json::str).unwrap_or("");
    if kind == "soundfile" {
        return Err(Diagnostic::error(
            "soundfile is not supported: a module has no files",
        ));
    }
    if !kind.ends_with("group") {
        out.push(Control::read(j, at));
        return Ok(());
    }
    let label = j.get("label").and_then(Json::str).unwrap_or("").trim();
    // ("0x00" is Faust's name of an anonymous group)
    let named = at.depth > 0 && !["", "0x00"].contains(&label);
    let mut path = at.path.to_vec();
    path.extend(named.then(|| label.to_string()));
    let inside = Place {
        program: at.program,
        depth: at.depth + 1,
        group: if at.depth == 1 && label != "0x00" {
            label
        } else {
            at.group
        },
        path: &path,
    };
    let items = j.get("items").map_or(&[][..], Json::items);
    check_order(items)?;
    items.iter().try_for_each(|i| walk(i, &inside, out))
}

/// Refuses a group whose order prefixes have not all the same length: Faust sorts them as text, `[10]`
/// before `[2]`.
// TRLC-LINKS: REQ-SND-629
fn check_order(items: &[Json]) -> Result<(), Diagnostic> {
    let number = |j: &Json| {
        let keys = pairs(j.get("meta")).into_iter().map(|(k, _)| k);
        keys.filter(|k| k.bytes().all(|c| c.is_ascii_digit()))
            .find(|k| !k.is_empty())
    };
    let ordered = items.iter().filter_map(|j| Some((j, number(j)?)));
    let ordered: Vec<_> = ordered.collect();
    let long = ordered.iter().map(|(_, n)| n).max_by_key(|n| n.len());
    let short = ordered.iter().min_by_key(|(_, n)| n.len());
    let (Some((j, n)), Some(long)) = (short, long) else {
        return Ok(());
    };
    let digits = long.len();
    if n.len() == digits {
        return Ok(());
    }
    let label = j.get("label").and_then(Json::str).unwrap_or("");
    Err(Diagnostic::error(format!(
        "{label}: write its order [{n}] as [{n:0>digits$}], for another of its group has [{long}] (Faust sorts [10] before [2])"
    )))
}

/// The number N of `WHAT N`, as `key 60` or `ctrl 74`.
// TRLC-LINKS: REQ-SND-617
pub fn numbered(text: &str, what: &str) -> Option<u32> {
    let rest = text.strip_prefix(what)?;
    rest.split_whitespace().next()?.parse().ok()
}

/// Whether `[midi:TEXT]` is the pitch wheel.
// TRLC-LINKS: REQ-SND-615
pub fn is_wheel(text: &str) -> bool {
    text.starts_with("pitchwheel") || text.starts_with("pitchbend")
}

/// What the figures of a control may be, for a control whose own are not.
// TRLC-LINKS: REQ-SND-969
fn figures_text() -> String {
    let most = limits::CONTROL_MOST;
    let least = 1.0 / limits::CONTROL_PARTS as f32;
    format!("no value may be above {most}, no step, span or lowest value below {least} but 0, and there may be {most} steps")
}

// TRLC-LINKS: REQ-SND-612
fn whole(x: f32) -> bool {
    x == x.trunc() && x.abs() < 1e6
}

impl Control {
    // TRLC-LINKS: REQ-SND-612
    fn read(j: &Json, at: &Place<'_>) -> Control {
        let text = |k: &str| j.get(k).and_then(Json::str).unwrap_or("").to_string();
        let num = |k: &str, d: f64| j.get(k).and_then(Json::num).unwrap_or(d) as f32;
        let kind = text("type");
        let switch = kind == "checkbox" || kind == "button";
        Control {
            label: text("label").trim().to_string(),
            meta: pairs(j.get("meta")),
            zone: Zone {
                program: at.program,
                var: text("varname"),
            },
            init: num("init", 0.0),
            min: num("min", 0.0),
            max: num("max", 1.0),
            step: num("step", if switch { 1.0 } else { 0.0 }),
            group: at.group.to_string(),
            path: at.path.to_vec(),
            kind,
        }
    }

    // TRLC-LINKS: REQ-SND-612
    pub fn get(&self, k: &str) -> Option<&str> {
        let m = self.meta.iter().find(|(n, _)| n == k);
        m.map(|(_, v)| v.as_str())
    }

    // TRLC-LINKS: REQ-SND-612
    pub fn is_hidden(&self) -> bool {
        self.get("hidden") == Some("1")
    }

    // TRLC-LINKS: REQ-SND-612
    pub fn is_meter(&self) -> bool {
        self.kind.ends_with("bargraph")
    }

    /// The tempo control, which the engine writes.
    // TRLC-LINKS: REQ-SND-620
    pub fn is_tempo(&self) -> bool {
        self.label == "tempo"
    }

    /// What it follows of MIDI: the texts of `[midi:...]`.
    // TRLC-LINKS: REQ-SND-617
    pub fn follows(&self) -> impl Iterator<Item = &str> {
        let hits = self.meta.iter().filter(|(k, _)| k == "midi");
        hits.map(|(_, v)| v.trim())
    }

    /// The numbers N of `[midi:WHAT N]`.
    // TRLC-LINKS: REQ-SND-617
    pub fn midi(&self, what: &str) -> Vec<u32> {
        self.follows().filter_map(|v| numbered(v, what)).collect()
    }

    /// The choices of the style `menu{'a':0;'b':1}` or `radio{...}`.
    // TRLC-LINKS: REQ-SND-612
    fn choices(&self) -> Option<Vec<(String, f32)>> {
        let (_, body) = self.get("style")?.split_once('{')?;
        let body = body.strip_suffix('}').unwrap_or(body);
        let one = |item: &str| {
            let (l, x) = item.rsplit_once(':')?;
            let label = l.trim().trim_matches('\'').to_string();
            Some((label, x.trim().parse().ok()?))
        };
        let items = body.split(';').filter(|s| !s.trim().is_empty());
        let v: Vec<_> = items.map(one).collect::<Option<_>>()?;
        (!v.is_empty()).then_some(v)
    }

    /// Whether every value it can take is a whole number.
    // TRLC-LINKS: REQ-SND-612
    fn is_integer(&self) -> bool {
        if ![self.min, self.max, self.init].iter().all(|x| whole(*x)) {
            return false;
        }
        match self.choices() {
            Some(l) => l.iter().all(|(_, x)| whole(*x)),
            None if self.kind == "nentry" => whole(self.step) && self.step >= 1.0,
            None => self.kind == "checkbox" || self.kind == "button",
        }
    }

    /// The flag of the library item it chooses (0: none).
    // TRLC-LINKS: REQ-SND-612
    fn resource(&self) -> Result<u32, String> {
        match self.get("resource") {
            None => Ok(0),
            Some("ir") => Ok(PF_IR),
            Some("model") => Ok(PF_MODEL),
            Some(r) => Err(format!("unknown resource {r}")),
        }
    }

    /// The flags with that of `[hold:1]`: while this switch is on the sound holds its level.
    // TRLC-LINKS: REQ-SND-612
    fn flags(&self) -> Result<u32, String> {
        let own = self.own_flags()?;
        match self.get("hold") {
            None => Ok(own),
            Some("1") if self.kind == "checkbox" => Ok(own | PF_HOLD),
            Some(_) => Err("[hold:1] needs a checkbox".into()),
        }
    }

    // TRLC-LINKS: REQ-SND-612
    fn own_flags(&self) -> Result<u32, String> {
        if self.is_tempo() {
            return Ok(PF_TEMPO);
        }
        let item = self.resource()?;
        if self.is_integer() {
            return Ok(PF_INT | item);
        }
        if item != 0 {
            return Err("[resource:...] needs an nentry with whole numbers".into());
        }
        let smooth = self.choices().is_none() && self.get("smooth") != Some("0");
        Ok(if smooth { PF_SMOOTH } else { 0 })
    }

    /// The parameter it makes.
    // TRLC-LINKS: REQ-SND-612
    pub fn param(&self) -> Result<Param, Diagnostic> {
        let fail = |m: String| Diagnostic::error(format!("{}: {m}", self.label));
        if self.label.is_empty() {
            return Err(Diagnostic::error("a control has no label"));
        }
        let ordered = self.min < self.max;
        if !ordered || !(self.min..=self.max).contains(&self.init) {
            return Err(fail(format!(
                "the default {} is not in the range {}..{}",
                self.init, self.min, self.max
            )));
        }
        let p = Param {
            min: self.min,
            max: self.max,
            default: self.init,
            step: self.step.max(0.0),
            flags: self.flags().map_err(fail)?,
        };
        p.check().map_err(|_| fail(figures_text()))?;
        Ok(p)
    }

    /// The widget's name in the UI tree.
    // TRLC-LINKS: REQ-SND-612
    fn widget(&self) -> &'static str {
        const STYLES: [(&str, &str); 4] = [
            ("menu", "menu"),
            ("radio", "radio"),
            ("numerical", "number"),
            ("knob", "knob"),
        ];
        const KINDS: [(&str, &str); 6] = [
            ("hbargraph", "meter"),
            ("vbargraph", "meter"),
            ("checkbox", "switch"),
            ("button", "button"),
            ("nentry", "number"),
            ("vslider", "slider"),
        ];
        let style = self.get("style").unwrap_or("");
        let plain = self.is_meter() || self.kind == "checkbox" || self.kind == "button";
        let styled = STYLES.iter().find(|(s, _)| !plain && style.starts_with(s));
        let by_kind = || KINDS.iter().find(|(k, _)| *k == self.kind);
        styled.or_else(by_kind).map_or("knob", |(_, w)| w)
    }

    /// Its item on a page; `index` is that of its parameter or meter.
    // TRLC-LINKS: REQ-SND-612
    pub fn item(&self, index: usize) -> Json {
        let curved = self.get("scale").filter(|s| ["log", "exp"].contains(s));
        let scale = curved.unwrap_or("lin");
        let mut m: Vec<(String, Json)> = vec![
            ("p".into(), Json::Num(index as f64)),
            ("label".into(), self.label.as_str().into()),
            ("widget".into(), self.widget().into()),
            ("scale".into(), scale.into()),
        ];
        if self.is_meter() {
            m.push(("min".into(), num32(self.min)));
            m.push(("max".into(), num32(self.max)));
        }
        for (key, name) in [("unit", "unit"), ("tooltip", "tip")] {
            m.extend(self.get(key).map(|t| (name.into(), t.into())));
        }
        if let Some(l) = self.choices() {
            let pair = |(n, x): &(String, f32)| Json::Arr(vec![n.as_str().into(), num32(*x)]);
            m.push(("choices".into(), Json::Arr(l.iter().map(pair).collect())));
        }
        Json::Obj(m)
    }
}
