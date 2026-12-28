// ENGMODEL-OWNER-UNIT: FU-SND-POLICY
//! No private matter in a public file, in the forms that a program can find: a person's words quoted, a mail
//! address, a path of somebody's computer, a business of somebody. The rest needs a reader.

use repo_policy::{repo_root, tracked_files};
use std::fs;

/// Texts of others, which stay as they are.
const FOREIGN: &[&str] = &[
    "LICENSE",
    "studio/licences/",
    "package-lock.json",
    "Cargo.lock",
];

/// A business of somebody (this file does not hold the words either).
const FIRM: [&str; 2] = [concat!("comp", "any"), concat!("comp", "anies")];

/// The text on one line, without the marks of comments, so that a wrapped sentence is found too.
// TRLC-LINKS: REQ-SND-050
fn folded(text: &str) -> String {
    let words = text
        .split_whitespace()
        .filter(|w| !matches!(*w, "#" | "//" | "///" | "//!" | "*"));
    words.collect::<Vec<_>>().join(" ")
}

/// The owner is named, and in the same sentence a quotation begins.
// TRLC-LINKS: REQ-SND-050
fn quotes_the_owner(text: &str) -> bool {
    text.match_indices("wner").any(|(at, _)| {
        let rest = text[at..].split(['.', ';']).next().unwrap_or("");
        let near: String = rest.chars().take(80).collect();
        [": \"", ", \"", "said \"", ": “", ", “"]
            .iter()
            .filter_map(|sign| near.split_once(sign))
            .any(|(before, _)| !before.contains('"')) // else: the end of a string in code
    })
}

/// An address of a real mailbox: not one that takes no mail, an example, or a tool with its version.
// TRLC-LINKS: REQ-SND-050
fn is_mailbox(word: &str) -> bool {
    let Some((name, host)) = word.split_once('@') else {
        return false;
    };
    let end = host.rsplit_once('.').map_or("", |(_, end)| end);
    let real = end.len() > 1 && end.bytes().all(|b| b.is_ascii_alphabetic());
    let harmless = ["", "git"].contains(&name)
        || ["/", "noreply", "@example."]
            .iter()
            .any(|part| word.contains(part));
    real && !harmless
}

/// The directory of a person on a computer.
// TRLC-LINKS: REQ-SND-050
fn is_home(word: &str) -> bool {
    let named = |(_, rest): (&str, &str)| rest.starts_with(|c: char| c.is_ascii_alphanumeric());
    ["/home/", "/Users/", "\\Users\\"]
        .iter()
        .any(|home| word.split_once(home).is_some_and(named))
}

/// What is private in a text.
// TRLC-LINKS: REQ-SND-050
fn private(text: &str) -> Vec<String> {
    let text = folded(text);
    let inside = |c: char| c.is_ascii_alphanumeric() || "@.+-_/\\".contains(c);
    let words = text
        .split(|c| !inside(c))
        .map(|w| w.trim_end_matches(['.', '/']));
    let mut found: Vec<String> = words
        .filter(|w| is_mailbox(w) || is_home(w) || FIRM.contains(&w.to_lowercase().as_str()))
        .map(str::to_string)
        .collect();
    if quotes_the_owner(&text) {
        found.push("the owner's words, quoted: write their sense".to_string());
    }
    found
}

// TRLC-LINKS: REQ-SND-050
#[test]
fn private_matters_are_found() {
    let home = ["", "home", "somebody", "ws"].join("/");
    let mailbox = ["somebody", "mail.org"].join("@");
    for text in [
        "context: 'The ^ to the\n    coordinator, verbatim: ~make it so~'",
        "# The ^ said\n# ~make it so~",
        "statement: accepted (^, to the coordinator: ~make it so~)",
        &format!("cd {home}"),
        &format!("mail: <{mailbox}>."),
        &format!("context: a {} is considered", FIRM[0]),
        &format!("{}, large and small", FIRM[1].to_uppercase()),
    ] {
        let text = text.replace('~', "\"").replace('^', "owner"); // this file quotes nobody
        assert_eq!(private(&text).len(), 1, "{text}");
    }
    for text in [
        "The owner decided it. The field is \"name\".",
        "assert!(no.contains(\"owner\"), \"{no}\")",
        "npx tool@1.2.3 and action@v1.7.7, git@github.com:a/b.git",
        "1+a@users.noreply.github.com, t@example.org",
        "to accompany a singer, ls /home/ and $HOME/ws, node_modules/@a/b/c.json",
    ] {
        assert_eq!(private(text), Vec::<String>::new(), "{text}");
    }
}

// TRLC-LINKS: REQ-SND-050
#[test]
fn no_private_matter_in_a_file() {
    let (mut read, mut bad) = (0, Vec::new());
    for file in tracked_files() {
        let Ok(text) = fs::read_to_string(repo_root().join(&file)) else {
            continue; // not text, or removed in the working tree
        };
        read += 1;
        if !FOREIGN.iter().any(|name| file.contains(name)) {
            bad.extend(private(&text).into_iter().map(|p| format!("{file}: {p}")));
        }
    }
    assert!(read > 100, "only {read} files were read");
    assert!(bad.is_empty(), "private matters: {bad:#?}");
}
