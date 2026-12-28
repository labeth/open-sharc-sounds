// ENGMODEL-OWNER-UNIT: FU-SND-SOUNDC
//! Every sound of the library as soundc reads it: its source with what it imports, the controls that Faust makes of it,
//! its licence. The check of the memory accesses stops at its first step, and nothing is compiled or measured, so all
//! sounds take about as long as one build.

use soundc::native::Process;
use soundc::source::Source;
use soundc::{build, Lang, Request, Severity};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

const LIBRARY: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../library");

fn text(p: &Path) -> Option<String> {
    std::fs::read_to_string(p).ok()
}

/// The sources in the folders of the library: Faust, and C with its controls beside it.
// TRLC-LINKS: REQ-SND-969
fn sounds() -> Vec<PathBuf> {
    let files = |d: PathBuf| std::fs::read_dir(d).into_iter().flatten().flatten();
    let folders = files(LIBRARY.into())
        .filter(|d| !["lib", "test", "host"].iter().any(|n| d.file_name() == *n));
    let all = folders.flat_map(|d| files(d.path())).map(|f| f.path());
    let is_sound = |p: &PathBuf| match p.extension().and_then(|e| e.to_str()) {
        Some("dsp") => true,
        Some("c") => p.with_extension("ui.json").exists(),
        _ => false,
    };
    all.filter(is_sound).collect()
}

/// What soundc says against a sound.
// TRLC-LINKS: REQ-SND-969
fn faults(faust: &Process, p: &Path) -> Vec<String> {
    let mut source = Source::parse(&text(p).unwrap()).unwrap();
    let dirs = [
        p.parent().unwrap().to_path_buf(),
        Path::new(LIBRARY).join("lib"),
    ];
    source.collect(&|name| dirs.iter().find_map(|d| text(&d.join(name))));
    let lang = if p.extension().unwrap() == "c" {
        Lang::C
    } else {
        Lang::Faust
    };
    let mut r = Request::new(
        source.bundle(),
        lang,
        p.file_stem().unwrap().to_string_lossy(),
    );
    r.ui = text(&p.with_extension("ui.json"));
    (r.only_check, r.check_steps, r.experimental) = (true, 1, true);
    let said = build(faust, &r).diagnostics.into_iter();
    let errors = said.filter(|d| d.severity == Severity::Error);
    errors
        .map(|d| format!("{}: {}", p.display(), d.message))
        .collect()
}

// TRLC-LINKS: REQ-SND-969
#[test]
fn soundc_takes_the_controls_of_every_sound_of_the_library() {
    let faust = Process::find().expect("this test needs Faust");
    let (all, next, found) = (sounds(), AtomicUsize::new(0), Mutex::new(Vec::new()));
    assert!(all.len() > 200, "only {} sounds", all.len());
    std::thread::scope(|s| {
        for _ in 0..3 {
            s.spawn(|| {
                while let Some(p) = all.get(next.fetch_add(1, Ordering::Relaxed)) {
                    found.lock().unwrap().extend(faults(&faust, p));
                }
            });
        }
    });
    assert_eq!(found.into_inner().unwrap(), Vec::<String>::new());
}
