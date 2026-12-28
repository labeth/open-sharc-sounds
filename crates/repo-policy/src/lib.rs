// ENGMODEL-OWNER-UNIT: FU-SND-POLICY
//! Shared helpers for the repository policy tests in `tests/policy.rs`.

use std::path::{Path, PathBuf};
use std::process::Command;

/// Root of the repository (two levels above this crate).
// TRLC-LINKS: REQ-SND-050
pub fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("repo root")
}

/// Files tracked by git, relative to the repository root.
// TRLC-LINKS: REQ-SND-050
pub fn tracked_files() -> Vec<String> {
    let out = Command::new("git")
        .args(["ls-files", "-z"])
        .current_dir(repo_root())
        .output()
        .expect("git ls-files");
    String::from_utf8_lossy(&out.stdout)
        .split('\0')
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect()
}

/// FNV-1a, 64 bit.
// TRLC-LINKS: REQ-SND-050
pub fn fnv1a(s: &str) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in s.bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

/// The hash of the notice on affiliation and trademarks, its words joined by one space.
const NOTICE: u64 = 0x5a57_03d5_da4a_b316;

/// The files that hold the notice.
const NOTICE_FILES: &[&str] = &[
    "README.md",
    "studio/src/ui/firstwords.tsx",
    "studio/e2e/first.spec.ts",
];

/// `text` of the file `f` without the notice, the one text that may name the maker and the product
/// (ADR-FAM-NOMINATIVE-NAMES of open-helixlt). With one word changed it is no longer the notice. The line numbers stay.
// TRLC-LINKS: REQ-SND-051
pub fn without_notice(f: &str, text: &str) -> String {
    let (first, last) = ("This is an independent, unofficial project", "very loud.");
    let at = text
        .find(first)
        .and_then(|a| Some((a, a + text[a..].find(last)? + last.len())));
    match at {
        Some((a, b)) if NOTICE_FILES.contains(&f) && is_notice(&text[a..b]) => {
            let lines = "\n".repeat(text[a..b].matches('\n').count());
            [&text[..a], &lines, &text[b..]].concat()
        }
        _ => text.to_string(),
    }
}

/// Whether the words are those of the notice; the marks of a quotation in Markdown and the link in the page do not count.
// TRLC-LINKS: REQ-SND-051
fn is_notice(text: &str) -> bool {
    let words: Vec<&str> = text.split_whitespace().filter(|w| *w != ">").collect();
    let plain = without_marks(&words.join(" "));
    let words: Vec<&str> = plain.split_whitespace().collect();
    fnv1a(&words.join(" ").replace(" . ", ". ")) == NOTICE
}

/// `text` without what stands between `<` and `>` or between `{` and `}`.
// TRLC-LINKS: REQ-SND-051
fn without_marks(text: &str) -> String {
    let parts = text.split(['<', '{']);
    parts
        .map(|p| p.split_once(['>', '}']).map_or(p, |(_, rest)| rest))
        .collect()
}
