// ENGMODEL-OWNER-UNIT: FU-SND-SOUNDC
//! `soundc` command line.

mod args;
mod render;

use args::Args;
use soundc::faust::{Faust, FaustOutput, Job};
use soundc::native::Process;
use soundc::source::Source;
use soundc::{Built, Lang, Request, Severity};
use soundpack::Module;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const USAGE: &str = "\
soundc: sound modules from Faust or C (docs/sound-modules.md)

  soundc build SOURCE... [-o FILE.ohx] [-I DIR]... [--block 16|32] [--experimental] [--no-source] [--keep DIR]
        compile SOURCE (.dsp, or .c with .ui.json), measure it, write the module; a
        .presets.json beside it is checked and embedded. Files it imports are searched beside
        it, in each DIR and in the library/lib of its own tree, and go into the module.
        --block selects the block size in samples (default 32; 16 for 16-sample hosts).
        --keep writes the generated C and assembly.
        soundc reads every file and asks every address that a source names, wherever it is: do not
        build a sound from somebody else with it; Sound Studio does that without any files.
  soundc check FILE.ohx...
        read and check modules
  soundc prove SOURCE... [-I DIR]... [--block 16|32]
        whether an access of a sound may leave its own memory or an array in it,
        with every place where it may not (a build checks this too); measures nothing and
        writes no file
  soundc bench SOURCE|FILE.ohx... [-I DIR]... [--block 16|32]
        cycles, code and memory in the simulated ADSP-21469; writes no file
  soundc source FILE.ohx [-o SOURCE]
        the source a module carries
  soundc render SOURCE|FILE.ohx -o OUT.wav [-I DIR]... [-i IN.wav] [--block 16|32] [--seconds S] [--tail S]
        [--set LABEL=VALUE]... [--note N[:VELOCITY[:START[:LENGTH]]]]...
        [--play FILE]
        the sound of a module; without -i an effect gets a plucked string. FILE has a line for
        each change while it plays: BLOCK set INDEX VALUE, BLOCK event KIND WORD... or BLOCK reset
  soundc help
";

/// A command, run with the arguments after its name.
type Command = fn(&[String]) -> Result<(), String>;

const COMMANDS: [(&str, Command); 6] = [
    ("build", build),
    ("check", check),
    ("prove", prove),
    ("bench", bench),
    ("source", source),
    ("render", render::render),
];

// TRLC-LINKS: REQ-SND-632
fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (command, rest) = match args.split_first() {
        Some((c, rest)) => (c.as_str(), rest),
        None => ("", &[][..]),
    };
    if ["help", "--help", "-h"].contains(&command) {
        print!("{USAGE}");
        return ExitCode::SUCCESS;
    }
    let hit = COMMANDS.iter().find(|(n, _)| *n == command);
    match hit.map_or(Err(USAGE.into()), |(_, run)| run(rest)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

// TRLC-LINKS: REQ-SND-632
fn read(p: &Path) -> Result<String, String> {
    std::fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display()))
}

// TRLC-LINKS: REQ-SND-632
fn write(p: &Path, b: &[u8]) -> Result<(), String> {
    std::fs::write(p, b).map_err(|e| format!("{}: {e}", p.display()))
}

/// Faust, looked for when a sound needs it (a C sound does not).
struct Installed;

impl Faust for Installed {
    // TRLC-LINKS: REQ-SND-632
    fn compile(&self, job: &Job<'_>) -> Result<FaustOutput, String> {
        Process::find()?.compile(job)
    }
}

/// Where the files a source imports may be: beside it, the -I directories, and the library/lib
/// of each directory above it.
// TRLC-LINKS: REQ-SND-622
fn search(p: &Path, a: &Args) -> Result<Vec<PathBuf>, String> {
    let p = std::path::absolute(p).map_err(|e| e.to_string())?;
    let above = p.ancestors().skip(1);
    let mut dirs: Vec<PathBuf> = above.clone().take(1).map(Path::to_path_buf).collect();
    dirs.extend(a.all("-I").map(PathBuf::from));
    dirs.extend(above.map(|d| d.join("library/lib")));
    Ok(dirs)
}

