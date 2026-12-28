// ENGMODEL-OWNER-UNIT: FU-SND-SOUNDC
//! What soundc asks of Faust: its C code and its JSON description of the controls. Who runs
//! Faust implements [`Faust`]: [`crate::native::Process`] here, the web page in its own way.

use crate::source::Source;

/// Which definition of the source to compile.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Program {
    Process,
    /// `effect = ...`: runs once after the voices of an instrument.
    Effect,
}

impl Program {
    /// The C name of its structure and functions.
    // TRLC-LINKS: REQ-SND-610
    pub fn class(self) -> &'static str {
        match self {
            Program::Process => "md",
            Program::Effect => "fx",
        }
    }

    /// Faust's arguments but for the libraries, the source and the output (`-json` too).
    // TRLC-LINKS: REQ-SND-610
    pub fn args(self) -> Vec<&'static str> {
        let mut a = vec!["-lang", "c", "-single", "-ec", "-exp10", "-json", "-cn"];
        a.push(self.class());
        if self == Program::Effect {
            a.extend(["-pn", "effect"]);
        }
        a
    }
}

/// One compilation: the source is to be named `name`.dsp and to lie beside its files.
#[derive(Debug, Clone, Copy)]
pub struct Job<'a> {
    pub name: &'a str,
    pub source: &'a Source,
    pub program: Program,
}

/// Faust's C and its JSON description (`-json`).
#[derive(Debug, Clone, Default)]
pub struct FaustOutput {
    pub c: String,
    pub json: String,
}

pub trait Faust {
    /// Compiles a program; an error is Faust's message. The standard libraries are to be read
    /// through [`patch_library`].
    fn compile(&self, job: &Job<'_>) -> Result<FaustOutput, String>;
}

/// The standard libraries [`patch_library`] changes.
pub const PATCHED: [&str; 2] = ["platform.lib", "oscillators.lib"];

/// (Library, its text, ours): the sample rate is 48000, so that Faust folds everything derived
/// from it; oscillators compute the sine instead of reading a table of 65536 words, which would
/// be in slow external memory.
const PATCHES: [(&str, &str, &str); 5] = [
    (
        "platform.lib",
        "SR = min(192000.0, max(1.0, fconstant(int fSamplingFreq, <math.h>)));",
        "SR = 48000.0;",
    ),
    (
        "oscillators.lib",
        "rdtable(tablesize, sinwaveform(tablesize), int(phasor(tablesize,freq)))",
        "sin(2.0*ma.PI*phasor(1,freq))",
    ),
    (
        "oscillators.lib",
        "rdtable(tablesize, sinwaveform(tablesize), int(hs_phasor(tablesize,freq,reset)))",
        "sin(2.0*ma.PI*hs_phasor(1,freq,reset))",
    ),
    (
        "oscillators.lib",
        "rdtable(tablesize, coswaveform(tablesize), int(phasor(tablesize,freq)))",
        "cos(2.0*ma.PI*phasor(1,freq))",
    ),
    (
        "oscillators.lib",
        "rdtable(tablesize, coswaveform(tablesize), int(hs_phasor(tablesize,freq,reset)))",
        "cos(2.0*ma.PI*hs_phasor(1,freq,reset))",
    ),
];

/// A standard library as soundc uses it.
// TRLC-LINKS: REQ-SND-630
pub fn patch_library(file: &str, text: &str) -> String {
    let patches = PATCHES.iter().filter(|p| p.0 == file);
    patches.fold(text.to_string(), |t, (_, theirs, ours)| {
        t.replace(theirs, ours)
    })
}
