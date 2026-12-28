// ENGMODEL-OWNER-UNIT: FU-SND-POLICY
//! Repository policy tests (see the crate README).

use repo_policy::{fnv1a, repo_root, tracked_files, without_notice};
use std::fs;
use std::path::Path;

const LICENCE: &str = "GPL-3.0-or-later";

/// Sibling repositories checked out next to this one (CI and the local workspace).
const SIBLINGS: &[&str] = &[
    "open-helixlt-sim",
    "open-sharc-toolchain",
    "open-helixlt-sdk",
    "open-helixlt-sounds",
    "open-helixlt-firmware",
];

/// Hashes of vendor and vendor-product names, exact case (FNV-1a 64 of the name).
const VENDOR_HASHES: &[u64] = &[
    0xe881f8063fb32e49,
    0x695e3e6014116e69,
    0x787c15b5462dcb23,
    0x8c9476c0a9893a43,
    0x7999fc7a8c006fb6,
    0xf5df852869b720d6,
    0x28b8e4eece31a676,
    0x8113b1128068068c,
    0x478e087bf59703ac,
    0x0b7bc596b2df93ff,
    0xfda1bca6851457fb,
    0x397df863b4bb579b,
    0xd314bb9a83a5971b,
    0xca93255d13dd08eb,
    0xead17086492da759,
    0x6d36b717fe4d62f9,
    0xe57ff0846630b2b4,
    0x030ce9044a2b14d4,
];

/// Crates whose source files model documented behaviour and must cite their sources.
const CITING_CRATES: &[&str] = &["sound-ref", "sound-dsp"];

/// Source files of those crates that model no documented behaviour (glue, CLI, test support).
const CITATION_EXEMPT: &[&str] = &[];

/// A citation: a spec, a manual, a standard or one of our own format documents.
const CITATION_MARKERS: &[&str] = &[
    "spec 0",
    "spec 1",
    "§",
    "UM10",
    "Table ",
    "PGR",
    "HWR",
    "data sheet",
    "datasheet",
    "loader manual",
    "JEDEC",
    "USB 2",
    "UAC2",
    "USB MIDI",
    "gABI",
    "DWARF",
    "ISO",
    "RFC",
    "IEEE",
    "docs/",
    "SVD",
    "usbip_protocol",
    "ARM",
    "Armv7",
    "Armv6",
    "TRM",
    "chapter",
    "ch. ",
    "USB/IP",
    "remote serial protocol",
    "Debug Adapter Protocol",
];

/// A member crate's own manifest: `crates/<name>/Cargo.toml`.
// TRLC-LINKS: REQ-SND-050
fn is_crate_manifest(f: &str) -> bool {
    f.starts_with("crates/") && f.ends_with("/Cargo.toml") && f.matches('/').count() == 2
}

// TRLC-LINKS: REQ-SND-050
fn declares_licence(manifest: &str) -> bool {
    manifest.contains("license.workspace = true")
        || manifest.contains(&format!("license = \"{LICENCE}\""))
}

// TRLC-LINKS: REQ-SND-050
#[test]
fn licence_fields() {
    let root = repo_root();
    let ws = fs::read_to_string(root.join("Cargo.toml")).unwrap();
    assert!(
        ws.contains(&format!("license = \"{LICENCE}\"")),
        "workspace Cargo.toml must declare license = \"{LICENCE}\""
    );
    let mut bad = Vec::new();
    for f in tracked_files() {
        if !is_crate_manifest(&f) {
            continue;
        }
        let t = fs::read_to_string(root.join(&f)).unwrap();
        if !declares_licence(&t) {
            bad.push(f);
        }
    }
    assert!(bad.is_empty(), "crates not under {LICENCE}: {bad:?}");
}

/// The own files under another licence than the repository's, each with its licence. Each one is named in
/// the README with its reason (ADR-SND-ONE-LICENCE).
const OTHER_LICENCES: &[(&str, &str)] = &[];

/// The licence that a file states for itself in its first lines: `SPDX-License-Identifier: X` in any
/// comment, Faust's `declare license "X";`, or the sentence that some files had instead.
// TRLC-LINKS: REQ-SND-050
fn stated_licence(text: &str) -> Option<&str> {
    let keys = ["SPDX-License-Identifier:", "declare license \""];
    let stated = |line| keys.iter().find_map(|k| Some(str::split_once(line, k)?.1));
    text.lines().take(15).find_map(|line| match stated(line) {
        Some(rest) => rest.trim_start().split([' ', '"']).next(),
        None => line.contains("MIT licence.").then_some("MIT"),
    })
}