// TRLC-LINKS: REQ-SND-632
fn request(p: &Path, a: &Args) -> Result<Request, String> {
    let lang = match p.extension().and_then(|e| e.to_str()) {
        Some("dsp") => Lang::Faust,
        Some("c") => Lang::C,
        _ => return Err(format!("{}: not a .dsp or .c file", p.display())),
    };
    let dirs = search(p, a)?;
    let mut source = Source::parse(&read(p)?)?;
    source.collect(&|name| {
        let mut files = dirs.iter().map(|d| d.join(name));
        files.find_map(|f| std::fs::read_to_string(f).ok())
    });
    let name = p.file_stem().unwrap_or_default().to_string_lossy();
    let mut req = Request::new(source.bundle(), lang, name);
    let beside = |e: &str| match p.with_extension(e) {
        f if f.exists() => read(&f).map(Some),
        _ => Ok(None),
    };
    req.ui = beside("ui.json")?;
    req.presets = beside("presets.json")?;
    req.experimental = a.has("--experimental");
    req.include_source = !a.has("--no-source");
    if let Some(b) = a.get("--block") {
        let n: u32 = b
            .parse()
            .map_err(|_| format!("--block: {b} is not a number (expected 16 or 32)"))?;
        if !matches!(n, 16 | 32) {
            return Err(format!("--block must be 16 or 32, not {n}"));
        }
        req.block_size = n;
    }
    Ok(req)
}

/// Prints the diagnostics of a build.
// TRLC-LINKS: REQ-SND-632
fn say(p: &Path, b: &Built) {
    for d in &b.diagnostics {
        let s = match d.severity {
            Severity::Error => "error",
            Severity::Warning => "warning",
            Severity::Info => "info",
        };
        eprintln!("{}: {s}: {}", p.display(), d.message);
    }
}

/// Compiles a source file and prints its diagnostics.
// TRLC-LINKS: REQ-SND-632
fn compile(p: &Path, req: &Request, keep: Option<&str>) -> Result<Module, String> {
    let b = soundc::build(&Installed, req);
    if let Some(d) = keep {
        keep_files(Path::new(d), &req.name, &b)?;
    }
    say(p, &b);
    b.module.ok_or(format!("{}: not built", p.display()))
}

// TRLC-LINKS: REQ-SND-632
fn keep_files(dir: &Path, name: &str, b: &Built) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    write(&dir.join(format!("{name}.gen.c")), b.c.as_bytes())?;
    write(&dir.join(format!("{name}.s")), b.asm.as_bytes())
}

// TRLC-LINKS: REQ-SND-632
fn sizes(m: &Module) -> String {
    let bs = m.block_size();
    let budget = soundpack::limits::BLOCK as f32 * bs as f32 / Module::DEFAULT_BLOCK as f32;
    let pct = 100.0 * m.cycles as f32 / budget;
    let mut text = if bs == Module::DEFAULT_BLOCK {
        format!("{} cycles/block ({pct:.1} %)", m.cycles)
    } else {
        format!("{} cycles/{bs}-sample block ({pct:.1} %)", m.cycles)
    };
    for (k, i) in m.parts().enumerate() {
        if m.second.is_some() {
            text += &format!("; DSP {}", k + 1);
        }
        text += &format!(
            ", code {} instructions, data {} words, state {} internal {} external",
            i.code.len(),
            i.data.len() as u32 + i.bss,
            i.state_int,
            i.state_ext
        );
    }
    text
}

