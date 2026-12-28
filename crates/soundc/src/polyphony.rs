// ENGMODEL-OWNER-UNIT: FU-SND-SOUNDC
//! How many voices a Faust program asks for (docs/sound-modules.md §4): with a line of its own,
//! `declare nvoices "8";`, or in Faust's list, `declare options "[midi:on][nvoices:8]";`.

use crate::{Diagnostic, Severity};

const MAX_VOICES: u64 = 16;

/// The voices of a program (0: it is no instrument), and what its author should know about them.
#[derive(Debug, Default)]
pub struct Voices {
    pub count: u32,
    pub notes: Vec<Diagnostic>,
}

/// The entries `[key:value]` of a list of options.
// TRLC-LINKS: REQ-SND-098
fn entries(options: &str) -> Vec<(&str, &str)> {
    let texts = options.split(['[', ']']).map(str::trim);
    let named = texts.filter(|t| !t.is_empty());
    let pairs = named.map(|t| t.split_once(':').unwrap_or((t, "")));
    pairs.map(|(k, v)| (k.trim(), v.trim())).collect()
}

// TRLC-LINKS: REQ-SND-098
fn number(text: &str) -> Result<u64, Diagnostic> {
    let wrong = |_| Diagnostic::error(format!("nvoices must be a whole number, not {text}"));
    text.trim().parse().map_err(wrong)
}

impl Voices {
    /// From the program's own line and its options; the line wins.
    // TRLC-LINKS: REQ-SND-098, REQ-SND-099
    pub fn declared(own: Option<&str>, options: Option<&str>) -> Result<Voices, Diagnostic> {
        let mut v = Voices::default();
        let entries = entries(options.unwrap_or(""));
        for (key, _) in entries
            .iter()
            .filter(|e| !["midi", "nvoices"].contains(&e.0))
        {
            let text = format!("declare options: {key} means nothing to the unit and is ignored");
            v.notes.push(Diagnostic::new(Severity::Info, text));
        }
        let listed = entries.iter().find(|e| e.0 == "nvoices");
        let listed = listed.map(|e| number(e.1)).transpose()?;
        let own = own.map(number).transpose()?;
        if let (Some(a), Some(b)) = (own, listed) {
            if a != b {
                v.warn(format!(
                    "declare nvoices says {a} and declare options {b}: {a} counts"
                ));
            }
        }
        let asked = own.or(listed).unwrap_or(0);
        if asked > MAX_VOICES {
            v.warn(format!(
                "nvoices {asked}: an instrument has at most {MAX_VOICES} voices, and gets those"
            ));
        }
        v.count = asked.min(MAX_VOICES) as u32;
        Ok(v)
    }

    // TRLC-LINKS: REQ-SND-099
    fn warn(&mut self, text: String) {
        self.notes.push(Diagnostic::new(Severity::Warning, text));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The voices, and a word of each note.
    // TRLC-LINKS: REQ-SND-098
    fn told(own: Option<&str>, options: Option<&str>, words: &[&str]) -> u32 {
        let v = Voices::declared(own, options).unwrap();
        let texts: Vec<&str> = v.notes.iter().map(|n| n.message.as_str()).collect();
        assert_eq!(texts.len(), words.len(), "{texts:?}");
        for (text, word) in texts.iter().zip(words) {
            assert!(text.contains(word), "{text}");
        }
        v.count
    }

    #[test]
    // TRLC-LINKS: REQ-SND-098
    fn voices_are_declared_by_a_line_or_in_the_options() {
        for (own, options, count) in [
            (None, None, 0),
            (Some("8"), None, 8),
            (None, Some("[midi:on][nvoices:8]"), 8),
            (None, Some(" [ nvoices : 1 ] [midi:on]"), 1),
            (None, Some("[midi:on]"), 0),
            (Some("4"), Some("[nvoices:4]"), 4),
            (Some("16"), None, 16),
        ] {
            assert_eq!(told(own, options, &[]), count, "{own:?} {options:?}");
        }
    }

    #[test]
    // TRLC-LINKS: REQ-SND-099
    fn what_the_unit_does_otherwise_is_told() {
        assert_eq!(told(Some("4"), Some("[nvoices:8]"), &["4 counts"]), 4);
        assert_eq!(told(Some("0"), Some("[nvoices:8]"), &["0 counts"]), 0);
        assert_eq!(told(Some("17"), None, &["at most 16"]), 16);
        assert_eq!(told(None, Some("[nvoices:64]"), &["at most 16"]), 16);
        let both = &["osc means nothing", "http means nothing"];
        assert_eq!(told(None, Some("[osc:on][nvoices:2][http]"), both), 2);
    }

    #[test]
    // TRLC-LINKS: REQ-SND-098
    fn a_number_that_is_none_is_refused() {
        for (own, options) in [
            (Some("many"), None),
            (Some("-1"), None),
            (None, Some("[nvoices:]")),
            (Some("4"), Some("[nvoices:2.5]")),
        ] {
            let e = Voices::declared(own, options).unwrap_err();
            assert!(e.message.contains("whole number"), "{}", e.message);
        }
    }
}