// TRLC-LINKS: REQ-SND-050
#[test]
fn a_stated_licence_is_found_in_each_kind_of_comment() {
    for (text, licence) in [
        ("#!/bin/sh\n# SPDX-License-Identifier: MIT\n", Some("MIT")),
        ("/* SPDX-License-Identifier: ISC */", Some("ISC")),
        (
            "declare name \"a\";\ndeclare license \"Zlib\";",
            Some("Zlib"),
        ),
        ("/* Our own design. MIT licence. */", Some("MIT")),
        ("// no word about it", None),
    ] {
        assert_eq!(stated_licence(text), licence, "{text}");
    }
}

/// Every file that states a licence states the repository's, but for the exceptions, and each exception
/// is there and is named in the README.
// TRLC-LINKS: REQ-SND-050
#[test]
fn files_state_one_licence() {
    let root = repo_root();
    let (mut stated, mut bad) = (0, Vec::new());
    for f in tracked_files() {
        let text = fs::read_to_string(root.join(&f)).unwrap_or_default();
        let Some(found) = stated_licence(&text) else {
            continue;
        };
        stated += 1;
        let due = OTHER_LICENCES.iter().find(|(file, _)| *file == f);
        if found != due.map_or(LICENCE, |(_, licence)| *licence) {
            bad.push(format!("{f}: {found}"));
        }
    }
    assert!(stated > 50, "only {stated} files state a licence");
    assert!(bad.is_empty(), "files under another licence: {bad:?}");
    let readme = fs::read_to_string(root.join("README.md")).unwrap();
    for (file, licence) in OTHER_LICENCES {
        assert!(
            root.join(file).is_file() && readme.contains(file) && readme.contains(licence),
            "{file} ({licence}) must exist and be named in README.md"
        );
    }
}

/// Every package.json of our own states the repository's licence.
// TRLC-LINKS: REQ-SND-050
#[test]
fn node_packages_state_the_licence() {
    let files = tracked_files();
    let own: Vec<_> = files
        .iter()
        .filter(|f| f.ends_with("package.json"))
        .collect();
    assert!(!own.is_empty(), "no package.json was found");
    for f in own {
        let text = fs::read_to_string(repo_root().join(f)).unwrap();
        assert!(
            text.contains(&format!("\"license\": \"{LICENCE}\"")),
            "{f} does not state {LICENCE}"
        );
    }
}

/// docs/third-party.md of this repository and of every sibling checked out next to it.
/// Licences GPLv3 cannot include, and AGPL-3.0, which needs a decision of its own (ADR-SND-GPL-COMPATIBLE-CODE).
const REFUSED_LICENCES: &[&str] = &["GPL-2.0-only", "AGPL-", "CC-BY-NC", "LicenseRef-"];

/// The licence identifiers of the `allow` list in deny.toml.
// TRLC-LINKS: REQ-SND-050
fn allowed_licences(deny: &str) -> Vec<&str> {
    deny.lines()
        .skip_while(|l| !l.starts_with("allow = ["))
        .take_while(|l| !l.starts_with(']'))
        .filter_map(|l| l.trim().strip_prefix('"')?.split('"').next())
        .collect()
}

// TRLC-LINKS: REQ-SND-050
#[test]
fn licence_list_is_gpl3_compatible() {
    let deny = fs::read_to_string(repo_root().join("deny.toml")).unwrap();
    let allowed = allowed_licences(&deny);
    assert!(allowed.contains(&LICENCE), "deny.toml must allow {LICENCE}");
    let bad: Vec<_> = allowed
        .iter()
        .filter(|a| REFUSED_LICENCES.iter().any(|r| a.starts_with(r)))
        .collect();
    assert!(
        bad.is_empty(),
        "deny.toml allows licences that GPLv3 cannot include: {bad:?}"
    );
    assert!(
        !deny.contains("exceptions"),
        "a licence exception needs a decision"
    );
}

// TRLC-LINKS: REQ-SND-050
fn third_party_listing(root: &Path) -> String {
    let mut listed = fs::read_to_string(root.join("docs/third-party.md")).unwrap_or_default();
    for sib in SIBLINGS {
        listed += &fs::read_to_string(root.join("..").join(sib).join("docs/third-party.md"))
            .unwrap_or_default();
    }
    listed
}

/// The name of a Cargo.lock package from a registry that the listing does not record.
// TRLC-LINKS: REQ-SND-050
fn unlisted_registry_crate(pkg: &str, listed: &str) -> Option<String> {
    let name = pkg
        .lines()
        .find_map(|l| l.strip_prefix("name = \""))
        .map(|s| s.trim_end_matches('"'))?;
    let unlisted = pkg.contains("source = \"registry+") && !listed.contains(&format!("`{name}`"));
    unlisted.then(|| name.to_string())
}