// TRLC-LINKS: REQ-SND-632
fn build(args: &[String]) -> Result<(), String> {
    let a = Args::parse(
        args,
        &["-o", "-I", "--keep", "--block"],
        &["--experimental", "--no-source"],
    )?;
    if a.files.len() > 1 && a.get("-o").is_some() {
        return Err("-o goes with one source".into());
    }
    for p in &a.files {
        let m = compile(p, &request(p, &a)?, a.get("--keep"))?;
        let f = m.to_bytes().map_err(|e| e.to_string())?;
        let out = a
            .get("-o")
            .map_or_else(|| p.with_extension("ohx"), PathBuf::from);
        write(&out, &f)?;
        println!("{}: {} bytes, {}", out.display(), f.len(), sizes(&m));
    }
    Ok(())
}

// TRLC-LINKS: REQ-SND-632
fn load(p: &Path) -> Result<Module, String> {
    let b = std::fs::read(p).map_err(|e| format!("{}: {e}", p.display()))?;
    Module::from_bytes(&b).map_err(|e| format!("{}: {e}", p.display()))
}

/// The module of a file, or of a source, which is neither measured nor held to the limits.
// TRLC-LINKS: REQ-SND-632
fn module(p: &Path, a: &Args) -> Result<Module, String> {
    if p.extension().is_some_and(|e| e == "ohx") {
        return load(p);
    }
    let mut req = request(p, a)?;
    req.measure = false;
    req.experimental = true;
    compile(p, &req, None)
}

// TRLC-LINKS: REQ-SND-632
fn check(args: &[String]) -> Result<(), String> {
    for p in Args::parse(args, &[], &[])?.files {
        let m = load(&p)?;
        let get = |k: &str| m.meta.get(k).unwrap_or("");
        println!(
            "{}: ok: {} {} ({}), {}, {}",
            p.display(),
            get("module"),
            get("version"),
            get("name"),
            m.provenance.spdx,
            sizes(&m)
        );
    }
    Ok(())
}

/// Every sound is checked, also after one with open accesses.
// TRLC-LINKS: REQ-SND-074, REQ-SND-073
fn prove(args: &[String]) -> Result<(), String> {
    let a = Args::parse(args, &["-I", "--block"], &[])?;
    let mut open = 0;
    for p in &a.files {
        let mut req = request(p, &a)?;
        (req.only_check, req.every_access) = (true, true);
        let b = soundc::build(&Installed, &req);
        say(p, &b);
        let (outside, array) = (b.unproven.outside.len(), b.unproven.array.len());
        let mut said = b.diagnostics.iter();
        if array == 0 && said.all(|d| d.severity != Severity::Error) {
            println!("{}: checked, no fault found", p.display());
            continue;
        }
        open += 1;
        println!(
            "{}: open: {outside} accesses may leave its memory, {array} an array in it",
            p.display()
        );
    }
    match open {
        0 => Ok(()),
        n => Err(format!(
            "{n} of {} sounds with open accesses",
            a.files.len()
        )),
    }
}

// TRLC-LINKS: REQ-SND-620
fn bench(args: &[String]) -> Result<(), String> {
    let a = Args::parse(args, &["-I", "--block"], &[])?;
    for p in &a.files {
        let mut m = module(p, &a)?;
        let r = soundc::measure::enter(&mut m, |_, _| ())
            .map_err(|e| format!("{}: {e}", p.display()))?;
        for d in &r.diagnostics {
            eprintln!("{}: {}", p.display(), d.message);
        }
        println!("{}: {}", p.display(), sizes(&m));
    }
    Ok(())
}

// TRLC-LINKS: REQ-SND-622
fn source(args: &[String]) -> Result<(), String> {
    let a = Args::parse(args, &["-o"], &[])?;
    let p = &a.files[0];
    let text = load(p)?
        .source
        .ok_or(format!("{}: carries no source", p.display()))?;
    match a.get("-o") {
        Some(o) => write(Path::new(o), &text),
        None => {
            print!("{}", String::from_utf8_lossy(&text));
            Ok(())
        }
    }
}
