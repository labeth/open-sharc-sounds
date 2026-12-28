// ENGMODEL-OWNER-UNIT: FU-SND-SOUNDC
//! A source text and the files of our own it needs. A module carries both in one text, so that
//! whoever receives it can build it: the source as it was written, then each file after a line
//! `//@file NAME`. The standard Faust libraries are not carried: every Faust has them.

/// Starts a file of a bundle.
const MARK: &str = "//@file ";

/// A file beside the source: its plain name and text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct File {
    pub name: String,
    pub text: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Source {
    pub text: String,
    pub files: Vec<File>,
}

/// A name without a directory: a bundle may come from anybody.
// TRLC-LINKS: REQ-SND-622
fn is_plain(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('.')
        && name
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
}

/// The files a text names: `import("X")`, `library("X")`, `component("X")`, `#include "X"`.
// TRLC-LINKS: REQ-SND-622
fn references(text: &str) -> Vec<&str> {
    let calls = ["import(\"", "library(\"", "component(\"", "#include \""];
    let after = |call: &str| -> Vec<&str> {
        let ends = text.split(call).skip(1);
        ends.filter_map(|r| r.split('"').next()).collect()
    };
    calls.iter().flat_map(|c| after(c)).collect()
}

/// The end of the comment or string that a text starts with; 0 for neither, None if it never ends.
// TRLC-LINKS: REQ-SND-619
fn skipped(text: &str) -> Option<usize> {
    let after = |start: usize, end: &str| Some(start + text[start..].find(end)? + end.len());
    match text.as_bytes() {
        [b'/', b'/', ..] => after(2, "\n"),
        [b'/', b'*', ..] => after(2, "*/"),
        [b'"', ..] => after(1, "\""),
        _ => Some(0),
    }
}

/// The definitions of a Faust text without comments, strings and what stands in braces.
// TRLC-LINKS: REQ-SND-619
fn top_level(text: &str) -> String {
    let (mut out, mut depth, mut rest) = (String::new(), 0, text);
    while let Some(c) = rest.chars().next() {
        let Some(n) = skipped(rest) else { break };
        rest = &rest[n.max(c.len_utf8())..];
        match c {
            _ if n > 0 => {}
            '{' => depth += 1,
            '}' => depth -= 1,
            _ if depth == 0 => out.push(c),
            _ => {}
        }
    }
    out
}

impl Source {
    /// Takes a bundle apart.
    // TRLC-LINKS: REQ-SND-622
    pub fn parse(bundle: &str) -> Result<Source, String> {
        let mut s = Source::default();
        let mut to = &mut s.text;
        for l in bundle.split_inclusive('\n') {
            let Some(name) = l.strip_prefix(MARK) else {
                to.push_str(l);
                continue;
            };
            let name = name.trim();
            if !is_plain(name) {
                return Err(format!("{name}: not the name of a file in a source"));
            }
            s.files.push(File {
                name: name.into(),
                text: String::new(),
            });
            to = match s.files.last_mut() {
                Some(f) => &mut f.text,
                None => &mut s.text,
            };
        }
        Ok(s)
    }

    /// The text that [`Source::parse`] reads.
    // TRLC-LINKS: REQ-SND-622
    pub fn bundle(&self) -> String {
        let mut s = self.text.clone();
        for f in &self.files {
            if !s.ends_with('\n') {
                s.push('\n');
            }
            s.push_str(&format!("{MARK}{}\n{}", f.name, f.text));
        }
        s
    }

    // TRLC-LINKS: REQ-SND-622
    pub fn file(&self, name: &str) -> Option<&str> {
        let f = self.files.iter().find(|f| f.name == name)?;
        Some(&f.text)
    }

    /// Adds every file the source and its files name that `find` knows; the others are left to
    /// Faust (its libraries) or to the compiler (block.h).
    // TRLC-LINKS: REQ-SND-622
    pub fn collect(&mut self, find: &dyn Fn(&str) -> Option<String>) {
        self.add(&self.text.clone(), find);
        let mut next = 0;
        while let Some(f) = self.files.get(next) {
            self.add(&f.text.clone(), find);
            next += 1;
        }
    }

    /// Adds the files `text` names.
    // TRLC-LINKS: REQ-SND-622
    fn add(&mut self, text: &str, find: &dyn Fn(&str) -> Option<String>) {
        for name in references(text).into_iter().filter(|n| is_plain(n)) {
            let new = self.file(name).is_none();
            self.files
                .extend(find(name).filter(|_| new).map(|text| File {
                    name: name.into(),
                    text,
                }));
        }
    }

    /// Whether a Faust source defines `effect`, the program after the voices.
    // TRLC-LINKS: REQ-SND-619
    pub fn defines_effect(&self) -> bool {
        let top = top_level(&self.text);
        let mut names = top
            .split(';')
            .filter_map(|s| s.trim_start().strip_prefix("effect"));
        names.any(|rest| rest.trim_start().starts_with(['=', '(']))
    }