/// Of the workspace and of every other Cargo.lock in this repository.
// TRLC-LINKS: REQ-SND-050
#[test]
fn dependencies_recorded() {
    let root = repo_root();
    // A crate pulled in through a sibling repository's path dependency is recorded by that sibling.
    let listed = third_party_listing(&root);
    let files = tracked_files();
    let locks = files.iter().filter(|f| f.ends_with("Cargo.lock"));
    let texts: Vec<String> = locks
        .map(|f| fs::read_to_string(root.join(f)).unwrap())
        .collect();
    let crates = texts.iter().flat_map(|t| t.split("[[package]]"));
    assert!(crates.clone().count() > 100, "the lists of crates are gone");
    let mut missing: Vec<String> = crates
        .filter_map(|pkg| unlisted_registry_crate(pkg, &listed))
        .collect();
    missing.sort();
    missing.dedup();
    assert!(
        missing.is_empty(),
        "registry crates missing from docs/third-party.md: {missing:?}"
    );
}

/// A tracked file's text, unless it is binary or larger than 8 MiB.
// TRLC-LINKS: REQ-SND-051, REQ-SND-052
fn text_file(root: &Path, f: &str) -> Option<String> {
    let bytes = fs::read(root.join(f)).ok()?;
    if bytes.len() > 8 << 20 || bytes.contains(&0) {
        return None;
    }
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

/// The words of a line: runs of alphanumerics and hyphens.
// TRLC-LINKS: REQ-SND-051, REQ-SND-052
fn line_words(line: &str) -> Vec<&str> {
    line.split(|c: char| !(c.is_alphanumeric() || c == '-'))
        .filter(|w| !w.is_empty())
        .collect()
}

/// Whether word `i`, alone or joined to the next word (with or without a space), is a vendor name.
// TRLC-LINKS: REQ-SND-051, REQ-SND-052
fn names_vendor(words: &[&str], i: usize) -> bool {
    let mut cands = vec![words[i].to_string()];
    if i + 1 < words.len() {
        cands.push(format!("{} {}", words[i], words[i + 1]));
        cands.push(format!("{}{}", words[i], words[i + 1]));
    }
    cands.iter().any(|c| VENDOR_HASHES.contains(&fnv1a(c)))
}

/// Record `file:line` once for every vendor name on a line of `text`.
// TRLC-LINKS: REQ-SND-051, REQ-SND-052
fn vendor_hits(f: &str, text: &str, hits: &mut Vec<String>) {
    for (n, line) in text.lines().enumerate() {
        let words = line_words(line);
        for _ in (0..words.len()).filter(|&i| names_vendor(&words, i)) {
            hits.push(format!("{f}:{}", n + 1));
        }
    }
}

/// The notice is let through in its own file, and only word for word.
// TRLC-LINKS: REQ-SND-051
#[test]
fn only_the_notice_may_name_the_maker() {
    let readme = fs::read_to_string(repo_root().join("README.md")).expect("the README");
    let rest = without_notice("README.md", &readme);
    assert!(rest.len() < readme.len(), "the README lacks the notice");
    assert_eq!(rest.lines().count(), readme.lines().count());
    assert_eq!(without_notice("docs/ci.md", &readme), readme);
    let page = readme[..].replace(
        "the LICENSE file",
        "{\" \"}\n<a href=\"LICENSE.txt\">\n the LICENSE file\n</a>\n",
    );
    let rest = without_notice("studio/src/ui/firstwords.tsx", &page);
    assert_eq!(rest.lines().count(), page.lines().count());
    assert!(rest.len() < page.len(), "the page's link hides the notice");
    let changed = readme.replace("not affiliated", "affiliated");
    assert_eq!(without_notice("README.md", &changed), changed);
}

// TRLC-LINKS: REQ-SND-051, REQ-SND-052
#[test]
fn no_vendor_names() {
    let root = repo_root();
    let mut hits = Vec::new();
    for f in tracked_files() {
        let Some(text) = text_file(&root, &f) else {
            continue;
        };
        vendor_hits(&f, &without_notice(&f, &text), &mut hits);
    }
    assert!(hits.is_empty(), "vendor names found: {hits:?}");
}

/// Content this project made itself, allowed despite the ban (prefix, suffix); each with its reason.
/// Every allowed file must have its sha256 listed in `<prefix>README.md` (its provenance record),
/// so a file without a recorded provenance cannot use the exception.
const CONTENT_ALLOWED: &[(&str, &str)] = &[
    // models trained by this project; provenance in crates/sound-bench/models/README.md (approved 2026-11-27)
    ("crates/sound-bench/models/", ".nam"),
];

const BANNED_EXT: &[&str] = &[
    ".hxf", ".bin", ".img", ".ldr", ".dxe", ".doj", ".dlb", ".nam", ".wav", ".aif", ".aiff",
    ".flac", ".pcap", ".pcapng", ".sal", ".elf", ".hex",
];

/// An allowed content file `f` (under `prefix`) whose sha256 its README does not record.
// TRLC-LINKS: REQ-SND-032, REQ-SND-051
fn unrecorded_content(f: &str, prefix: &str) -> Option<String> {
    let readme = fs::read_to_string(repo_root().join(prefix).join("README.md")).unwrap_or_default();
    let out = std::process::Command::new("sha256sum")
        .arg(repo_root().join(f))
        .output()
        .expect("sha256sum");
    let sum = String::from_utf8_lossy(&out.stdout)
        .split_whitespace()
        .next()
        .unwrap_or("")
        .to_string();
    let recorded = sum.len() == 64 && readme.contains(&sum);
    (!recorded).then(|| format!("{f} (sha256 {sum} not recorded in {prefix}README.md)"))
}

/// A build output, or a firmware or content file by its extension.
// TRLC-LINKS: REQ-SND-032, REQ-SND-051
fn is_banned(f: &str) -> bool {
    let low = f.to_lowercase();
    let in_build_dir = low.split('/').any(|p| p == "target");
    in_build_dir || BANNED_EXT.iter().any(|e| low.ends_with(e))
}

// TRLC-LINKS: REQ-SND-032, REQ-SND-051
#[test]
fn no_firmware_or_content_files() {
    let mut bad = Vec::new();
    for f in tracked_files() {
        if let Some((p, _)) = CONTENT_ALLOWED
            .iter()
            .find(|(p, x)| f.starts_with(p) && f.ends_with(x))
        {
            bad.extend(unrecorded_content(&f, p));
            continue;
        }
        if is_banned(&f) {
            bad.push(f);
        }
    }
    bad.truncate(20);
    assert!(
        bad.is_empty(),
        "firmware, content or build files are tracked: {bad:?}"
    );
}

/// Files that define or test the assembler's loop-check switch itself.
const LOOP_CHECK_DEFINITIONS: &[&str] = &[];

/// Trees that hold the policy itself (this crate, policy/ and the engineering model).
const LOOP_CHECK_POLICY_TREES: &[&str] = &["crates/repo-policy/", "policy/", "model/"];

// TRLC-LINKS: REQ-SND-011
fn loop_check_exempt(f: &str) -> bool {
    LOOP_CHECK_DEFINITIONS.contains(&f) || LOOP_CHECK_POLICY_TREES.iter().any(|p| f.starts_with(p))
}

/// A line that switches the loop check off without a reviewed PGR exception.
// TRLC-LINKS: REQ-SND-011
fn disables_loop_check(line: &str) -> bool {
    let off =
        line.contains("--no-loop-check") || line.replace(' ', "").contains("no_loop_check:true");
    let reviewed = line.contains("PGR ") && line.contains("loop-check exception (reviewed");
    off && !reviewed
}

/// A build script, CI workflow or tool call must not switch off the hardware-loop restriction
/// check (PGR 4-54..4-74), unless the same line names the PGR exception and carries
/// `loop-check exception (reviewed`.
// TRLC-LINKS: REQ-SND-011
#[test]
fn hardware_loop_check_not_disabled() {
    let root = repo_root();
    let mut bad = Vec::new();
    for f in tracked_files() {
        if loop_check_exempt(&f) {
            continue;
        }
        let Ok(text) = fs::read_to_string(root.join(&f)) else {
            continue;
        };
        for (n, _) in text
            .lines()
            .enumerate()
            .filter(|(_, l)| disables_loop_check(l))
        {
            bad.push(format!("{f}:{}", n + 1));
        }
    }
    assert!(
        bad.is_empty(),
        "hardware-loop check switched off without a reviewed PGR exception: {bad:?}"
    );
}

// TRLC-LINKS: REQ-SND-050
#[test]
fn behaviour_files_cite_sources() {
    let root = repo_root();
    let mut bad = Vec::new();
    for f in tracked_files() {
        let Some(rest) = f.strip_prefix("crates/") else {
            continue;
        };
        let krate = rest.split('/').next().unwrap_or("");
        if !CITING_CRATES.contains(&krate) || !f.contains("/src/") || !f.ends_with(".rs") {
            continue;
        }
        if CITATION_EXEMPT.contains(&f.as_str()) {
            continue;
        }
        let text = fs::read_to_string(root.join(&f)).unwrap_or_default();
        if !CITATION_MARKERS.iter().any(|m| text.contains(m)) {
            bad.push(f);
        }
    }
    assert!(
        bad.is_empty(),
        "source files without a source citation: {bad:?}"
    );
}
