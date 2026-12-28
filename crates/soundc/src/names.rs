// ENGMODEL-OWNER-UNIT: FU-SND-SOUNDC
//! The names of a module's controls. A preset, a knob and a MIDI map know a control by its name, so
//! each has one of its own: a label that stands in several groups gets the names of its groups in
//! front, as many as it takes, from the inside out (docs/sound-modules.md §4).

use crate::control::Control;

/// Whether both are one control of the module, which the voices and the effect share.
// TRLC-LINKS: REQ-SND-131
fn is_shared(a: &Control, b: &Control) -> bool {
    a.zone.program != b.zone.program && a.param().ok() == b.param().ok()
}

/// The label behind the names of the `depth` groups right around it.
// TRLC-LINKS: REQ-SND-131
fn name(c: &Control, depth: usize) -> String {
    let groups = &c.path[c.path.len() - depth..];
    let words = groups.iter().chain([&c.label]);
    words.map(String::as_str).collect::<Vec<_>>().join(" ")
}

/// Gives the controls their names, in place of their labels. Two that are in the same groups keep one.
// TRLC-LINKS: REQ-SND-131
pub fn qualify(mut all: Vec<&mut Control>) {
    let mut depths = vec![0; all.len()];
    loop {
        let names: Vec<String> = all.iter().zip(&depths).map(|(c, d)| name(c, *d)).collect();
        let is_taken = |i: usize| {
            let mut others = (0..all.len()).filter(|&j| j != i && names[j] == names[i]);
            others.any(|j| !is_shared(all[i], all[j]))
        };
        let short = |i: &usize| depths[*i] < all[*i].path.len() && is_taken(*i);
        let longer: Vec<usize> = (0..all.len()).filter(short).collect();
        if longer.is_empty() {
            all.iter_mut().zip(names).for_each(|(c, n)| c.label = n);
            return;
        }
        longer.into_iter().for_each(|i| depths[i] += 1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::control::controls;
    use crate::faust::Program;
    use soundpack::json::Json;

    /// The controls of a text such as `A(x y) B(x)`, whose names before parentheses are groups; `x!` has
    /// another range than `x`.
    // TRLC-LINKS: REQ-SND-131
    fn read(text: &str, program: Program) -> Vec<Control> {
        let spaced = text.replace('(', " ( ").replace(')', " ) ");
        let mut json = String::new();
        let mut words = spaced.split_whitespace().peekable();
        while let Some(w) = words.next() {
            if w == ")" {
                json = format!("{}]}},", json.trim_end_matches(','));
            } else if words.next_if_eq(&"(").is_some() {
                json += &format!(r#"{{"type":"vgroup","label":"{w}","items":["#);
            } else {
                let (label, max) = w.strip_suffix('!').map_or((w, 1), |label| (label, 2));
                json += &format!(
                    r#"{{"type":"hslider","label":"{label}","varname":"v","init":0,"min":0,"max":{max},"step":0.1}},"#
                );
            }
        }
        let items = json.trim_end_matches(',');
        let json = format!(r#"[{{"type":"vgroup","label":"Top","items":[{items}]}}]"#);
        controls(&Json::parse(&json).unwrap(), program).unwrap()
    }

    // TRLC-LINKS: REQ-SND-131
    fn names(voice: &str, effect: &str) -> String {
        let mut all = read(voice, Program::Process);
        all.extend(read(effect, Program::Effect));
        qualify(all.iter_mut().collect());
        let labels: Vec<&str> = all.iter().map(|c| c.label.as_str()).collect();
        labels.join(",")
    }

    #[test]
    // TRLC-LINKS: REQ-SND-131
    fn a_label_in_several_groups_gets_their_names() {
        for (voice, effect, wanted) in [
            ("a A(b) B(c)", "", "a,b,c"),
            ("A(x y) B(x)", "", "A x,y,B x"),
            ("x A(x)", "", "x,A x"),
            ("A(E(x)) B(E(x)) C(x)", "", "A E x,B E x,C x"),
            ("0x00(x) A(x)", "", "x,A x"),
            // the voices and the effect share a control
            ("x", "x", "x,x"),
            ("A(x)", "B(x)", "x,x"),
            ("A(x) B(x)", "x", "A x,B x,x"),
            // two controls, as they differ
            ("A(x)", "B(x!)", "A x,B x"),
            // one group with both: nothing tells them apart
            ("A(x x)", "", "A x,A x"),
        ] {
            assert_eq!(names(voice, effect), wanted, "{voice} | {effect}");
        }
    }
}
