// ENGMODEL-OWNER-UNIT: FU-SND-SOUNDC
//! The C that says where a module's controls are, and that reads its meters. A constant table holds the
//! place of each control's member, so that a write takes the same time for each and can only reach
//! those members.

use crate::control::Zone;
use crate::faust::Program;
use crate::ui::Ui;
use std::fmt::Write;

/// The controls of a module by number: its parameters, then those that only notes, keys and MIDI
/// controllers move. A control may be a member of both programs.
#[derive(Debug, Default)]
pub struct Controls(Vec<Vec<Zone>>);

/// The number no control has.
pub const NONE: &str = "0xFFFFFFFFu";

impl Controls {
    /// The drum keys come right after the parameters, in their order.
    // TRLC-LINKS: REQ-SND-612
    pub fn new(ui: &Ui, keys: &[&Zone]) -> Controls {
        let mut c = Controls(ui.zones.clone());
        c.0.extend(keys.iter().map(|z| vec![(*z).clone()]));
        for z in ui.ctrls.iter().map(|c| &c.zone).chain(&voice(ui, "bend")) {
            if c.find(z).is_none() {
                c.0.push(vec![z.clone()]);
            }
        }
        c
    }

    // TRLC-LINKS: REQ-SND-612
    fn find(&self, z: &Zone) -> Option<usize> {
        self.0.iter().position(|c| c.len() == 1 && c[0] == *z)
    }

    /// The number of the control that is this member alone.
    // TRLC-LINKS: REQ-SND-612
    pub fn number(&self, z: &Zone) -> String {
        self.find(z).map_or(NONE.into(), |k| format!("{k}u"))
    }

    /// How many there are.
    // TRLC-LINKS: REQ-SND-612
    pub fn count(&self) -> usize {
        self.0.len()
    }

    /// The word of the program's structure that each control is, by number.
    // TRLC-LINKS: REQ-SND-612
    pub fn places(&self, program: Program) -> Vec<String> {
        let class = program.class();
        let place = |zones: &Vec<Zone>| {
            let own = zones.iter().find(|z| z.program == program);
            own.map_or("HX_NOWHERE".into(), |z| {
                format!("__builtin_offsetof({class}, {}) / sizeof(uint32_t)", z.var)
            })
        };
        self.0.iter().map(place).collect()
    }
}

/// The control of the voices with this name, if there is one.
// TRLC-LINKS: REQ-SND-615
pub fn voice(ui: &Ui, name: &str) -> Option<Zone> {
    let hit = ui.voice.iter().find(|(n, _)| n == name)?;
    Some(Zone {
        program: Program::Process,
        var: hit.1.clone(),
    })
}

/// Where the allocator writes the pitch, the level and the gate of voice k, and in which unit: a pitch
/// is a frequency (`freq`) or the number of the note (`key`), a level 0 to 1 (`gain`) or 0 to 127 (`vel`).
// TRLC-LINKS: REQ-SND-615
pub fn notes(ui: &Ui) -> String {
    let (key, gain) = (voice(ui, "key"), voice(ui, "gain"));
    let pitch = if key.is_some() {
        "HX_NUMBER"
    } else {
        "hx_freq"
    };
    let number = gain.is_none() && voice(ui, "vel").is_some();
    let level = if number { "HX_VELOCITY" } else { "" };
    let mut c = format!("#define HX_PITCH(note) {pitch}(note)\n#define HX_LEVEL(v) {level}(v)\n");
    for (name, zone) in [
        ("FREQ", key.or(voice(ui, "freq"))),
        ("GAIN", gain.or(voice(ui, "vel"))),
        ("GATE", voice(ui, "gate")),
    ] {
        let at = zone.map_or("(s)->unused".into(), |z| format!("(s)->v[k].{}", z.var));
        let _ = writeln!(c, "#define HX_{name}(s, k) (&{at})");
    }
    c
}

/// `HX_SPREAD(s, k)`: a control that notes move and that is in several groups has a member in each; the
/// allocator writes the first, which this copies to the others of voice k, in the unit of each.
// TRLC-LINKS: REQ-SND-615
pub fn spread(ui: &Ui) -> String {
    let mut copies = String::new();
    for (from, to, unit) in [
        ("freq", "freq", ""),
        ("key", "key", ""),
        ("key", "freq", "hx_freq((uint32_t)"),
        ("gain", "gain", ""),
        ("vel", "vel", ""),
        ("gain", "vel", "HX_VELOCITY("),
        ("gate", "gate", ""),
        ("bend", "bend", ""),
    ] {
        let Some(first) = voice(ui, from).map(|z| z.var) else {
            continue;
        };
        let end = if unit.is_empty() { "" } else { ")" };
        let vars = ui.voice.iter().filter(|(n, _)| n == to).map(|(_, v)| v);
        for other in vars.filter(|v| **v != first) {
            let _ = write!(copies, " (s)->v[k].{other} = {unit}(s)->v[k].{first}{end};");
        }
    }
    format!("#define HX_SPREAD(s, k) do {{{copies} }} while (0)\n")
}

/// `hx_read_meters(s, v)`: the values of the meters; of the voices the one of largest magnitude.
// TRLC-LINKS: REQ-SND-618
pub fn meters(zones: &[Zone]) -> String {
    let (mut first, mut others) = (String::new(), String::new());
    for (i, z) in zones.iter().enumerate() {
        let var = &z.var;
        let _ = match z.program {
            Program::Effect => writeln!(first, "    v[{i}] = s->e.{var};"),
            Program::Process => {
                let _ = writeln!(first, "    v[{i}] = s->v[0].{var};");
                writeln!(others, "        v[{i}] = hx_louder(v[{i}], s->v[k].{var});")
            }
        };
    }
    format!(
        "static void hx_read_meters(const hx_state *s, float *v)\n{{\n    uint32_t k;\n{first}    for (k = 1; k < HX_NV; k++) {{\n{others}    }}\n}}\n"
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::Ctrl;

    // TRLC-LINKS: REQ-SND-612
    fn zone(program: Program, var: &str) -> Zone {
        Zone {
            program,
            var: var.into(),
        }
    }

    #[test]
    // TRLC-LINKS: REQ-SND-612, REQ-SND-617
    fn a_control_of_both_programs_has_one_number_and_a_controller_another() {
        let (a, b) = (zone(Program::Process, "a"), zone(Program::Effect, "b"));
        let ui = Ui {
            zones: vec![vec![a.clone(), b.clone()]],
            ctrls: vec![Ctrl {
                number: 7,
                zone: b.clone(),
                min: 0.0,
                max: 1.0,
            }],
            ..Ui::default()
        };
        let c = Controls::new(&ui, &[]);
        assert_eq!((c.number(&a), c.number(&b)), (NONE.into(), "1u".into()));
        assert_eq!(c.count(), 2);
        let b = "__builtin_offsetof(fx, b) / sizeof(uint32_t)";
        assert_eq!(c.places(Program::Effect), [b, b]);
        let a = "__builtin_offsetof(md, a) / sizeof(uint32_t)";
        assert_eq!(c.places(Program::Process), [a, "HX_NOWHERE"]);
    }
}
