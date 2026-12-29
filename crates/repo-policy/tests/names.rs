// ENGMODEL-OWNER-UNIT: FU-SND-POLICY
//! A record names no file that is not there: a requirement that rests on a test which was removed proves nothing.
//! What stands in the texts and not in this repository is listed in `names-elsewhere.txt`, each with its reason.

use repo_policy::{repo_root, tracked_files};
use std::collections::BTreeMap;
use std::path::Path;
use std::{env, fs};

const ENDS: &[&str] = &[
    "asm", "c", "css", "dsp", "h", "html", "json", "lib", "lua", "md", "mjs", "py", "qnt", "rs",
    "s", "sh", "toml", "ts", "tsx", "txt", "yml",
];

/// The records and explanations; code names its files where a compiler or a run notices.
// TRLC-LINKS: REQ-SND-050
fn is_record(file: &str) -> bool {
    match file.rsplit('.').next() {
        Some("md") => true,
        Some("yml") => file.starts_with("model/") && !file.contains("/generated/"),
        Some("txt") => file.starts_with("library/"),
        _ => false,
    }
}

/// Is a word the name of a file: not a pattern, not the end of a name, not a part of a web address?
// TRLC-LINKS: REQ-SND-050
fn is_name(word: &str) -> bool {
    let Some((stem, end)) = word.rsplit_once('.') else {
        return false;
    };
    let plain = |c: char| c.is_ascii_alphanumeric() || "_-./".contains(c);
    let whole = stem.ends_with(|c: char| c.is_ascii_alphanumeric() || c == '_');
    let bare_end = word.starts_with('.') && !word.contains('/');
    let checks = [
        ENDS.contains(&end),
        whole,
        word.chars().all(plain),
        !bare_end,
    ];
    checks.iter().all(|ok| *ok) && !word.starts_with("//")
}

/// The names of files in a text, as they are written.
// TRLC-LINKS: REQ-SND-050
fn names(text: &str) -> Vec<&str> {
    let ends = |c: char| c.is_whitespace() || "`'\"()[],;:|=#".contains(c);
    text.split(ends)
        .map(|w| w.trim_end_matches('.').trim_start_matches("./"))
        .filter(|w| is_name(w))
        .collect()
}

/// Is `name` one of the files, by its whole path or by the end of it? `../` leads out of a folder in the same repository.
// TRLC-LINKS: REQ-SND-050
fn is_there(name: &str, files: &[String]) -> bool {
    let name = name.trim_start_matches("../");
    files
        .iter()
        .any(|f| f == name || f.strip_suffix(name).is_some_and(|d| d.ends_with('/')))
}

/// The list: name -> where it is, or why it is nowhere.
// TRLC-LINKS: REQ-SND-050
fn elsewhere(list: &str) -> BTreeMap<&str, &str> {
    list.lines()
        .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
        .map(|l| l.split_once(" | ").expect("a line is: name | where"))
        .collect()
}

/// Is the file missing in the neighbour? One that does not stand beside this checkout is asked for only in a complete run.
// TRLC-LINKS: REQ-SND-050
fn lacks(repository: &Path, name: &str) -> bool {
    if repository.exists() {
        let name = if repository
            .file_name()
            .is_some_and(|n| n == "open-sound-studio")
        {
            name.strip_prefix("studio/").unwrap_or(name)
        } else {
            name
        };
        return !is_there(name, &all_files(repository));
    }
    env::var_os("TESTS_REQUIRE_TOOLS").is_some()
}

/// What is wrong with the place that the list gives for a name: no reason, or a neighbour that does not have the file.
// TRLC-LINKS: REQ-SND-050
fn fault_of(name: &str, place: &str, beside: &Path) -> Option<String> {
    let (kind, rest) = place.split_once(' ').unwrap_or((place, ""));
    match kind {
        "in" => lacks(&beside.join(rest), name).then(|| format!("{name}: not in {rest}")),
        "example:" | "made:" | "others:" | "past:" if rest.len() > 10 => None,
        _ => Some(format!("{name}: no reason: {place}")),
    }
}