    /// The text, a file `name`, with the first `#include "X"` of each carried file replaced by the
    /// file, in the files too, and the later ones left out. `#line` says where each part is from.
    // TRLC-LINKS: REQ-SND-611, REQ-SND-072
    pub fn with_includes(&self, name: &str) -> String {
        let mut out = String::new();
        self.expand((name, &self.text), &mut Vec::new(), &mut out);
        out
    }

    /// Appends `text` to `out`; `used` names the files that are in it already.
    // TRLC-LINKS: REQ-SND-611
    fn expand<'a>(
        &'a self,
        (own, text): (&str, &'a str),
        used: &mut Vec<&'a str>,
        out: &mut String,
    ) {
        out.push_str(&format!("#line 1 \"{own}\"\n"));
        for (k, line) in text.lines().enumerate() {
            let Some((name, file)) = self.included(line) else {
                out.push_str(line);
                out.push('\n');
                continue;
            };
            if !used.contains(&name) {
                used.push(name);
                self.expand((name, file), used, out);
            }
            out.push_str(&format!("#line {} \"{own}\"\n", k + 2));
        }
    }

    /// The carried file an `#include` line names, and its text.
    // TRLC-LINKS: REQ-SND-611
    fn included<'a>(&'a self, line: &'a str) -> Option<(&'a str, &'a str)> {
        let include = line.trim_start().starts_with("#include");
        let name = references(line).first().copied().filter(|_| include)?;
        Some((name, self.file(name)?))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // TRLC-LINKS: REQ-SND-622
    fn library(name: &str) -> Option<String> {
        match name {
            "a.lib" => Some("import(\"stdfaust.lib\");\nb = library(\"b.lib\");\n".into()),
            "b.lib" => Some("x = 1;".into()),
            _ => None,
        }
    }

    #[test]
    // TRLC-LINKS: REQ-SND-622
    fn a_bundle_carries_the_files_a_source_needs() {
        let text = "import(\"stdfaust.lib\"); import(\"a.lib\");\nprocess = _;";
        let mut s = Source {
            text: text.into(),
            files: Vec::new(),
        };
        s.collect(&library);
        let names: Vec<&str> = s.files.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(names, ["a.lib", "b.lib"]);
        let back = Source::parse(&s.bundle()).unwrap();
        assert_eq!(back.files, s.files);
        assert_eq!(back.text.trim_end(), text);
        assert_eq!(back.bundle(), s.bundle());
    }

    #[test]
    // TRLC-LINKS: REQ-SND-622
    fn a_bundle_cannot_name_a_path() {
        for name in ["../x.lib", "/etc/passwd", "a/b.lib", ".profile", ""] {
            assert!(Source::parse(&format!("x;\n//@file {name}\ny")).is_err());
        }
    }

    #[test]
    // TRLC-LINKS: REQ-SND-611
    fn includes_of_carried_files_are_replaced() {
        let s =
            Source::parse("#include \"block.h\"\n#include \"t.h\"\nint x;\n//@file t.h\nint t;");
        assert_eq!(
            s.unwrap().with_includes("s.c"),
            "#line 1 \"s.c\"\n#include \"block.h\"\n#line 1 \"t.h\"\nint t;\n#line 3 \"s.c\"\nint x;\n"
        );
    }

    /// Files that include each other end, and each is in the text once.
    #[test]
    // TRLC-LINKS: REQ-SND-611
    fn includes_in_included_files_are_replaced_once() {
        let text = "#include \"a.h\"\n#include \"b.h\"\nint x;\n\
                    //@file a.h\n#include \"b.h\"\nint a;\n\
                    //@file b.h\n#include \"a.h\"\nint b;";
        let s = Source::parse(text).unwrap();
        let c = s.with_includes("s.c");
        let own = c.lines().filter(|l| !l.starts_with("#line"));
        assert_eq!(own.collect::<Vec<_>>(), ["int b;", "int a;", "int x;"]);
    }

    #[test]
    // TRLC-LINKS: REQ-SND-619
    fn effect_is_found_at_the_top_level_only() {
        let s = |t: &str| Source::parse(t).unwrap().defines_effect();
        assert!(s("process = _;\neffect = _;") && s("effect=_;"));
        for t in [
            "process = _; effect = _;",
            "process = _;\n  effect\n = _;",
            "/* a */ effect(x) = x;",
            "declare name \"{//\"; effect = _;",
            "process = a with { a = _; }; // {\neffect = _;",
        ] {
            assert!(s(t), "{t}");
        }
        for t in [
            "effects = _;",
            "process = effect with {\n  effect = 1;\n};",
            "process = a with { a = _; effect = a; };",
            "// effect = _;",
            "/*\neffect = _;\n*/ process = _;",
            "a = \";effect = 1\";",
            "process = _; /* effect = _;",
        ] {
            assert!(!s(t), "{t}");
        }
    }
}
