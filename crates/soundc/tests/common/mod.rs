//! Builds the test sounds of tests/sounds.

#[allow(dead_code)] // (each file of tests uses a part)
pub mod own;

use soundc::native::Process;
use soundc::source::Source;
use soundc::{build, Built, Lang, Request};
use soundpack::Module;
use std::path::PathBuf;

pub fn sounds() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/sounds")
}

/// The request for a file of tests/sounds, with the files it imports.
pub fn request(file: &str) -> Request {
    let read = |name: &str| std::fs::read_to_string(sounds().join(name)).ok();
    let mut source = Source::parse(&read(file).unwrap()).unwrap();
    source.collect(&read);
    let (name, extension) = file.split_once('.').unwrap();
    let lang = if extension == "c" {
        Lang::C
    } else {
        Lang::Faust
    };
    let mut r = Request::new(source.bundle(), lang, name);
    r.ui = read(&format!("{name}.ui.json"));
    r
}

pub fn run(r: &Request) -> Built {
    build(&Process::find().expect("these tests need Faust"), r)
}

pub fn module(r: &Request) -> Module {
    let b = run(r);
    b.module.unwrap_or_else(|| panic!("{:?}", b.diagnostics))
}