/// The files of a neighbour, relative to it.
// TRLC-LINKS: REQ-SND-050
fn all_files(root: &Path) -> Vec<String> {
    let out = std::process::Command::new("git")
        .arg("-C")
        .arg(root)
        .args(["ls-files", "-z"])
        .output();
    let out = out.expect("git ls-files").stdout;
    String::from_utf8_lossy(&out)
        .split('\0')
        .map(str::to_string)
        .collect()
}

// TRLC-LINKS: REQ-SND-050
#[test]
fn names_are_found() {
    for (text, want) in [
        (
            "The test `dsp/tests/gone.rs` renders it.",
            vec!["dsp/tests/gone.rs"],
        ),
        ("Inspection of audio/worklet.ts.", vec!["audio/worklet.ts"]),
        ("library/x_test.c has a test", vec!["library/x_test.c"]),
        (
            "see [a](../docs/b.md#part), c.py:12",
            vec!["../docs/b.md", "c.py"],
        ),
        (
            "generated/*.qnt, <name>.json, https://a.org/b.html, .ui.json, link.{c,h}, 1.0",
            vec![],
        ),
    ] {
        assert_eq!(names(text), want, "{text}");
    }
    let files = [
        "docs/b.md".to_string(),
        "studio/src/audio/engine.worklet.ts".to_string(),
    ];
    assert!(is_there("../docs/b.md", &files) && is_there("audio/engine.worklet.ts", &files));
    assert!(!is_there("audio/worklet.ts", &files) && !is_there("worklet.ts", &files));
}

// TRLC-LINKS: REQ-SND-050
#[test]
fn faults_of_the_list_are_found() {
    let nowhere = Path::new("/nonexistent");
    assert_eq!(
        fault_of("a.c", "others: a file of another project", nowhere),
        None
    );
    assert!(fault_of("a.c", "others: x", nowhere).is_some());
    assert!(fault_of("a.c", "somewhere", nowhere).is_some());
    let beside = repo_root().join("..");
    let own = repo_root()
        .file_name()
        .expect("a name")
        .to_string_lossy()
        .into_owned();
    assert_eq!(fault_of("LICENSE", &format!("in {own}"), &beside), None);
    assert!(fault_of("gone.rs", &format!("in {own}"), &beside).is_some());
}

/// Every name in every record, with the record.
// TRLC-LINKS: REQ-SND-050
fn all_names(files: &[String]) -> Vec<(String, String)> {
    let mut found = Vec::new();
    for file in files.iter().filter(|f| is_record(f)) {
        let text = fs::read_to_string(repo_root().join(file)).unwrap_or_default(); // removed in the working tree
        found.extend(names(&text).iter().map(|n| (n.to_string(), file.clone())));
    }
    found
}

// TRLC-LINKS: REQ-SND-050
#[test]
fn records_name_files_that_are_there() {
    let files = tracked_files();
    let list = Path::new(env!("CARGO_MANIFEST_DIR")).join("names-elsewhere.txt");
    let list = fs::read_to_string(list).expect("the list");
    let (list, named) = (elsewhere(&list), all_names(&files));
    assert!(named.len() > 100, "only {} names were read", named.len());
    let missing = named
        .iter()
        .filter(|(n, _)| !list.contains_key(n.as_str()) && !is_there(n, &files))
        .map(|(n, file)| format!("{file}: {n}"));
    let unused = list
        .keys()
        .filter(|k| !named.iter().any(|(n, _)| n == *k))
        .map(|k| format!("{k}: the list has it, no record does"));
    let beside = repo_root().join("..");
    let wrong = list
        .iter()
        .filter_map(|(n, place)| fault_of(n, place, &beside));
    let bad: Vec<String> = missing.chain(unused).chain(wrong).collect();
    assert!(
        bad.is_empty(),
        "names of files that are not there: {bad:#?}"
    );
}
