// ENGMODEL-OWNER-UNIT: FU-SND-SOUNDC
//! The licences of the Faust library functions a sound uses: Faust lists them in its metadata
//! as `FILE.lib/FUNCTION:license` (or `FILE.lib/license` for a whole file). The libraries also spell
//! it `licence`, and one function has a licence without either word: `FILE.lib/FUNCTION`.

/// Whether an entry of the metadata says the licence of library code.
// TRLC-LINKS: REQ-SND-624
fn is_licence(key: &str, value: &str) -> bool {
    let Some((_, what)) = key.split_once('/') else {
        return false;
    };
    let named = |s: &str| ["license", "licence"].iter().any(|w| s.contains(w));
    let ends = |w: &&str| what.ends_with(*w);
    ["license", "licence"].iter().any(ends) || (!what.contains(':') && named(&value.to_lowercase()))
}

/// The notices to keep with the module: one line per library and distinct licence or copyright.
// TRLC-LINKS: REQ-SND-624
pub fn notices(meta: &[(String, String)]) -> String {
    let mut lines: Vec<String> = Vec::new();
    for (k, v) in meta {
        let Some((file, what)) = k.split_once('/') else {
            continue;
        };
        let line = format!("{file}: {v}");
        let notice = is_licence(k, v) || what.ends_with("copyright");
        if notice && !lines.contains(&line) {
            lines.push(line);
        }
    }
    lines.join("\n")
}

/// Whether a licence text is the GPL or AGPL itself (not the LGPL).
// TRLC-LINKS: REQ-SND-624
fn is_gpl(l: &str) -> bool {
    l.contains("GPL") && !l.contains("LGPL")
}

/// A GPL text of version 2 alone cannot go into a GPL-3 program.
// TRLC-LINKS: REQ-SND-624
fn is_version_2_only(l: &str) -> bool {
    let later = ["+", "later", "3"].iter().any(|w| l.contains(w));
    is_gpl(l) && l.contains('2') && !later
}

/// What a sound must be to contain code under the licence `l`; none when anything will do.
// TRLC-LINKS: REQ-SND-624
fn need(l: &str) -> Option<(&'static [&'static str], &'static str)> {
    const AGPL: &[&str] = &["AGPL-3.0"];
    const GPL: &[&str] = &["GPL-3.0", "AGPL-3.0"];
    if !is_gpl(l) {
        return None;
    }
    Some(if is_version_2_only(l) {
        (&[], "which cannot be part of a GPL-3.0 sound")
    } else if l.contains("AGPL") {
        (AGPL, "so the sound must be AGPL-3.0-or-later")
    } else {
        (GPL, "so the sound must be GPL-3.0-or-later")
    })
}

/// Checks that a module under the SPDX licence `own` may contain library code under the
/// licences of `meta`.
// TRLC-LINKS: REQ-SND-624
pub fn check(own: &str, meta: &[(String, String)]) -> Result<(), String> {
    for (k, l) in meta.iter().filter(|(k, l)| is_licence(k, l)) {
        let Some((fits, why)) = need(l) else {
            continue;
        };
        if !fits.iter().any(|f| own.starts_with(f)) {
            return Err(format!("{k} is under {l}, {why}"));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    // TRLC-LINKS: REQ-SND-624
    fn uses(l: &str) -> Vec<(String, String)> {
        vec![
            ("license".into(), "ignored: GPL".into()),
            ("a.lib/f:license".into(), l.into()),
            ("a.lib/g:license".into(), l.into()),
            ("a.lib/g:copyright".into(), "(c) A".into()),
        ]
    }

    #[test]
    // TRLC-LINKS: REQ-SND-624
    fn gpl_code_needs_a_gpl_module() {
        let cases = [
            ("MIT", "MIT-style STK-4.3 license", true),
            ("MIT", "LGPL with exception", true),
            ("MIT", "GPLv3", false),
            ("GPL-3.0-or-later", "GPLv3", true),
            ("GPL-3.0-or-later", "GPL2+", true),
            ("LGPL-3.0-only", "GPL2+", false),
            ("GPL-3.0-or-later", "GPL-2.0-only", false),
            ("GPL-3.0-or-later", "AGPL-3.0", false),
            ("AGPL-3.0-or-later", "AGPL-3.0", true),
        ];
        for (own, l, ok) in cases {
            assert_eq!(check(own, &uses(l)).is_ok(), ok, "{l} in {own}");
        }
    }

    #[test]
    // TRLC-LINKS: REQ-SND-624
    fn every_way_to_declare_a_licence_counts() {
        for key in [
            "a.lib/f:licence",
            "a.lib/licence",
            "a.lib/license",
            "a.lib/f",
        ] {
            let meta = [(key.to_string(), "GPL-3.0 license".to_string())];
            assert!(check("MIT", &meta).is_err(), "{key}");
            assert_eq!(notices(&meta), "a.lib: GPL-3.0 license", "{key}");
        }
        let others = ["a.lib/f:author", "a.lib/version", "licence"];
        for key in others {
            let meta = [(key.to_string(), "GPL-3.0".to_string())];
            assert!(check("MIT", &meta).is_ok(), "{key}");
            assert_eq!(notices(&meta), "", "{key}");
        }
    }

    #[test]
    // TRLC-LINKS: REQ-SND-624
    fn each_notice_is_kept_once() {
        assert_eq!(notices(&uses("GPLv3")), "a.lib: GPLv3\na.lib: (c) A");
    }
}
