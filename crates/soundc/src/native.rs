// ENGMODEL-OWNER-UNIT: FU-SND-SOUNDC
//! Runs the `faust` program of this computer.

use crate::faust::{patch_library, Faust, FaustOutput, Job, PATCHED};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};

#[derive(Debug)]
pub struct Process {
    pub faust: PathBuf,
    /// Its libraries.
    pub lib: PathBuf,
}

/// A directory of its own for one compilation, removed with this value.
struct Scratch(PathBuf);

impl Scratch {
    // TRLC-LINKS: REQ-SND-610
    fn new() -> Result<Scratch, String> {
        static N: AtomicU32 = AtomicU32::new(0);
        let n = N.fetch_add(1, Ordering::Relaxed);
        let d = std::env::temp_dir().join(format!("soundc-{}-{n}", std::process::id()));
        std::fs::create_dir(&d).map_err(|e| format!("{}: {e}", d.display()))?;
        Ok(Scratch(d))
    }

    // TRLC-LINKS: REQ-SND-610
    fn write(&self, name: &str, text: &str) -> Result<(), String> {
        std::fs::write(self.0.join(name), text).map_err(|e| format!("{name}: {e}"))
    }

    // TRLC-LINKS: REQ-SND-610
    fn read(&self, name: &str) -> Result<String, String> {
        read(&self.0.join(name))
    }
}

impl Drop for Scratch {
    // TRLC-LINKS: REQ-SND-610
    fn drop(&mut self) {
        // (what is left in the temporary directory does no harm)
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

// TRLC-LINKS: REQ-SND-610
fn read(p: &Path) -> Result<String, String> {
    std::fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display()))
}

impl Process {
    /// `$FAUST` (libraries: `$FAUST_LIB`), the build in the toolchain's checkout beside this
    /// repository, or `faust` on PATH.
    // TRLC-LINKS: REQ-SND-610
    pub fn find() -> Result<Process, String> {
        const BUILT: &str = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../../open-sharc-toolchain/target/faust-sir/bin/faust"
        );
        let path = std::env::var_os("PATH").unwrap_or_default();
        let on_path = std::env::split_paths(&path).map(|d| d.join("faust"));
        let faust = std::env::var_os("FAUST")
            .map(PathBuf::from)
            .into_iter()
            .chain([PathBuf::from(BUILT)])
            .chain(on_path)
            .find(|p| p.is_file())
            .ok_or("Faust was not found: set FAUST to the faust program")?;
        let lib = std::env::var_os("FAUST_LIB").map_or_else(
            || faust.with_file_name("").join("../share/faust"),
            PathBuf::from,
        );
        Ok(Process { faust, lib })
    }
}

impl Faust for Process {
    // TRLC-LINKS: REQ-SND-610
    fn compile(&self, job: &Job<'_>) -> Result<FaustOutput, String> {
        let dir = Scratch::new()?;
        for f in PATCHED {
            dir.write(f, &patch_library(f, &read(&self.lib.join(f))?))?;
        }
        for f in &job.source.files {
            dir.write(&f.name, &f.text)?;
        }
        let file = format!("{}.dsp", job.name);
        dir.write(&file, &job.source.text)?;
        let out = Command::new(&self.faust)
            .current_dir(&dir.0)
            .args(job.program.args())
            .args(["-I", ".", "-I"])
            .arg(&self.lib)
            .args(["-o", "out.c", &file])
            .output()
            .map_err(|e| format!("cannot run {}: {e}", self.faust.display()))?;
        if !out.status.success() {
            return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
        }
        Ok(FaustOutput {
            c: dir.read("out.c")?,
            json: dir.read(&format!("{file}.json"))?,
        })
    }
}
